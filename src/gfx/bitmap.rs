use super::{Rect, blend};
use anyhow::{Context, Result};
use std::path::Path;

/// A 32-bit ARGB pixel buffer with an optional clip rectangle.
#[derive(Clone, Debug)]
pub struct Bitmap {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    clip: Rect,
}

/// Options for [`Bitmap::draw`].
#[derive(Clone, Copy, Debug)]
pub struct BlitOpts {
    /// Source rectangle; `None` means the whole image.
    pub src: Option<Rect>,
    /// Destination size; `None` means the size of the source rectangle.
    pub size: Option<(i32, i32)>,
    pub flip_x: bool,
    /// 0..=255, multiplied with the source alpha.
    pub opacity: u32,
    /// If set, every opaque source pixel is drawn in this color (silhouettes, outlines).
    pub tint: Option<u32>,
}

impl Default for BlitOpts {
    fn default() -> Self {
        BlitOpts { src: None, size: None, flip_x: false, opacity: 255, tint: None }
    }
}

impl Bitmap {
    pub fn new(w: i32, h: i32) -> Self {
        Self::filled(w, h, 0)
    }

    pub fn filled(w: i32, h: i32, color: u32) -> Self {
        let w = w.max(0);
        let h = h.max(0);
        Bitmap { w, h, px: vec![color; (w * h) as usize], clip: Rect::new(0, 0, w, h) }
    }

    pub fn from_pixels(w: i32, h: i32, px: Vec<u32>) -> Self {
        assert_eq!(px.len(), (w * h) as usize);
        Bitmap { w, h, px, clip: Rect::new(0, 0, w, h) }
    }

    pub fn rect(&self) -> Rect {
        Rect::new(0, 0, self.w, self.h)
    }

    pub fn clip(&self) -> Rect {
        self.clip
    }

    /// Sets the clip rectangle (intersected with the bitmap bounds) and returns the old one.
    pub fn set_clip(&mut self, r: Rect) -> Rect {
        let old = self.clip;
        self.clip = r.intersect(&self.rect());
        old
    }

