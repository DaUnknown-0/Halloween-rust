//! A picture of the packages ("hw2026.<folder>.<file>"), drawn here while it is not there. One unit wide.
use crate::shared::*;
use season::canvas::Canvas;

pub(crate) fn picture(folder: &str, file: &str, draw: impl FnOnce() -> Canvas) -> Sprite {
    let name = format!("hw2026.{folder}.{file}");
    if SEASON.has(&name) {
        let real = SEASON.sprite(&name, 1.0, v2(0.5, 0.5));
        if real.alive() { return real; }
    }
    SEASON.made(&format!("drawn:{name}"), || Some(draw().sprite(1.0)))
}
pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t.clamp(0.0, 1.0) }
/// Size of a sprite of ours in units.
pub(crate) fn width(s: Sprite) -> f32 { if s.alive() { s.bounds().extents.x * 2.0 } else { 1.0 } }

pub(crate) const fn rgb(r: f32, g: f32, b: f32) -> Color { Color::rgb(r, g, b) }
pub(crate) const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color { Color::new(r, g, b, a) }

pub(crate) fn bird(c: &mut Canvas, x: f32, y: f32, s: f32, wing: f32, col: Color) {
    c.ellipse(x, y, 13.0 * s, 5.5 * s, col);
    c.disc(x + 13.0 * s, y + 3.0 * s, 5.0 * s, col);
    c.tri(x + 17.0 * s, y + 4.0 * s, x + 25.0 * s, y + 2.0 * s, x + 17.0 * s, y + 0.5 * s, rgb(0.8, 0.62, 0.15));
    c.tri(x - 12.0 * s, y, x - 22.0 * s, y + 5.0 * s, x - 22.0 * s, y - 5.0 * s, col);
    let wy = lerp(18.0, -16.0, wing) * s;
    c.tri(x - 6.0 * s, y + 2.0 * s, x + 7.0 * s, y + 2.0 * s, x - 9.0 * s, y + wy, col);
    c.tri(x - 2.0 * s, y + 2.0 * s, x + 9.0 * s, y + 2.0 * s, x + 3.0 * s, y + wy * 0.85, col);
}
pub(crate) fn bat(c: &mut Canvas, x: f32, y: f32, s: f32, wing: f32, col: Color) {
    c.ellipse(x, y, 5.0 * s, 7.0 * s, col);
    c.disc(x, y + 8.0 * s, 4.0 * s, col);
    c.tri(x - 3.0 * s, y + 10.0 * s, x - 1.0 * s, y + 10.0 * s, x - 3.5 * s, y + 15.0 * s, col);
    c.tri(x + 3.0 * s, y + 10.0 * s, x + 1.0 * s, y + 10.0 * s, x + 3.5 * s, y + 15.0 * s, col);
    let tip = lerp(10.0, -8.0, wing) * s;
    for side in [-1.0f32, 1.0] {
        c.tri(x, y + 4.0 * s, x + side * 22.0 * s, y + tip + 4.0 * s, x + side * 4.0 * s, y - 4.0 * s, col);
        c.tri(x + side * 8.0 * s, y, x + side * 22.0 * s, y + tip + 4.0 * s, x + side * 16.0 * s, y + tip - 4.0 * s, col);
    }
}
/// A picture of the packages `width` units wide and held at `pivot` (`HwArt.Get`), drawn here while it is not there.
pub(crate) fn sized(folder: &str, file: &str, width: f32, pivot: Vector2, draw: impl FnOnce() -> Texture2D) -> Sprite {
    let name = format!("hw2026.{folder}.{file}");
    if SEASON.has(&name) {
        let real = SEASON.sprite(&name, width, pivot);
        if real.alive() { return real; }
    }
    SEASON.made(&format!("drawn:{name}@{width:.3}"), || { let t = draw(); Some(season::art::cut(t, season::art::whole(t), pivot, t.width() as f32 / width.max(0.01))) })
}
/// A drawn picture of our own with a size in units.
pub(crate) fn drawn(key: &str, width: f32, pivot: Vector2, c: impl FnOnce() -> Canvas) -> Sprite {
    SEASON.made(key, || { let c = c(); let t = c.texture(); Some(season::art::cut(t, season::art::whole(t), pivot, c.w as f32 / width.max(0.01))) })
}
