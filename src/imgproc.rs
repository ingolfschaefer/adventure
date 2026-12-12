//! Image processing for the asset pipeline: area resampling, content-adaptive
//! downscaling ([`kopf`]), sharpening, chroma keying, colour quantization (k-means in OKLab,
//! median-cut start), selective outlines and indexed PNG output.
//!
//! Images are [`Bitmap`]s (`0xAARRGGBB`). Every function that produces an asset ends with
//! [`quantize`] + [`save_indexed`], so the result never has more than 256 colours.

use crate::gfx::{Bitmap, Rect};
use anyhow::{Context, Result, bail};
use std::collections::HashMap;
use std::path::Path;

pub mod kopf;

// ---------------------------------------------------------------------------------------------
// Colour spaces

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// sRGB (0xRRGGBB) to OKLab.
pub fn to_oklab(c: u32) -> [f32; 3] {
    let r = srgb_to_linear(((c >> 16) & 255) as f32 / 255.0);
    let g = srgb_to_linear(((c >> 8) & 255) as f32 / 255.0);
    let b = srgb_to_linear((c & 255) as f32 / 255.0);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// OKLab to opaque sRGB (0xFFRRGGBB), clamped to the gamut.
pub fn from_oklab(lab: [f32; 3]) -> u32 {
    let l = lab[0] + 0.396_337_78 * lab[1] + 0.215_803_76 * lab[2];
    let m = lab[0] - 0.105_561_346 * lab[1] - 0.063_854_17 * lab[2];
    let s = lab[0] - 0.089_484_18 * lab[1] - 1.291_485_5 * lab[2];
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s;
    let b = -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s;
    let q = |v: f32| (linear_to_srgb(v) * 255.0 + 0.5) as u32;
    0xff00_0000 | (q(r) << 16) | (q(g) << 8) | q(b)
}

fn dist2(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    let (d0, d1, d2) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    d0 * d0 + d1 * d1 + d2 * d2
}

// ---------------------------------------------------------------------------------------------
// Resampling

/// Area-average ("box") resampling to an exact size, with premultiplied alpha.
/// Works for arbitrary (also non-integer) factors; upscaling degenerates to nearest-ish sampling.
pub fn resize_area(img: &Bitmap, w: i32, h: i32) -> Bitmap {
    let (sw, sh) = (img.w as usize, img.h as usize);
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    // premultiplied linear-ish (sRGB) floats
    let src: Vec<[f32; 4]> = img
        .px
        .iter()
        .map(|&c| {
            let a = (c >> 24) as f32 / 255.0;
            [((c >> 16) & 255) as f32 * a, ((c >> 8) & 255) as f32 * a, (c & 255) as f32 * a, a]
        })
        .collect();
    let weights = |n_src: usize, n_dst: usize| -> Vec<Vec<(usize, f32)>> {
        let scale = n_src as f64 / n_dst as f64;
        (0..n_dst)
            .map(|o| {
                let (a, b) = (o as f64 * scale, (o + 1) as f64 * scale);
                if scale <= 1.0 {
                    let c = ((a + b) / 2.0).floor().min(n_src as f64 - 1.0) as usize;
                    return vec![(c, 1.0)];
                }
                let mut v = Vec::new();
                let mut i = a.floor() as usize;
                while (i as f64) < b && i < n_src {
                    let cov = (b.min(i as f64 + 1.0) - a.max(i as f64)) / scale;
                    if cov > 0.0 {
                        v.push((i, cov as f32));
                    }
                    i += 1;
                }
                v
            })
            .collect()
    };
    let wx = weights(sw, w);
    let wy = weights(sh, h);
    let mut tmp = vec![[0f32; 4]; w * sh];
    for y in 0..sh {
        for (x, ws) in wx.iter().enumerate() {
            let mut acc = [0f32; 4];
            for &(i, k) in ws {
                let p = src[y * sw + i];
                for c in 0..4 {
                    acc[c] += p[c] * k;
                }
            }
            tmp[y * w + x] = acc;
        }
    }
    let mut out = Bitmap::new(w as i32, h as i32);
    for (y, ws) in wy.iter().enumerate() {
        for x in 0..w {
            let mut acc = [0f32; 4];
            for &(i, k) in ws {
                let p = tmp[i * w + x];
                for c in 0..4 {
                    acc[c] += p[c] * k;
                }
            }
            let a = acc[3];
            let px = if a <= 1e-6 {
                0
            } else {
                let q = |v: f32| (v / a).round().clamp(0.0, 255.0) as u32;
                (((a * 255.0).round().clamp(0.0, 255.0) as u32) << 24)
                    | (q(acc[0]) << 16)
                    | (q(acc[1]) << 8)
                    | q(acc[2])
            };
            out.px[y * w + x] = px;
        }
    }
    out
}

/// Unsharp mask with a 3×3 blur; `amount` 0.0..1.0 (0.5 is a good start). Alpha is kept.
pub fn sharpen(img: &Bitmap, amount: f32) -> Bitmap {
    let mut out = img.clone();
    for y in 0..img.h {
        for x in 0..img.w {
            let c = img.get(x, y);
            if c >> 24 == 0 {
                continue;
            }
            let mut sum = [0f32; 3];
            let mut n = 0.0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (sx, sy) = ((x + dx).clamp(0, img.w - 1), (y + dy).clamp(0, img.h - 1));
                    let p = img.get(sx, sy);
                    if p >> 24 == 0 {
                        continue;
                    }
                    sum[0] += ((p >> 16) & 255) as f32;
                    sum[1] += ((p >> 8) & 255) as f32;
                    sum[2] += (p & 255) as f32;
                    n += 1.0;
                }
            }
            let ch = |shift: u32, s: f32| {
                let v = ((c >> shift) & 255) as f32;
                (v + amount * (v - s / n)).round().clamp(0.0, 255.0) as u32
            };
            out.px[(y * img.w + x) as usize] =
                (c & 0xff00_0000) | (ch(16, sum[0]) << 16) | (ch(8, sum[1]) << 8) | ch(0, sum[2]);
        }
    }
    out
}