    pub fn reset_clip(&mut self) {
        self.clip = self.rect();
    }

    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.px[(y * self.w + x) as usize] }
    }

    /// Plots a pixel, blending by its alpha, respecting the clip.
    #[inline]
    pub fn plot(&mut self, x: i32, y: i32, c: u32) {
        if self.clip.contains(x, y) {
            let i = (y * self.w + x) as usize;
            self.px[i] = blend(self.px[i], c, 255);
        }
    }

    /// Sets a pixel without blending (ignores clip).
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    pub fn clear(&mut self, c: u32) {
        self.px.fill(c);
    }

    pub fn fill_rect(&mut self, r: Rect, c: u32) {
        let r = r.intersect(&self.clip);
        if r.is_empty() {
            return;
        }
        let opaque = (c >> 24) == 255;
        for y in r.y..r.bottom() {
            let row = (y * self.w) as usize;
            let slice = &mut self.px[row + r.x as usize..row + r.right() as usize];
            if opaque {
                slice.fill(c);
            } else {
                for p in slice {
                    *p = blend(*p, c, 255);
                }
            }
        }
    }

    pub fn hline(&mut self, x0: i32, x1: i32, y: i32, c: u32) {
        let (a, b) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        self.fill_rect(Rect::new(a, y, b - a + 1, 1), c);
    }

    pub fn vline(&mut self, x: i32, y0: i32, y1: i32, c: u32) {
        let (a, b) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        self.fill_rect(Rect::new(x, a, 1, b - a + 1), c);
    }

    pub fn stroke_rect(&mut self, r: Rect, c: u32) {
        if r.is_empty() {
            return;
        }
        self.hline(r.x, r.right() - 1, r.y, c);
        self.hline(r.x, r.right() - 1, r.bottom() - 1, c);
        self.vline(r.x, r.y + 1, r.bottom() - 2, c);
        self.vline(r.right() - 1, r.y + 1, r.bottom() - 2, c);
    }

    /// Bresenham line.
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        self.line_pattern(x0, y0, x1, y1, c, u32::MAX);
    }

    /// Line with a 32-step on/off pattern (bit set = draw), for dashed overlays.
    pub fn line_pattern(&mut self, mut x0: i32, mut y0: i32, x1: i32, y1: i32, c: u32, pattern: u32) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut step = 0u32;
        loop {
            if pattern & (1 << (step % 32)) != 0 {
                self.plot(x0, y0, c);
            }
            step += 1;
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Fills a polygon (even-odd rule) given as integer points.
    pub fn fill_polygon(&mut self, pts: &[(i32, i32)], c: u32) {
        if pts.len() < 3 {
            return;
        }
        let ymin = pts.iter().map(|p| p.1).min().unwrap().max(self.clip.y);
        let ymax = pts.iter().map(|p| p.1).max().unwrap().min(self.clip.bottom() - 1);
        let mut xs: Vec<i32> = Vec::new();
        for y in ymin..=ymax {
            xs.clear();
            let fy = y as f32 + 0.5;
            for i in 0..pts.len() {
                let (ax, ay) = pts[i];
                let (bx, by) = pts[(i + 1) % pts.len()];
                let (ay, by) = (ay as f32, by as f32);
                if (ay <= fy && by > fy) || (by <= fy && ay > fy) {
                    let t = (fy - ay) / (by - ay);
                    xs.push((ax as f32 + t * (bx - ax) as f32).round() as i32);
                }
            }
            xs.sort_unstable();
            for pair in xs.chunks(2) {
                if let [a, b] = pair
                    && b > a
                {
                    self.fill_rect(Rect::new(*a, y, b - a, 1), c);
                }
            }
        }
    }

    pub fn stroke_polygon(&mut self, pts: &[(i32, i32)], c: u32, closed: bool) {
        for i in 0..pts.len() {
            if i + 1 == pts.len() && !closed {
                break;
            }
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            self.line(a.0, a.1, b.0, b.1, c);
        }
    }

    /// Draws `src` at (x, y) with alpha.
    pub fn blit(&mut self, src: &Bitmap, x: i32, y: i32) {
        self.draw(src, x, y, BlitOpts::default());
    }

    /// General blit: source rect, nearest-neighbour scaling, horizontal flip, opacity, tint.
    pub fn draw(&mut self, src: &Bitmap, x: i32, y: i32, o: BlitOpts) {
        let sr = o.src.unwrap_or(src.rect()).intersect(&src.rect());
        if sr.is_empty() || o.opacity == 0 {
            return;
        }
        let (dw, dh) = o.size.unwrap_or((sr.w, sr.h));
        if dw <= 0 || dh <= 0 {
            return;
        }
        let dst = Rect::new(x, y, dw, dh).intersect(&self.clip);
        if dst.is_empty() {
            return;
        }
        let unscaled = dw == sr.w && dh == sr.h;
        for dy in dst.y..dst.bottom() {
            let ly = dy - y;
            let sy = if unscaled { sr.y + ly } else { sr.y + (ly * sr.h) / dh };
            let srow = (sy * src.w) as usize;
            let drow = (dy * self.w) as usize;
            for dx in dst.x..dst.right() {
                let mut lx = dx - x;
                if o.flip_x {
                    lx = dw - 1 - lx;
                }
                let sx = if unscaled { sr.x + lx } else { sr.x + (lx * sr.w) / dw };
                let mut c = src.px[srow + sx as usize];
                let a = c >> 24;
                if a == 0 {
                    continue;
                }
                if let Some(t) = o.tint {
                    c = (c & 0xff00_0000) | (t & 0x00ff_ffff);
                }
                let di = drow + dx as usize;
                if a == 255 && o.opacity == 255 {
                    self.px[di] = c;
                } else {
                    self.px[di] = blend(self.px[di], c, o.opacity);
                }
            }
        }
    }

    /// Copies a sub-rectangle into a new bitmap.
    pub fn crop(&self, r: Rect) -> Bitmap {
        let r = r.intersect(&self.rect());
        let mut out = Bitmap::new(r.w, r.h);
        for y in 0..r.h {
            let s = ((r.y + y) * self.w + r.x) as usize;
            let d = (y * r.w) as usize;
            out.px[d..d + r.w as usize].copy_from_slice(&self.px[s..s + r.w as usize]);
        }
        out
    }

    /// Bounding box of all non-transparent pixels.
    pub fn opaque_bounds(&self) -> Option<Rect> {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, -1, -1);
        for y in 0..self.h {
            for x in 0..self.w {
                if self.px[(y * self.w + x) as usize] >> 24 != 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        (x1 >= 0).then(|| Rect::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1))
    }

    /// Number of distinct RGB values among non-transparent pixels.
    pub fn count_colors(&self) -> usize {
        let mut v: Vec<u32> = self.px.iter().filter(|c| **c >> 24 != 0).map(|c| c & 0xff_ffff).collect();
        v.sort_unstable();
        v.dedup();
        v.len()
    }

    pub fn load_png(path: &Path) -> Result<Bitmap> {
        let bytes = crate::vfs::read(path).with_context(|| format!("loading {}", path.display()))?;
        let img = image::load_from_memory(&bytes)
            .with_context(|| format!("loading {}", path.display()))?
            .to_rgba8();
        Ok(Self::from_rgba(img.width() as i32, img.height() as i32, img.as_raw()))
    }

    pub fn from_rgba(w: i32, h: i32, raw: &[u8]) -> Bitmap {
        let px = raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| ((p[3] as u32) << 24) | ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | p[2] as u32)
            .collect();
        Bitmap::from_pixels(w, h, px)
    }

    pub fn to_rgba(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity(self.px.len() * 4);
        for &c in &self.px {
            raw.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8]);
        }
        raw
    }

    pub fn save_png(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        image::save_buffer(
            path,
            &self.to_rgba(),
            self.w as u32,
            self.h as u32,
            image::ExtendedColorType::Rgba8,
        )
        .with_context(|| format!("writing {}", path.display()))
    }

    /// The bitmap as PNG file bytes.
    pub fn encode_png(&self) -> Result<Vec<u8>> {
        use image::ImageEncoder;
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out).write_image(
            &self.to_rgba(),
            self.w as u32,
            self.h as u32,
            image::ExtendedColorType::Rgba8,
        )?;
        Ok(out)
    }

    /// Makes all pixels fully opaque (for screenshots of canvases).
    pub fn opaque(mut self) -> Self {
        for p in &mut self.px {
            *p |= 0xff00_0000;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::rgb;

    #[test]
    fn blit_respects_alpha_and_clip() {
        let mut dst = Bitmap::filled(4, 4, rgb(0, 0, 0));
        let mut src = Bitmap::new(2, 2);
        src.set(0, 0, rgb(255, 0, 0));
        dst.set_clip(Rect::new(0, 0, 3, 3));
        dst.blit(&src, 2, 2);
        assert_eq!(dst.get(2, 2), rgb(255, 0, 0));
        assert_eq!(dst.get(3, 3), rgb(0, 0, 0));
        dst.blit(&src, 0, 0);
        assert_eq!(dst.get(1, 1), rgb(0, 0, 0)); // transparent pixel
    }

    #[test]
    fn scaled_and_flipped_blit() {
        let mut src = Bitmap::new(2, 1);
        src.set(0, 0, rgb(255, 0, 0));
        src.set(1, 0, rgb(0, 255, 0));
        let mut dst = Bitmap::filled(4, 2, 0);
        dst.draw(&src, 0, 0, BlitOpts { size: Some((4, 2)), flip_x: true, ..Default::default() });
        assert_eq!(dst.get(0, 0), rgb(0, 255, 0));
        assert_eq!(dst.get(3, 1), rgb(255, 0, 0));
    }

    #[test]
    fn png_roundtrip() {
        let mut b = Bitmap::new(3, 2);
        b.set(1, 1, rgb(10, 20, 30));
        let p = std::env::temp_dir().join("gaukler_png_roundtrip.png");
        b.save_png(&p).unwrap();
        let c = Bitmap::load_png(&p).unwrap();
        assert_eq!(c.get(1, 1), rgb(10, 20, 30));
        assert_eq!(c.get(0, 0) >> 24, 0);
        assert_eq!(c.count_colors(), 1);
    }

    #[test]
    fn polygon_fill() {
        let mut b = Bitmap::filled(10, 10, 0);
        b.fill_polygon(&[(0, 0), (10, 0), (10, 10), (0, 10)], rgb(1, 2, 3));
        assert_eq!(b.get(5, 5), rgb(1, 2, 3));
        assert_eq!(b.get(9, 9), rgb(1, 2, 3));
    }
}
