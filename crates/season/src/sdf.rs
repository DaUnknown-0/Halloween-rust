//! Pictures out of formulas, in units instead of pixels (`WinterCanvas`): a shape is a function that says how far a point lies from its edge,
//! below 0 inside. Painted once and kept by the caller, or by `SEASON.made(..)`.
//! ```ignore
//! let mut p = Paint::new(0.3, 0.26, 300.0, 0.15, 0.13);                    // width, height, pixels per unit, where 0,0 lies
//! p.shape(|x, y| sdf::circle(x, y, 0.0, 0.0, 0.1), Color::WHITE, LINE, 0.02);
//! p.sprite()
//! ```
use crate::prelude::*;

pub fn circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 { (x - cx).hypot(y - cy) - r }
pub fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 { (((x - cx) / rx).hypot((y - cy) / ry) - 1.0) * rx.min(ry) }
pub fn capsule(x: f32, y: f32, a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
    let (px, py, bx, by) = (x - a.0, y - a.1, b.0 - a.0, b.1 - a.1);
    let h = ((px * bx + py * by) / (bx * bx + by * by).max(1e-6)).clamp(0.0, 1.0);
    (px - bx * h).hypot(py - by * h) - r
}
/// Half width, half height, radius of the corners.
pub fn slab(x: f32, y: f32, cx: f32, cy: f32, half: (f32, f32), r: f32) -> f32 {
    let (qx, qy) = ((x - cx).abs() - half.0 + r, (y - cy).abs() - half.1 + r);
    qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - r
}
pub fn tri(x: f32, y: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    let sign = if (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) < 0.0 { -1.0 } else { 1.0 };
    let half = |a: (f32, f32), b: (f32, f32)| { let (ex, ey) = (b.0 - a.0, b.1 - a.1); -sign * (ex * (y - a.1) - ey * (x - a.0)) / ex.hypot(ey).max(1e-6) };
    half(a, b).max(half(b, c)).max(half(c, a))
}