/// Crops the largest centred region with the aspect ratio `w:h`; `anchor_y` (0 = top, 1 = bottom)
/// chooses which band is kept when the image is too tall, `anchor_x` likewise when too wide.
pub fn crop_to_aspect(img: &Bitmap, w: i32, h: i32, anchor_x: f32, anchor_y: f32) -> Bitmap {
    let target = w as f64 / h as f64;
    let cur = img.w as f64 / img.h as f64;
    if (cur - target).abs() < 0.005 {
        return img.clone();
    }
    if cur > target {
        let nw = (img.h as f64 * target).round() as i32;
        let x = ((img.w - nw) as f32 * anchor_x.clamp(0.0, 1.0)).round() as i32;
        img.crop(Rect::new(x, 0, nw, img.h))
    } else {
        let nh = (img.w as f64 / target).round() as i32;
        let y = ((img.h - nh) as f32 * anchor_y.clamp(0.0, 1.0)).round() as i32;
        img.crop(Rect::new(0, y, img.w, nh))
    }
}

// ---------------------------------------------------------------------------------------------
// Chroma key and alpha

/// "Magenta-ness" of a colour: how much red and blue exceed green.
fn magentaness(c: u32) -> i32 {
    let (r, g, b) = (((c >> 16) & 255) as i32, ((c >> 8) & 255) as i32, (c & 255) as i32);
    r.min(b) - g
}

/// Estimates the key colour from the image border (AI images rarely hit #FF00FF exactly).
pub fn border_key(img: &Bitmap) -> u32 {
    let mut v = Vec::new();
    for x in 0..img.w {
        v.push(img.get(x, 0));
        v.push(img.get(x, img.h - 1));
    }
    for y in 0..img.h {
        v.push(img.get(0, y));
        v.push(img.get(img.w - 1, y));
    }
    let mut v: Vec<u32> = v.into_iter().filter(|c| c >> 24 != 0 && magentaness(*c) > 60).collect();
    if v.is_empty() {
        return 0xffff_00ff;
    }
    let mid = v.len() / 2;
    let (_, m, _) = v.select_nth_unstable_by_key(mid, |c| magentaness(*c));
    *m
}

