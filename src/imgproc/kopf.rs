//! Content-adaptive downscaling after Kopf, Shamir and Peers, "Content-Adaptive Image Downscaling"
//! (SIGGRAPH Asia 2013), following the authors' pseudocode.
//!
//! Every output pixel is a kernel: a spatial Gaussian (mean, covariance) times a colour Gaussian
//! (mean, variance). EM fits the kernels to the input: a kernel takes the input pixels that match its
//! colour, bends along edges and stays out of regions that belong to its neighbours. Thin dark lines,
//! eyes and highlights therefore keep their own pixels instead of being averaged into their
//! surroundings, which is what makes box-filtered sprites look muddy.
//!
//! Positions are in output pixels (kernel `k` sits at the centre of its cell); the paper's limits for
//! the mean (a quarter cell) and the covariance (eigenvalues 0.05…0.1) are in these units. Colours are
//! OKLab plus a transparency channel, so the silhouette is an edge like any other.

use super::{from_oklab, to_oklab};
use crate::gfx::Bitmap;

/// EM rounds at most. The colour variance starts tiny and grows by 10 % per round where kernels
/// misbehave, so the fit takes about 100 rounds to settle.
const MAX_ROUNDS: usize = 200;
/// Larger inputs are first area-averaged to this many pixels per output pixel: the cost grows with
/// the input size, and 4 keeps as much detail as the full input in tests (sprites 15× smaller).
const PRESCALE: f32 = 4.0;
/// A round that moves no mean further than this (output pixels), no colour further than
/// `COLOR_EPS` and softens no kernel ends the fit.
const MOVE_EPS: f32 = 1e-3;
const COLOR_EPS: f32 = 1e-3;
/// Kernels reach two cells in every direction.
const REACH: f32 = 2.0;
/// Shape constraints (the paper's constants, here per unit of kernel weight and with a unit
/// direction): a kernel whose weight reaches far towards a neighbour (one-sided mean squared
/// distance in cells; about 0.06 for an even split, 0.2 when it takes half the neighbour's cell)
/// dominates it; a hard edge (overlap below `EDGE_F`, about 0.08 for an even split) that does not
/// run across the line to the neighbour is a staircase. Both soften the colour term.
const DOMINANT_S: f32 = 0.2;
const EDGE_F: f32 = 0.08;
const STAIR_COS: f32 = 0.906; // cos 25°

struct Kernel {
    /// cell centre
    c: [f32; 2],
    mu: [f32; 2],
    /// covariance xx, xy, yy
    cov: [f32; 3],
    nu: [f32; 4],
    sigma: f32,
    /// input pixel box the kernel can reach
    x0: usize,
    y0: usize,
    bw: usize,
    bh: usize,
    /// normalized kernel values γ_k over the box
    g: Vec<f32>,
}

impl Kernel {
    fn at(&self, x: usize, y: usize) -> f32 {
        if x < self.x0 || y < self.y0 || x >= self.x0 + self.bw || y >= self.y0 + self.bh {
            return 0.0;
        }
        self.g[(y - self.y0) * self.bw + x - self.x0]
    }
}

