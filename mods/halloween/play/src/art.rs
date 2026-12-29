//! Pictures of the two game modes (C# `HalloweenModeArt`): the file of the packages, else one painted here.
use crate::shared::*;
use common::ui::paint_colors;
use season::art::{cut, whole};

fn delivered(file: &str, ppu: f32, tiled: bool) -> Option<Sprite> {
    let t = SEASON.texture(&format!("hw2026.zombie.{file}")).live()?;
    if tiled { t.set_wrapMode(TextureWrapMode::Repeat); }
    Some(cut(t, whole(t), v2(0.5, 0.5), ppu))
}
/// `color` of the pixel as C# counts it: column and row from the bottom.
fn painted(w: i32, h: i32, ppu: f32, tiled: bool, color: impl Fn(f32, f32) -> Color) -> Sprite {
    let t = paint_colors(w, h, |x, y| color(x - 0.5, h as f32 - y - 0.5));
    if tiled { t.set_wrapMode(TextureWrapMode::Repeat); }
    cut(t, whole(t), v2(0.5, 0.5), ppu)
}
fn got(key: &str, make: impl FnOnce() -> Sprite) -> Sprite { SEASON.made(key, || Some(make())) }
fn saturate(v: f32) -> f32 { v.clamp(0.0, 1.0) }

pub(crate) fn infect_button() -> Sprite {
    got("mode:infect", || delivered("zombie_infect_button.png", 230.0, false).unwrap_or_else(|| painted(256, 256, 230.0, false, |x, y| {
        let (dx, dy) = (x - 127.5, y - 127.5);
        let r = dx.hypot(dy) / 120.0;
        if r > 1.0 { return Color::CLEAR; }
        let mut c = Color::rgb(0.10, 0.28, 0.08).lerp(Color::rgb(0.30, 0.62, 0.18), 1.0 - r);
        if r > 0.88 { c = Color::rgb(0.62, 0.95, 0.35); }
        // three scratches
        for k in [-1.0f32, 0.0, 1.0] {
            let (u, v) = (dx * 0.80 + dy * 0.60 - k * 34.0, -dx * 0.60 + dy * 0.80);
            let len = 70.0 - k.abs() * 12.0;
            let wide = 9.0 * saturate(1.0 - v.abs() / len);
            if v.abs() < len && u.abs() < wide { c = Color::rgb(0.55, 0.02, 0.02).lerp(Color::rgb(0.95, 0.15, 0.1), saturate(u.abs() / wide.max(1.0))); }
        }
        c.alpha(saturate((1.0 - r) * 30.0))
    })))
}
pub(crate) fn tint_overlay() -> Sprite {
    got("mode:tint", || delivered("zombie_tint_overlay.png", 64.0, true).unwrap_or_else(|| painted(256, 256, 64.0, true, |x, y| {
        let (tx, ty) = (x / 256.0 * std::f32::consts::TAU, y / 256.0 * std::f32::consts::TAU);
        let n = (tx * 3.0 + 1.3).sin() * (ty * 2.0 + 0.4).cos() * 0.5 + (tx * 5.0 + ty * 4.0 + 2.1).sin() * 0.3 + (tx * 9.0 - ty * 7.0 + 0.7).cos() * 0.2;
        let v = 0.5 + 0.5 * n;
        Color::new(0.25 + 0.15 * v, 0.75 + 0.2 * v, 0.15, 0.35 + 0.65 * v)
    })))
}
/// One of the eight pictures of the way out.
pub(crate) fn portal(i: usize) -> Sprite {
    got(&format!("mode:portal{i}"), || delivered(&format!("exit_portal_{}.png", i + 1), 100.0, false).unwrap_or_else(|| painted(200, 200, 100.0, false, |x, y| {
        let (dx, dy) = (x - 99.5, y - 99.5);
        let r = dx.hypot(dy) / 96.0;
        if r > 1.0 { return Color::CLEAR; }
        let angle = dy.atan2(dx) + i as f32 * (std::f32::consts::TAU / 8.0 / 3.0);
        let spiral = 0.5 + 0.5 * (angle * 3.0 + r * 9.0).sin();
        let ring = saturate(1.0 - (r - 0.82).abs() / 0.12);
        let core = saturate(1.0 - r / 0.45);
        let a = ring.max((core * 0.9).max(spiral * 0.55 * (1.0 - r)));
        Color::rgb(1.0, 0.55, 0.75).lerp(Color::rgb(1.0, 0.97, 0.85), core.max(ring * 0.6)).alpha(saturate(a) * saturate((1.0 - r) * 12.0))
    })))
}
pub(crate) fn arrow() -> Sprite {
    got("mode:arrow", || delivered("solesurvivor_arrow.png", 85.0, false).unwrap_or_else(|| painted(64, 64, 85.0, false, |x, y| {
        let (px, py) = (x + 0.5, y + 0.5 - 32.0);
        let t = (px - 8.0) / 50.0;
        if !(0.0..=1.0).contains(&t) { return Color::CLEAR; }
        let half = 26.0 * (1.0 - t);
        let notch = if px < 22.0 { (22.0 - px) * 1.2 } else { 0.0 };
        if py.abs() > half || py.abs() < notch { return Color::CLEAR; }
        if py.abs() > half - 3.5 || px > 55.0 { return Color::rgb(0.25, 0.05, 0.12); }
        Color::rgb(1.0, 0.45, 0.7).lerp(Color::rgb(1.0, 0.85, 0.92), saturate(0.5 + py / 52.0))
    })))
}
/// How wide the dark around the light of a survivor is, in the world.
pub(crate) const CONE_WORLD: f32 = 30.0;
/// Black with a hole: a circle around him and a beam to the right.
pub(crate) fn flashlight() -> Sprite {
    got("mode:cone", || {
        const N: i32 = 512;
        let ppu = N as f32 / CONE_WORLD;
        painted(N, N, ppu, false, |x, y| {
            let (wx, wy) = ((x + 0.5 - N as f32 / 2.0) / ppu, (y + 0.5 - N as f32 / 2.0) / ppu);
            let r = wx.hypot(wy);
            let angle = wy.atan2(wx).abs().to_degrees();
            let circle = saturate((1.0 - r) / 0.3);
            let beam = if wx > 0.0 { saturate((28.0 - angle) / 7.0) * saturate((4.6 - r) / 1.4) } else { 0.0 };
            Color::new(0.0, 0.0, 0.0, 252.0 / 255.0 * (1.0 - circle.max(beam)))
        })
    })
}