/// Removes a magenta background: pixels close to `key` (RGB distance ≤ `tol`) or strongly magenta become
/// transparent; the remaining pixels at the edge lose their magenta fringe (despill).
pub fn chroma_key(img: &Bitmap, key: u32, tol: f32) -> Bitmap {
    let kr = ((key >> 16) & 255) as f32;
    let kg = ((key >> 8) & 255) as f32;
    let kb = (key & 255) as f32;
    let key_m = magentaness(key).max(80);
    let mut out = img.clone();
    for p in &mut out.px {
        if *p >> 24 == 0 {
            *p = 0;
            continue;
        }
        let (r, g, b) = (((*p >> 16) & 255) as f32, ((*p >> 8) & 255) as f32, (*p & 255) as f32);
        let d = ((r - kr).powi(2) + (g - kg).powi(2) + (b - kb).powi(2)).sqrt();
        if d <= tol || magentaness(*p) > key_m * 3 / 4 {
            *p = 0;
        }
    }
    // despill: pixels within 2 px of transparency with a magenta cast
    let (w, h) = (out.w, out.h);
    let near_hole = |x: i32, y: i32, img: &Bitmap| {
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (sx, sy) = (x + dx, y + dy);
                if sx < 0 || sy < 0 || sx >= w || sy >= h || img.get(sx, sy) >> 24 == 0 {
                    return true;
                }
            }
        }
        false
    };
    let snapshot = out.clone();
    for y in 0..h {
        for x in 0..w {
            let c = snapshot.get(x, y);
            if c >> 24 == 0 || !near_hole(x, y, &snapshot) {
                continue;
            }
            let m = magentaness(c);
            if m > key_m / 3 {
                // mostly key colour blended into the edge: drop it
                out.px[(y * w + x) as usize] = 0;
            } else if m > 0 {
                let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
                let m = m as u32;
                out.px[(y * w + x) as usize] = (c & 0xff00_0000) | ((r - m) << 16) | (g << 8) | (b - m);
            }
        }
    }
    out
}

/// Makes alpha binary (≥ `threshold` → opaque).
pub fn binarize_alpha(img: &mut Bitmap, threshold: u32) {
    for p in &mut img.px {
        *p = if *p >> 24 >= threshold { *p | 0xff00_0000 } else { 0 };
    }
}