/// Downscales `img` to `w`×`h`. Alpha is treated as binary (≥ 128 opaque) and comes out binary.
/// Falls back to area averaging when a side would grow. Takes about a second per 30×40 sprite.
pub fn downscale(img: &Bitmap, w: i32, h: i32) -> Bitmap {
    let (wo, ho) = (w.max(1) as usize, h.max(1) as usize);
    if wo > img.w as usize || ho > img.h as usize {
        return super::resize_area(img, w, h);
    }
    let pre_img;
    let img = if img.w as f32 > wo as f32 * PRESCALE || img.h as f32 > ho as f32 * PRESCALE {
        let f = (wo as f32 * PRESCALE / img.w as f32).max(ho as f32 * PRESCALE / img.h as f32);
        let mut p =
            super::resize_area(img, (img.w as f32 * f).round() as i32, (img.h as f32 * f).round() as i32);
        super::binarize_alpha(&mut p, 128);
        pre_img = p;
        &pre_img
    } else {
        img
    };
    let (wi, hi) = (img.w as usize, img.h as usize);
    let (rx, ry) = (wi as f32 / wo as f32, hi as f32 / ho as f32);
    let col: Vec<[f32; 4]> = img
        .px
        .iter()
        .map(|&c| {
            if c >> 24 < 128 {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                let l = to_oklab(c & 0xff_ffff);
                [l[0], l[1], l[2], 0.0]
            }
        })
        .collect();
    let pos = |x: usize, y: usize| [(x as f32 + 0.5) / rx, (y as f32 + 0.5) / ry];

    let mut ks: Vec<Kernel> = (0..ho)
        .flat_map(|ky| (0..wo).map(move |kx| (kx, ky)))
        .map(|(kx, ky)| {
            let c = [kx as f32 + 0.5, ky as f32 + 0.5];
            let x0 = ((c[0] - REACH) * rx).floor().max(0.0) as usize;
            let x1 = (((c[0] + REACH) * rx).ceil() as usize).min(wi);
            let y0 = ((c[1] - REACH) * ry).floor().max(0.0) as usize;
            let y1 = (((c[1] + REACH) * ry).ceil() as usize).min(hi);
            Kernel {
                c,
                mu: c,
                cov: [1.0 / 9.0, 0.0, 1.0 / 9.0],
                nu: [0.5, 0.0, 0.0, 0.5],
                sigma: 1e-4,
                x0,
                y0,
                bw: x1 - x0,
                bh: y1 - y0,
                g: vec![0.0; (x1 - x0) * (y1 - y0)],
            }
        })
        .collect();
    let mut lw: Vec<Vec<f64>> = ks.iter().map(|k| vec![0.0; k.g.len()]).collect();

    for _ in 0..MAX_ROUNDS {
        let before: Vec<([f32; 2], [f32; 4])> = ks.iter().map(|k| (k.mu, k.nu)).collect();
        e_step(&mut ks, &col, wi, &mut lw, &pos);
        m_step(&mut ks, &col, wi, &pos);
        let softened = c_step(&mut ks, wo, ho, &pos);
        let (mut moved, mut recolored) = (0f32, 0f32);
        for (k, (mu, nu)) in ks.iter().zip(&before) {
            moved = moved.max((k.mu[0] - mu[0]).abs()).max((k.mu[1] - mu[1]).abs());
            recolored = recolored.max((0..4).map(|i| (k.nu[i] - nu[i]).abs()).fold(0.0, f32::max));
        }
        if moved < MOVE_EPS && recolored < COLOR_EPS && softened == 0 {
            break;
        }
    }

    let mut out = Bitmap::new(wo as i32, ho as i32);
    for (k, kn) in ks.iter().enumerate() {
        // the final colour from the opaque pixels the kernel covers
        let (mut acc, mut opaque, mut total) = ([0f32; 3], 0f32, 0f32);
        for by in 0..kn.bh {
            for bx in 0..kn.bw {
                let g = kn.g[by * kn.bw + bx];
                let c = col[(kn.y0 + by) * wi + kn.x0 + bx];
                total += g;
                if c[3] == 0.0 {
                    opaque += g;
                    for i in 0..3 {
                        acc[i] += g * c[i];
                    }
                }
            }
        }
        if total > 0.0 && opaque / total >= 0.5 {
            out.px[k] = from_oklab([acc[0] / opaque, acc[1] / opaque, acc[2] / opaque]);
        }
    }
    out
}