pub struct Paint { pub w: usize, pub h: usize, ppu: f32, ox: f32, oy: f32, px: Vec<Color> }
fn cover(v: f32) -> f32 { v.clamp(0.0, 1.0) }
impl Paint {
    pub fn new(width: f32, height: f32, ppu: f32, ox: f32, oy: f32) -> Paint {
        let (w, h) = ((width * ppu).ceil() as usize, (height * ppu).ceil() as usize);
        Paint { w, h, ppu, ox, oy, px: vec![Color::CLEAR; w * h] }
    }
    /// Lays a colour over what is there.
    fn blend(&mut self, i: usize, c: Color, part: f32) {
        let a = c.a * part;
        if a <= 0.0 { return; }
        let o = self.px[i];
        let all = a + o.a * (1.0 - a);
        let mix = |new: f32, old: f32| (new * a + old * o.a * (1.0 - a)) / all;
        self.px[i] = Color::new(mix(c.r, o.r), mix(c.g, o.g), mix(c.b, o.b), all);
    }
    fn each(&mut self, sdf: impl Fn(f32, f32) -> f32, mut f: impl FnMut(&mut Self, usize, f32)) {
        let px = 1.0 / self.ppu;
        for j in 0..self.h { let y = (j as f32 + 0.5) * px - self.oy; for i in 0..self.w { let d = sdf((i as f32 + 0.5) * px - self.ox, y); f(self, j * self.w + i, d); } }
    }
    /// Everything inside. `soft`: width of the faded edge, 0 one pixel.
    pub fn fill(&mut self, sdf: impl Fn(f32, f32) -> f32, c: Color, soft: f32) {
        let f = if soft > 0.0 { soft } else { 1.0 / self.ppu };
        self.each(sdf, |p, i, d| if d <= f { p.blend(i, c, cover(0.5 - d / f)) });
    }
    /// In the look of the game: with a dark line along the inside of the edge.
    pub fn shape(&mut self, sdf: impl Fn(f32, f32) -> f32, fill: Color, line: Color, width: f32) {
        let px = 1.0 / self.ppu;
        self.each(sdf, |p, i, d| if d <= px { p.blend(i, line, cover(0.5 - d / px)); p.blend(i, fill, cover(0.5 - (d + width) / px)); });
    }
    /// Alpha times this, one value per pixel, rows from the bottom.
    pub fn mask(&mut self, k: &[f32]) { for (p, k) in self.px.iter_mut().zip(k) { p.a *= k; } }
    /// Stretches a picture over the whole, rows from the bottom.
    pub fn blit(&mut self, src: &[Color32], sw: usize, sh: usize, alpha: f32) {
        if sw < 1 || sh < 1 || src.len() < sw * sh { return; }
        for j in 0..self.h {
            let v = (j as f32 + 0.5) / self.h as f32 * sh as f32 - 0.5;
            let y0 = (v.floor() as i32).clamp(0, sh as i32 - 1) as usize;
            let (y1, fy) = ((y0 + 1).min(sh - 1), cover(v - y0 as f32));
            for i in 0..self.w {
                let u = (i as f32 + 0.5) / self.w as f32 * sw as f32 - 0.5;
                let x0 = (u.floor() as i32).clamp(0, sw as i32 - 1) as usize;
                let (x1, fx) = ((x0 + 1).min(sw - 1), cover(u - x0 as f32));
                // colours by their alpha, or the clear surroundings bleed into the rim
                let l = [(src[y0 * sw + x0], (1.0 - fx) * (1.0 - fy)), (src[y0 * sw + x1], fx * (1.0 - fy)), (src[y1 * sw + x0], (1.0 - fx) * fy), (src[y1 * sw + x1], fx * fy)].map(|(c, k)| (c, k * c.a as f32));
                let sum: f32 = l.iter().map(|x| x.1).sum();
                if sum <= 0.0 { continue; }
                let mix = |f: fn(&Color32) -> u8| l.iter().map(|(c, k)| f(c) as f32 * k).sum::<f32>() / sum / 255.0;
                let c = Color::new(mix(|c| c.r), mix(|c| c.g), mix(|c| c.b), sum / 255.0 * alpha);
                self.blend(j * self.w + i, c, 1.0);
            }
        }
    }
    pub fn at(&self, x: usize, y: usize) -> Color { self.px[y * self.w + x] }
    pub fn sprite(&self) -> Sprite {
        let t = common::ui::paint_colors(self.w as i32, self.h as i32, |x, y| self.at(x as usize, self.h - 1 - y as usize));
        crate::art::cut(t, crate::art::whole(t), v2(self.ox * self.ppu / self.w as f32, self.oy * self.ppu / self.h as f32), self.ppu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        assert_eq!(circle(3.0, 4.0, 0.0, 0.0, 5.0), 0.0);
        assert!((slab(2.0, 0.0, 0.0, 0.0, (1.0, 1.0), 0.2) - 1.0).abs() < 1e-6 && slab(0.0, 0.0, 0.0, 0.0, (1.0, 1.0), 0.2) < 0.0);
        assert!((capsule(0.0, 2.0, (-1.0, 0.0), (1.0, 0.0), 0.5) - 1.5).abs() < 1e-6);
        assert!(tri(0.0, 0.0, (-1.0, 1.0), (1.0, 1.0), (0.0, -1.0)) < 0.0 && tri(0.0, 2.0, (-1.0, 1.0), (1.0, 1.0), (0.0, -1.0)) > 0.0);
    }
    #[test]
    fn line_and_fill() {
        let mut p = Paint::new(1.0, 1.0, 20.0, 0.5, 0.5);
        p.shape(|x, y| circle(x, y, 0.0, 0.0, 0.4), Color::WHITE, Color::BLACK, 0.1);
        assert_eq!((p.at(10, 10), p.at(0, 0).a), (Color::WHITE, 0.0));
        assert!(p.at(10, 3).r < 0.1 && p.at(10, 3).a > 0.9);
    }
}