/// Removes isolated opaque specks (fewer than `min` opaque 8-neighbours), typical chroma-key leftovers.
pub fn despeckle(img: &mut Bitmap, min: usize) {
    let snap = img.clone();
    for y in 0..img.h {
        for x in 0..img.w {
            if snap.get(x, y) >> 24 == 0 {
                continue;
            }
            let mut n = 0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if (dx, dy) != (0, 0) && snap.get(x + dx, y + dy) >> 24 != 0 {
                        n += 1;
                    }
                }
            }
            if n < min {
                img.px[(y * img.w + x) as usize] = 0;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Quantization

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dither {
    None,
    Ordered,
    FloydSteinberg,
}

impl Dither {
    pub fn parse(s: &str) -> Result<Dither> {
        Ok(match s {
            "none" => Dither::None,
            "ordered" => Dither::Ordered,
            "fs" => Dither::FloydSteinberg,
            _ => bail!("unknown dither mode {s} (none|ordered|fs)"),
        })
    }
}

/// A palettized image. Index `transparent` (if any) is fully transparent.
#[derive(Clone, Debug)]
pub struct Indexed {
    pub w: i32,
    pub h: i32,
    /// opaque colours as 0xRRGGBB
    pub palette: Vec<u32>,
    pub transparent: Option<u8>,
    pub idx: Vec<u8>,
}

impl Indexed {
    pub fn to_bitmap(&self) -> Bitmap {
        let px = self
            .idx
            .iter()
            .map(|&i| if Some(i) == self.transparent { 0 } else { 0xff00_0000 | self.palette[i as usize] })
            .collect();
        Bitmap::from_pixels(self.w, self.h, px)
    }
}

struct ColorEntry {
    lab: [f32; 3],
    weight: f32,
}

/// Median cut on weighted colours: returns up to `k` starting centroids.
fn median_cut(entries: &[ColorEntry], k: usize) -> Vec<[f32; 3]> {
    let mut boxes: Vec<Vec<usize>> = vec![(0..entries.len()).collect()];
    let stats = |b: &[usize]| -> (f32, usize, f32) {
        // (weighted spread score, axis, total weight)
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        let mut wsum = 0.0;
        for &i in b {
            for c in 0..3 {
                lo[c] = lo[c].min(entries[i].lab[c]);
                hi[c] = hi[c].max(entries[i].lab[c]);
            }
            wsum += entries[i].weight;
        }
        // chroma axes count a bit less than lightness, like the eye
        let ranges = [hi[0] - lo[0], (hi[1] - lo[1]) * 0.8, (hi[2] - lo[2]) * 0.8];
        let axis = (0..3).max_by(|a, b| ranges[*a].total_cmp(&ranges[*b])).unwrap();
        (ranges[axis] * wsum.sqrt(), axis, wsum)
    };
    while boxes.len() < k {
        let Some((bi, axis)) = boxes
            .iter()
            .enumerate()
            .filter(|(_, b)| b.len() > 1)
            .map(|(i, b)| {
                let (score, axis, _) = stats(b);
                (i, axis, score)
            })
            .max_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(i, axis, _)| (i, axis))
        else {
            break;
        };
        let mut b = std::mem::take(&mut boxes[bi]);
        b.sort_by(|x, y| entries[*x].lab[axis].total_cmp(&entries[*y].lab[axis]));
        let total: f32 = b.iter().map(|i| entries[*i].weight).sum();
        let mut acc = 0.0;
        let mut cut = 1;
        for (j, i) in b.iter().enumerate() {
            acc += entries[*i].weight;
            if acc >= total / 2.0 {
                cut = (j + 1).clamp(1, b.len() - 1);
                break;
            }
        }
        let rest = b.split_off(cut);
        boxes[bi] = b;
        boxes.push(rest);
    }
    boxes
        .iter()
        .map(|b| {
            let mut s = [0f32; 3];
            let mut wsum = 0.0;
            for &i in b {
                for c in 0..3 {
                    s[c] += entries[i].lab[c] * entries[i].weight;
                }
                wsum += entries[i].weight;
            }
            [s[0] / wsum, s[1] / wsum, s[2] / wsum]
        })
        .collect()
}

fn nearest(pal: &[[f32; 3]], c: &[f32; 3]) -> usize {
    let mut best = (f32::MAX, 0);
    for (i, p) in pal.iter().enumerate() {
        let d = dist2(p, c);
        if d < best.0 {
            best = (d, i);
        }
    }
    best.1
}

/// Reduces an image to at most `colors` opaque colours (plus one transparent index if the image
/// has transparent pixels; then at most 255 opaque colours). Pixels with alpha < 128 become transparent.
pub fn quantize(img: &Bitmap, colors: usize, dither: Dither) -> Indexed {
    let has_transparency = img.px.iter().any(|p| p >> 24 < 128);
    let max = colors.clamp(1, 256).min(if has_transparency { 255 } else { 256 });
    let mut hist: HashMap<u32, u32> = HashMap::new();
    for &p in &img.px {
        if p >> 24 >= 128 {
            *hist.entry(p & 0xff_ffff).or_default() += 1;
        }
    }
    let mut keys: Vec<u32> = hist.keys().copied().collect();
    keys.sort_unstable();
    let entries: Vec<ColorEntry> =
        keys.iter().map(|k| ColorEntry { lab: to_oklab(*k), weight: hist[k] as f32 }).collect();

    let (palette_rgb, palette_lab): (Vec<u32>, Vec<[f32; 3]>) = if entries.len() <= max {
        (keys.clone(), entries.iter().map(|e| e.lab).collect())
    } else {
        let mut cent = median_cut(&entries, max);
        // k-means refinement (Lloyd), weighted by pixel counts
        let mut assign = vec![0usize; entries.len()];
        for _ in 0..12 {
            let mut moved = 0usize;
            for (i, e) in entries.iter().enumerate() {
                let n = nearest(&cent, &e.lab);
                if n != assign[i] {
                    moved += 1;
                    assign[i] = n;
                }
            }
            let mut sum = vec![[0f32; 4]; cent.len()];
            for (i, e) in entries.iter().enumerate() {
                let s = &mut sum[assign[i]];
                for c in 0..3 {
                    s[c] += e.lab[c] * e.weight;
                }
                s[3] += e.weight;
            }
            for (c, s) in cent.iter_mut().zip(&sum) {
                if s[3] > 0.0 {
                    *c = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
                }
            }
            if moved * 1000 < entries.len() {
                break;
            }
        }
        // convert to sRGB, merge duplicates created by rounding
        let mut rgb: Vec<u32> = cent.iter().map(|c| from_oklab(*c) & 0xff_ffff).collect();
        rgb.sort_unstable();
        rgb.dedup();
        let lab = rgb.iter().map(|c| to_oklab(*c)).collect();
        (rgb, lab)
    };

    let transparent = has_transparency.then_some(palette_rgb.len() as u8);
    let mut idx = vec![0u8; img.px.len()];
    let (w, h) = (img.w as usize, img.h as usize);
    match dither {
        Dither::None => {
            let mut cache: HashMap<u32, u8> = HashMap::new();
            for (i, &p) in img.px.iter().enumerate() {
                idx[i] = if p >> 24 < 128 {
                    transparent.unwrap()
                } else {
                    *cache.entry(p & 0xff_ffff).or_insert_with(|| nearest(&palette_lab, &to_oklab(p)) as u8)
                };
            }
        }
        Dither::Ordered => {
            const BAYER: [[f32; 4]; 4] = [
                [0.0, 8.0, 2.0, 10.0],
                [12.0, 4.0, 14.0, 6.0],
                [3.0, 11.0, 1.0, 9.0],
                [15.0, 7.0, 13.0, 5.0],
            ];
            let spread = 0.04;
            for y in 0..h {
                for x in 0..w {
                    let p = img.px[y * w + x];
                    idx[y * w + x] = if p >> 24 < 128 {
                        transparent.unwrap()
                    } else {
                        let mut lab = to_oklab(p);
                        lab[0] += (BAYER[y & 3][x & 3] / 16.0 - 0.5) * spread;
                        nearest(&palette_lab, &lab) as u8
                    };
                }
            }
        }
        Dither::FloydSteinberg => {
            let mut err = vec![[0f32; 3]; w * h];
            for y in 0..h {
                for x in 0..w {
                    let i = y * w + x;
                    let p = img.px[i];
                    if p >> 24 < 128 {
                        idx[i] = transparent.unwrap();
                        continue;
                    }
                    let mut lab = to_oklab(p);
                    for c in 0..3 {
                        lab[c] += err[i][c];
                    }
                    let n = nearest(&palette_lab, &lab);
                    idx[i] = n as u8;
                    let e = [
                        (lab[0] - palette_lab[n][0]) * 0.85,
                        (lab[1] - palette_lab[n][1]) * 0.85,
                        (lab[2] - palette_lab[n][2]) * 0.85,
                    ];
                    let mut push = |xx: isize, yy: usize, k: f32| {
                        if xx >= 0 && (xx as usize) < w && yy < h {
                            let j = yy * w + xx as usize;
                            for c in 0..3 {
                                err[j][c] += e[c] * k;
                            }
                        }
                    };
                    push(x as isize + 1, y, 7.0 / 16.0);
                    push(x as isize - 1, y + 1, 3.0 / 16.0);
                    push(x as isize, y + 1, 5.0 / 16.0);
                    push(x as isize + 1, y + 1, 1.0 / 16.0);
                }
            }
        }
    }
    let mut out = Indexed { w: img.w, h: img.h, palette: palette_rgb, transparent, idx };
    compact(&mut out);
    out
}

/// Selective outline, as hand-drawn sprites have: every opaque pixel at the silhouette's edge
/// (a 4-neighbour is transparent or outside) takes the palette colour closest to a darker version
/// of itself (same hue, 45 % lightness), if that is darker. Adds no colours.
pub fn outline(img: &mut Indexed) {
    let labs: Vec<[f32; 3]> = img.palette.iter().map(|&c| to_oklab(c)).collect();
    let (w, h) = (img.w, img.h);
    let t = img.transparent;
    let empty = |idx: &[u8], x: i32, y: i32| {
        x < 0 || y < 0 || x >= w || y >= h || Some(idx[(y * w + x) as usize]) == t
    };
    let old = img.idx.clone();
    for y in 0..h {
        for x in 0..w {
            let i = old[(y * w + x) as usize];
            if Some(i) == t
                || !(empty(&old, x - 1, y)
                    || empty(&old, x + 1, y)
                    || empty(&old, x, y - 1)
                    || empty(&old, x, y + 1))
            {
                continue;
            }
            let lab = labs[i as usize];
            let target = [lab[0] * 0.45, lab[1] * 0.8, lab[2] * 0.8];
            let d = |l: &[f32; 3]| {
                2.0 * (l[0] - target[0]).powi(2) + (l[1] - target[1]).powi(2) + (l[2] - target[2]).powi(2)
            };
            let best = (0..labs.len())
                .filter(|&j| Some(j as u8) != t)
                .min_by(|&a, &b| d(&labs[a]).total_cmp(&d(&labs[b])));
            if let Some(b) = best
                && labs[b][0] < lab[0]
            {
                img.idx[(y * w + x) as usize] = b as u8;
            }
        }
    }
}

/// Drops unused palette entries (and keeps the transparent index last).
fn compact(img: &mut Indexed) {
    let n = img.palette.len() + img.transparent.is_some() as usize;
    let mut used = vec![false; n];
    for &i in &img.idx {
        used[i as usize] = true;
    }
    let mut map = vec![0u8; n];
    let mut pal = Vec::new();
    for (i, c) in img.palette.iter().enumerate() {
        if used[i] {
            map[i] = pal.len() as u8;
            pal.push(*c);
        }
    }
    let transparent = img.transparent.map(|t| {
        map[t as usize] = pal.len() as u8;
        pal.len() as u8
    });
    for i in &mut img.idx {
        *i = map[*i as usize];
    }
    img.palette = pal;
    img.transparent = transparent;
}

/// Writes an 8-bit indexed PNG (transparency via `tRNS`).
pub fn save_indexed(img: &Indexed, path: &Path) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    let file = std::fs::File::create(path).with_context(|| format!("writing {}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.w as u32, img.h as u32);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Eight);
    let mut pal = Vec::with_capacity((img.palette.len() + 1) * 3);
    for c in &img.palette {
        pal.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8]);
    }
    if let Some(t) = img.transparent {
        pal.extend_from_slice(&[0, 0, 0]);
        let mut trns = vec![255u8; t as usize];
        trns.push(0);
        enc.set_trns(trns);
    }
    enc.set_palette(pal);
    let mut w = enc.write_header()?;
    w.write_image_data(&img.idx)?;
    w.finish()?;
    Ok(())
}