/// Computes γ_k for every kernel. In the log domain and in f64: with the tiny starting colour
/// variance the weights of pixels in a foreign colour underflow, but the per-pixel normalization
/// must still hand those pixels to the best-fitting kernel (that is how thin lines get a kernel).
fn e_step(
    ks: &mut [Kernel],
    col: &[[f32; 4]],
    wi: usize,
    lw: &mut [Vec<f64>],
    pos: &dyn Fn(usize, usize) -> [f32; 2],
) {
    let mut pmax = vec![f64::NEG_INFINITY; col.len()];
    for (k, lk) in ks.iter().zip(lw.iter_mut()) {
        let [a, b, c] = k.cov.map(f64::from);
        let det = (a * c - b * b).max(1e-12);
        let inv = [c / det, -b / det, a / det];
        let s2 = 2.0 * f64::from(k.sigma).powi(2);
        let mut top = f64::NEG_INFINITY;
        for by in 0..k.bh {
            for bx in 0..k.bw {
                let (x, y) = (k.x0 + bx, k.y0 + by);
                let p = pos(x, y);
                let (dx, dy) = (f64::from(p[0] - k.mu[0]), f64::from(p[1] - k.mu[1]));
                let q = inv[0] * dx * dx + 2.0 * inv[1] * dx * dy + inv[2] * dy * dy;
                let cc = col[y * wi + x];
                let dc: f64 = (0..4).map(|i| f64::from(cc[i] - k.nu[i]).powi(2)).sum();
                let e = -0.5 * q - dc / s2;
                lk[by * k.bw + bx] = e;
                top = top.max(e);
            }
        }
        // normalize per kernel: subtract log Σ exp
        let lse = top + lk.iter().map(|e| (e - top).exp()).sum::<f64>().ln();
        for by in 0..k.bh {
            for bx in 0..k.bw {
                let e = &mut lk[by * k.bw + bx];
                *e -= lse;
                let i = (k.y0 + by) * wi + k.x0 + bx;
                pmax[i] = pmax[i].max(*e);
            }
        }
    }
    // normalize per pixel over all kernels that reach it
    let mut psum = vec![0f64; col.len()];
    for (k, lk) in ks.iter().zip(lw.iter()) {
        for by in 0..k.bh {
            for bx in 0..k.bw {
                let i = (k.y0 + by) * wi + k.x0 + bx;
                psum[i] += (lk[by * k.bw + bx] - pmax[i]).exp();
            }
        }
    }
    for (k, lk) in ks.iter_mut().zip(lw.iter()) {
        for by in 0..k.bh {
            for bx in 0..k.bw {
                let i = (k.y0 + by) * wi + k.x0 + bx;
                let j = by * k.bw + bx;
                k.g[j] = ((lk[j] - pmax[i]).exp() / psum[i]) as f32;
            }
        }
    }
}

fn m_step(ks: &mut [Kernel], col: &[[f32; 4]], wi: usize, pos: &dyn Fn(usize, usize) -> [f32; 2]) {
    for k in ks.iter_mut() {
        let (mut total, mut m, mut cov, mut nu) = (0f32, [0f32; 2], [0f32; 3], [0f32; 4]);
        for by in 0..k.bh {
            for bx in 0..k.bw {
                let g = k.g[by * k.bw + bx];
                if g == 0.0 {
                    continue;
                }
                let (x, y) = (k.x0 + bx, k.y0 + by);
                let p = pos(x, y);
                let (dx, dy) = (p[0] - k.mu[0], p[1] - k.mu[1]);
                total += g;
                m[0] += g * p[0];
                m[1] += g * p[1];
                cov[0] += g * dx * dx;
                cov[1] += g * dx * dy;
                cov[2] += g * dy * dy;
                let c = col[y * wi + x];
                for i in 0..4 {
                    nu[i] += g * c[i];
                }
            }
        }
        if total <= 1e-9 {
            continue;
        }
        let m = [m[0] / total, m[1] / total];
        let nu = nu.map(|v| v / total);
        k.mu = m;
        k.cov = cov.map(|v| v / total);
        k.nu = nu;
    }
}

/// Clamps the eigenvalues of a symmetric 2×2 matrix.
fn clamp_eigen(cov: [f32; 3], lo: f32, hi: f32) -> [f32; 3] {
    let [a, b, c] = cov;
    let mean = (a + c) / 2.0;
    let r = (((a - c) / 2.0).powi(2) + b * b).sqrt();
    let (l1, l2) = (mean + r, mean - r);
    // eigenvector of l1
    let (vx, vy) = if b.abs() > 1e-12 {
        (l1 - c, b)
    } else if a >= c {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    };
    let n = (vx * vx + vy * vy).sqrt();
    let (vx, vy) = (vx / n, vy / n);
    let (l1, l2) = (l1.clamp(lo, hi), l2.clamp(lo, hi));
    // l1 v vᵀ + l2 u uᵀ with u ⟂ v
    [l1 * vx * vx + l2 * vy * vy, (l1 - l2) * vx * vy, l1 * vy * vy + l2 * vx * vx]
}

