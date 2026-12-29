//! A small drawing board for pictures that have no file: soft edges, y goes up like on the screen (`TreatFx.Canvas`, `CookieFx.Canvas`).
//! ```ignore
//! let mut c = Canvas::new(128, 128);
//! c.disc(64.0, 70.0, 46.0, Color::rgb(0.32, 0.26, 0.42));
//! let s = SEASON.made("omen raven", || Some(c.sprite(1.0)));     // one unit wide
//! ```
use crate::prelude::*;

#[derive(Clone)]
pub struct Canvas { pub w: i32, pub h: i32, px: Vec<Color> }
impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas { Canvas { w, h, px: vec![Color::CLEAR; (w * h) as usize] } }
    pub fn at(&self, x: i32, y: i32) -> Color { if x < 0 || y < 0 || x >= self.w || y >= self.h { Color::CLEAR } else { self.px[(y * self.w + x) as usize] } }
    fn put(&mut self, x: i32, y: i32, c: Color, cover: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || cover <= 0.0 { return; }
        let a = c.a * cover.clamp(0.0, 1.0);
        let d = &mut self.px[(y * self.w + x) as usize];
        let under = d.a * (1.0 - a);
        let all = a + under;
        if all > 0.0 { *d = Color::new((c.r * a + d.r * under) / all, (c.g * a + d.g * under) / all, (c.b * a + d.b * under) / all, all); }
    }
    /// Every pixel of a box, by its middle.
    fn each(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Color, cover: impl Fn(f32, f32) -> f32) {
        for y in (y0 as i32).max(0)..=(y1.floor() as i32).min(self.h - 1) { for x in (x0 as i32).max(0)..=(x1.floor() as i32).min(self.w - 1) { self.put(x, y, c, cover(x as f32 + 0.5, y as f32 + 0.5)); } }
    }
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Color) {
        self.each(cx - rx - 2.0, cy - ry - 2.0, cx + rx + 2.0, cy + ry + 2.0, c, |x, y| 0.5 - (((x - cx) / rx).hypot((y - cy) / ry) - 1.0) * rx.min(ry));
    }
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: Color) { self.ellipse(cx, cy, r, r, c) }
    pub fn ring(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, w: f32, c: Color) {
        self.each(cx - rx - w - 2.0, cy - ry - w - 2.0, cx + rx + w + 2.0, cy + ry + w + 2.0, c, |x, y| w * 0.5 + 0.5 - (((x - cx) / rx).hypot((y - cy) / ry) - 1.0).abs() * rx.min(ry));
    }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: Color) {
        let (a, ab) = (v2(x0, y0), v2(x1 - x0, y1 - y0));
        let len = (ab.x * ab.x + ab.y * ab.y).max(0.0001);
        self.each(x0.min(x1) - w - 2.0, y0.min(y1) - w - 2.0, x0.max(x1) + w + 2.0, y0.max(y1) + w + 2.0, c, |x, y| {
            let t = (((x - a.x) * ab.x + (y - a.y) * ab.y) / len).clamp(0.0, 1.0);
            w * 0.5 + 0.5 - (x - a.x - ab.x * t).hypot(y - a.y - ab.y * t)
        });
    }
    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Color) {
        self.each(x0 - 1.0, y0 - 1.0, x1 + 1.0, y1 + 1.0, c, |x, y| ((x + 0.5).min(x1) - (x - 0.5).max(x0)).clamp(0.0, 1.0) * ((y + 0.5).min(y1) - (y - 0.5).max(y0)).clamp(0.0, 1.0));
    }
    #[allow(clippy::too_many_arguments)]
    pub fn tri(&mut self, ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32, c: Color) {
        let side = |px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32| (px - bx) * (ay - by) - (ax - bx) * (py - by);
        self.each(ax.min(bx).min(cx) - 1.0, ay.min(by).min(cy) - 1.0, ax.max(bx).max(cx) + 1.0, ay.max(by).max(cy) + 1.0, c, |x, y| {
            (0..4).filter(|s| {
                let (px, py) = (x - 0.25 + 0.5 * (s & 1) as f32, y - 0.25 + 0.5 * (s >> 1) as f32);
                let d = [side(px, py, ax, ay, bx, by), side(px, py, bx, by, cx, cy), side(px, py, cx, cy, ax, ay)];
                !(d.iter().any(|v| *v < 0.0) && d.iter().any(|v| *v > 0.0))
            }).count() as f32 / 4.0
        });
    }
    pub fn erase(&mut self, cx: f32, cy: f32, r: f32) {
        for y in ((cy - r - 2.0) as i32).max(0)..=((cy + r + 2.0) as i32).min(self.h - 1) { for x in ((cx - r - 2.0) as i32).max(0)..=((cx + r + 2.0) as i32).min(self.w - 1) {
            let keep = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) - r + 0.5).clamp(0.0, 1.0);
            self.px[(y * self.w + x) as usize].a *= keep;
        } }
    }
    /// A line of this colour around everything drawn so far.
    pub fn outline(&mut self, c: Color, w: i32) {
        let was = self.clone();
        for y in 0..self.h { for x in 0..self.w {
            let mut best = 0.0f32;
            for oy in -w..=w { for ox in -w..=w { if ox * ox + oy * oy <= w * w + 1 { best = best.max(was.at(x + ox, y + oy).a); } } }
            let d = was.at(x, y);
            if best <= d.a { continue; }
            let all = d.a + (best - d.a) * c.a;
            let k = d.a / all.max(0.001);
            let mix = |a: f32, b: f32| a + (b - a) * k.clamp(0.0, 1.0);
            self.px[(y * self.w + x) as usize] = Color::new(mix(c.r, d.r), mix(c.g, d.g), mix(c.b, d.b), all);
        } }
    }
    /// The caller owns it.
    pub fn texture(&self) -> Texture2D { common::ui::paint_colors(self.w, self.h, |x, y| self.at(x as i32, self.h - 1 - y as i32)) }
    /// `width` units wide, held in the middle.
    pub fn sprite(&self, width: f32) -> Sprite { let t = self.texture(); crate::art::cut(t, crate::art::whole(t), v2(0.5, 0.5), self.w as f32 / width.max(0.01)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn y_goes_up_and_edges_are_soft() {
        let mut c = Canvas::new(10, 10);
        c.rect(2.0, 6.0, 5.0, 9.5, Color::rgb(1.0, 0.0, 0.0));
        assert_eq!((c.at(3, 7).a, c.at(3, 2).a, c.at(5, 7).a), (1.0, 0.0, 0.0));
        assert!((c.at(3, 9).a - 0.5).abs() < 0.01);
        c.disc(5.0, 5.0, 2.0, Color::WHITE);
        assert!(c.at(5, 5).a == 1.0 && c.at(0, 0).a == 0.0 && c.at(9, 5).a == 0.0);
        c.erase(5.0, 5.0, 4.0);
        assert_eq!(c.at(5, 5).a, 0.0);
    }
    #[test]
    fn an_outline_lies_around_it() {
        let mut c = Canvas::new(9, 9);
        c.rect(3.0, 3.0, 6.0, 6.0, Color::WHITE);
        c.outline(Color::BLACK, 1);
        assert_eq!((c.at(4, 4).r, c.at(2, 4).r, c.at(2, 4).a, c.at(0, 4).a), (1.0, 0.0, 1.0, 0.0));
    }
}