/// Facts about an image file used by `assettool check` and `contact`.
#[derive(Clone, Debug)]
pub struct ImageInfo {
    pub w: i32,
    pub h: i32,
    pub colors: usize,
    pub indexed: bool,
    /// some pixels are neither fully transparent nor fully opaque
    pub partial_alpha: bool,
    pub has_transparency: bool,
}

pub fn inspect(path: &Path) -> Result<(Bitmap, ImageInfo)> {
    let decoder = png::Decoder::new(std::io::BufReader::new(
        std::fs::File::open(path).with_context(|| format!("reading {}", path.display()))?,
    ));
    let reader = decoder.read_info()?;
    let indexed = reader.info().color_type == png::ColorType::Indexed;
    let bmp = Bitmap::load_png(path)?;
    let info = ImageInfo {
        w: bmp.w,
        h: bmp.h,
        colors: bmp.count_colors(),
        indexed,
        partial_alpha: bmp.px.iter().any(|p| (1..255).contains(&(p >> 24))),
        has_transparency: bmp.px.iter().any(|p| p >> 24 == 0),
    };
    Ok((bmp, info))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::rgb;

    fn gradient(w: i32, h: i32) -> Bitmap {
        let mut b = Bitmap::new(w, h);
        for y in 0..h {
            for x in 0..w {
                b.set(x, y, rgb((x * 255 / w) as u8, (y * 255 / h) as u8, ((x + y) * 3) as u8));
            }
        }
        b
    }

    #[test]
    fn oklab_roundtrip() {
        for c in [0xff_0000, 0x00_ff00, 0x12_3456, 0xff_ffff, 0, 0x80_8080] {
            assert_eq!(from_oklab(to_oklab(c)) & 0xff_ffff, c);
        }
    }

    #[test]
    fn quantize_limits_colors() {
        let img = gradient(200, 120);
        assert!(img.count_colors() > 256);
        for d in [Dither::None, Dither::Ordered, Dither::FloydSteinberg] {
            let q = quantize(&img, 256, d);
            assert!(q.palette.len() <= 256);
            assert!(q.to_bitmap().count_colors() <= 256);
        }
        let q = quantize(&img, 16, Dither::None);
        assert!(q.to_bitmap().count_colors() <= 16);
    }

    #[test]
    fn quantize_is_exact_for_few_colors() {
        let mut img = Bitmap::filled(10, 10, rgb(10, 20, 30));
        img.set(1, 1, rgb(200, 100, 50));
        img.set(2, 2, 0);
        let q = quantize(&img, 256, Dither::None);
        assert_eq!(q.palette.len(), 2);
        assert_eq!(q.transparent, Some(2));
        assert_eq!(q.to_bitmap().px, img.px);
    }

    #[test]
    fn indexed_png_roundtrip() {
        let dir = std::env::temp_dir().join(format!("gaukler-imgproc-{}", std::process::id()));
        let mut img = gradient(64, 32);
        img.set(0, 0, 0);
        let q = quantize(&img, 255, Dither::None);
        let path = dir.join("q.png");
        save_indexed(&q, &path).unwrap();
        let (bmp, info) = inspect(&path).unwrap();
        assert!(info.indexed && info.has_transparency && !info.partial_alpha);
        assert!(info.colors <= 255);
        assert_eq!(bmp.px, q.to_bitmap().px);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn resize_area_averages() {
        let mut img = Bitmap::new(4, 2);
        for (i, c) in [rgb(0, 0, 0), rgb(255, 255, 255)].iter().cycle().take(8).enumerate() {
            img.px[i] = *c;
        }
        let r = resize_area(&img, 2, 1);
        assert_eq!(r.px[0] & 0xff_ffff, 0x80_8080);
        let r = resize_area(&gradient(300, 200), 320, 160);
        assert_eq!((r.w, r.h), (320, 160));
    }

    #[test]
    fn chroma_key_removes_magenta_and_fringe() {
        let mut img = Bitmap::filled(20, 20, rgb(250, 4, 252));
        for y in 5..15 {
            for x in 5..15 {
                img.set(x, y, rgb(40, 120, 40));
            }
        }
        img.set(4, 10, rgb(180, 60, 170)); // fringe
        let out = chroma_key(&img, border_key(&img), 60.0);
        assert_eq!(out.get(0, 0), 0);
        assert_eq!(out.get(4, 10), 0);
        assert_eq!(out.get(10, 10), rgb(40, 120, 40));
        assert_eq!(out.opaque_bounds(), Some(Rect::new(5, 5, 10, 10)));
    }
}