/// Returns how many kernels got a softer colour term.
fn c_step(ks: &mut [Kernel], wo: usize, ho: usize, pos: &dyn Fn(usize, usize) -> [f32; 2]) -> usize {
    let idx = |x: i32, y: i32| -> Option<usize> {
        (x >= 0 && y >= 0 && (x as usize) < wo && (y as usize) < ho).then(|| y as usize * wo + x as usize)
    };
    // spatial constraints: pull each mean towards its 4-neighbours' and keep it in its cell
    let pulled: Vec<[f32; 2]> = (0..ks.len())
        .map(|k| {
            let (kx, ky) = ((k % wo) as i32, (k / wo) as i32);
            let (mut s, mut n) = ([0f32; 2], 0.0);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if let Some(j) = idx(kx + dx, ky + dy) {
                    s[0] += ks[j].mu[0];
                    s[1] += ks[j].mu[1];
                    n += 1.0;
                }
            }
            if n == 0.0 { ks[k].mu } else { [s[0] / n, s[1] / n] }
        })
        .collect();
    for (k, p) in ks.iter_mut().zip(&pulled) {
        for i in 0..2 {
            k.mu[i] = (0.5 * k.mu[i] + 0.5 * p[i]).clamp(k.c[i] - 0.25, k.c[i] + 0.25);
        }
        k.cov = clamp_eigen(k.cov, 0.05, 0.1);
    }
    // shape constraints
    let mut soften = vec![false; ks.len()];
    for k in 0..ks.len() {
        let (kx, ky) = ((k % wo) as i32, (k / wo) as i32);
        let kn = &ks[k];
        let total: f32 = kn.g.iter().sum();
        if total <= 1e-9 {
            continue;
        }
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let Some(n) = idx(kx + dx, ky + dy) else { continue };
            let nn = &ks[n];
            let dl = ((dx * dx + dy * dy) as f32).sqrt();
            let d = [dx as f32 / dl, dy as f32 / dl];
            let (mut s, mut f) = (0f32, 0f32);
            // ρ = γk / (γk + γn) over the box, for the edge orientation
            let mut rho = vec![f32::NAN; kn.bw * kn.bh];
            for by in 0..kn.bh {
                for bx in 0..kn.bw {
                    let (x, y) = (kn.x0 + bx, kn.y0 + by);
                    let gk = kn.g[by * kn.bw + bx];
                    let gn = nn.at(x, y);
                    if gk + gn > 1e-6 {
                        rho[by * kn.bw + bx] = gk / (gk + gn);
                    }
                    if gk == 0.0 {
                        continue;
                    }
                    let p = pos(x, y);
                    let t = ((p[0] - kn.mu[0]) * d[0] + (p[1] - kn.mu[1]) * d[1]).max(0.0);
                    s += gk * t * t;
                    f += gk * gn;
                }
            }
            let (s, f) = (s / total, f / total);
            let mut o = [0f32; 2];
            for by in 1..kn.bh.saturating_sub(1) {
                for bx in 1..kn.bw.saturating_sub(1) {
                    let at = |x: usize, y: usize| rho[y * kn.bw + x];
                    let gx = at(bx + 1, by) - at(bx - 1, by);
                    let gy = at(bx, by + 1) - at(bx, by - 1);
                    if gx.is_finite() && gy.is_finite() {
                        o[0] += gx;
                        o[1] += gy;
                    }
                }
            }
            let on = (o[0] * o[0] + o[1] * o[1]).sqrt();
            let stair = on > 1e-6 && ((d[0] * o[0] + d[1] * o[1]).abs() / on) < STAIR_COS;
            if s > DOMINANT_S || (f < EDGE_F && stair) {
                soften[k] = true;
                soften[n] = true;
            }
        }
    }
    for (k, &s) in ks.iter_mut().zip(&soften) {
        if s {
            k.sigma *= 1.1;
        }
    }
    soften.iter().filter(|&&s| s).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigen_clamp_keeps_axes() {
        let c = clamp_eigen([1.0, 0.0, 0.01], 0.05, 0.1);
        assert!((c[0] - 0.1).abs() < 1e-6 && c[1].abs() < 1e-6 && (c[2] - 0.05).abs() < 1e-6);
        let c = clamp_eigen([0.075, 0.0, 0.075], 0.05, 0.1);
        assert!((c[0] - 0.075).abs() < 1e-6 && (c[2] - 0.075).abs() < 1e-6);
    }

    #[test]
    fn a_thin_line_survives() {
        // 32×32 light grey with a 2-pixel black vertical line, scaled 8×: box filtering gives a
        // 25 % grey column; the adaptive kernels keep a dark column
        let mut img = Bitmap::filled(32, 32, 0xffc0c0c0);
        for y in 0..32 {
            img.set(12, y, 0xff000000);
            img.set(13, y, 0xff000000);
        }
        let out = downscale(&img, 4, 4);
        let dark = (0..4).filter(|&x| out.get(x, 2) & 0xff < 0x40).count();
        assert_eq!(dark, 1, "{:x?}", out.px);
        let bg = out.get(0, 0);
        assert!((0..3).all(|i| ((bg >> (8 * i)) & 255).abs_diff(0xc0) <= 2), "{bg:x}");
    }
}
