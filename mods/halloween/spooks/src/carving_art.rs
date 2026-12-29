//! Pictures of the pumpkins (C# `LobbyArt`): from the packages, else drawn here.
use crate::carving::{bit, set_bit, Face, BYTES, GRID};
use crate::shared::*;
use season::art::{cut, whole};
use std::collections::HashMap;

pub(crate) const PUMPKIN_SIZE: i32 = 512;
pub(crate) const AREA_X: f32 = 136.0;
pub(crate) const AREA_Y: f32 = 156.0;
pub(crate) const AREA_W: f32 = 240.0;
pub(crate) const LANTERN_SIZE: i32 = 160;
pub(crate) const FACE_X: i32 = 40;
pub(crate) const FACE_Y: i32 = 50;
pub(crate) const FACE_W: i32 = 80;
const LIT: Color = Color::rgb(1.0, 0.86, 0.40);
const OUTLINE: Color = Color::rgb(0.10, 0.05, 0.03);

struct State { drawn: RefCell<HashMap<&'static str, Gc<Texture2D>>>, faces: RefCell<HashMap<Face, Gc<Texture2D>>> }
static S: MainCell<std::cell::OnceCell<State>> = MainCell::new(std::cell::OnceCell::new());
fn st() -> &'static State { S.get_or_init(|| State { drawn: Default::default(), faces: Default::default() }) }

fn get(file: &'static str, size: i32, draw: fn(f32, f32) -> Color) -> Texture2D {
    let name = format!("hw2026.lobby.{file}");
    if SEASON.has(&name) {
        if let Some(t) = SEASON.texture(&name).live() { return t; }
    }
    if let Some(t) = st().drawn.borrow().get(file).and_then(|t| t.get().live()) { return t; }
    let s = size as f32;
    let t = common::ui::paint_colors(size, size, |x, y| draw(x / s, y / s));
    game::keep(t);
    st().drawn.borrow_mut().insert(file, t.into());
    t
}
pub(crate) fn pumpkin() -> Texture2D { get("carve_pumpkin.png", PUMPKIN_SIZE, draw_pumpkin) }
pub(crate) fn lantern() -> Texture2D { get("carve_lantern.png", LANTERN_SIZE, draw_lantern) }
pub(crate) fn glow() -> Texture2D { get("carve_lantern_glow.png", LANTERN_SIZE, draw_glow) }
pub(crate) fn crown() -> Texture2D { get("boo_crown.png", 64, draw_crown) }
/// The carved cells glow, the rest is clear. One texture per face.
pub(crate) fn face(f: &Face) -> Texture2D {
    let s = st();
    if let Some(t) = s.faces.borrow().get(f).and_then(|t| t.get().live()) { return t; }
    if s.faces.borrow().len() > 64 { trim(); }
    let t = common::ui::paint_colors(GRID as i32, GRID as i32, |x, y| if bit(f, x as i32, y as i32) { LIT } else { LIT.alpha(0.0) });
    t.set_filterMode(FilterMode::Point);
    game::keep(t);
    s.faces.borrow_mut().insert(*f, t.into());
    t
}
/// Faces no window and no lantern shows any more.
fn trim() {
    let mut used: Vec<i32> = UObject::find_all::<RawImage>(false).iter().filter(|r| r.alive()).filter_map(|r| r.texture().live()).map(|t| t.GetInstanceID()).collect();
    used.extend(UObject::find_all::<SpriteRenderer>(false).iter().filter(|r| r.alive()).filter_map(|r| r.sprite().live()).filter_map(|s| s.texture().live()).map(|t| t.GetInstanceID()));
    st().faces.borrow_mut().retain(|_, t| {
        let Some(t) = t.get().live() else { return false };
        if used.contains(&t.GetInstanceID()) { return true; }
        UObject::Destroy(t);
        false
    });
}
/// `width` units wide, held in the middle.
pub(crate) fn world(key: &str, t: Texture2D, width: f32) -> Sprite {
    if !t.alive() { return Sprite::NULL; }
    SEASON.made(&format!("lobby:{key} {} {width:.3}", t.GetInstanceID()), || Some(cut(t, whole(t), v2(0.5, 0.5), t.width() as f32 / width.max(0.01))))
}
pub(crate) fn ui_sprite(key: &str, t: Texture2D) -> Sprite { world(&format!("ui_{key}"), t, t.width() as f32 / 100.0) }
/// Faint lines between the cells of the carving window.
pub(crate) fn grid_lines() -> Texture2D {
    if let Some(t) = st().drawn.borrow().get("grid").and_then(|t| t.get().live()) { return t; }
    let n = GRID as i32 * 10 + 1;
    let t = common::ui::paint_colors(n, n, |x, y| {
        let (x, y) = (x as i32, n - 1 - y as i32);
        if x % 10 != 0 && y % 10 != 0 { return Color::new(0.0, 0.0, 0.0, 0.0); }
        let a = if x % 60 == 0 || y % 60 == 0 { 110.0 } else { 55.0 };
        Color::new(40.0 / 255.0, 16.0 / 255.0, 4.0 / 255.0, a / 255.0)
    });
    t.set_filterMode(FilterMode::Point);
    game::keep(t);
    st().drawn.borrow_mut().insert("grid", t.into());
    t
}
/// A face for tests: eyes, nose and a grin, a little different for every number.
pub(crate) fn sample(n: u8) -> Face {
    let mut f = [0u8; BYTES];
    let shift = (n % 3) as i32;
    for (x, y) in [(6, 6), (7, 6), (7, 7), (6, 7), (16, 6), (17, 6), (16, 7), (17, 7), (11, 11), (12, 11), (11, 12), (12, 12)] { set_bit(&mut f, x, y + shift, true); }
    for x in 5..19 { set_bit(&mut f, x, 17 + shift - (x - 12) * (x - 12) / 24, true); set_bit(&mut f, x, 18 + shift - (x - 12) * (x - 12) / 24, true); }
    f
}

fn edge(d: f32, soft: f32) -> f32 { (0.5 - d / soft).clamp(0.0, 1.0) }
fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}
const CLEAR: Color = Color::new(0.0, 0.0, 0.0, 0.0);
fn body(x: f32, y: f32, at: Vector2, r: Vector2, base: Color, px: f32) -> Color {
    let (nx, ny) = ((x - at.x) / r.x, (y - at.y) / r.y);
    let angle = ny.atan2(nx);
    let lobe = 1.0 + 0.035 * (angle * 3.0).sin().abs();
    let d = ((nx * nx + ny * ny).sqrt() / lobe - 1.0) * r.x.min(r.y);
    let a = edge(d, px * 1.5);
    if a <= 0.0 { return CLEAR; }
    let rib = (nx * std::f32::consts::PI * 2.5 / (1.0 - ny * ny).max(0.05).sqrt().max(0.35)).sin().abs();
    let mut shade = 0.72 + 0.28 * rib;
    shade *= 1.0 - 0.35 * (ny * 0.8 + 0.25).clamp(0.0, 1.0) * 0.6;
    shade += 0.18 * (1.0 - ((nx + 0.35) * (nx + 0.35) + (ny + 0.4) * (ny + 0.4)) * 3.0).clamp(0.0, 1.0);
    let c = Color::rgb(base.r * shade, base.g * shade, base.b * shade);
    let line = edge(-(d + px * 3.2), px * 1.5);
    mix(c, OUTLINE, 1.0 - line).alpha(a)
}
fn stem(x: f32, y: f32, cx: f32, top: f32, bottom: f32, w: f32, px: f32) -> Color {
    if y < top || y > bottom { return CLEAR; }
    let t = (y - top) / (bottom - top);
    let d = (x - (cx + (1.0 - t) * w * 0.6)).abs() - w * (0.55 + 0.45 * t);
    let a = edge(d, px * 1.5);
    if a <= 0.0 { return CLEAR; }
    let c = if d > -px * 3.0 { OUTLINE } else { mix(Color::rgb(0.36, 0.42, 0.16), Color::rgb(0.28, 0.20, 0.08), t) };
    c.alpha(a)
}
fn over(under: Color, top: Color) -> Color {
    let a = top.a + under.a * (1.0 - top.a);
    if a <= 0.0 { return CLEAR; }
    let part = |u: f32, t: f32| (t * top.a + u * under.a * (1.0 - top.a)) / a;
    Color::new(part(under.r, top.r), part(under.g, top.g), part(under.b, top.b), a)
}
fn draw_pumpkin(x: f32, y: f32) -> Color {
    let px = 1.0 / 512.0;
    let c = over(stem(x, y, 0.5, 0.06, 0.20, 0.045, px), body(x, y, v2(0.5, 0.54), v2(0.45, 0.40), Color::rgb(1.0, 0.52, 0.10), px));
    if c.a > 0.9 && x > 0.265 && x < 0.735 && y > 0.305 && y < 0.775 { mix(c, Color::rgb(1.0, 0.66, 0.28), 0.12) } else { c }
}
fn draw_lantern(x: f32, y: f32) -> Color {
    let px = 1.0 / 160.0;
    over(stem(x, y, 0.5, 0.10, 0.27, 0.06, px), body(x, y, v2(0.5, 0.58), v2(0.46, 0.38), Color::rgb(0.90, 0.40, 0.06), px))
}
fn draw_glow(x: f32, y: f32) -> Color {
    let d = (v2(x, y) - v2(0.5, 0.56)).magnitude() / 0.5;
    let a = (1.0 - d).clamp(0.0, 1.0);
    Color::new(1.0, 0.72, 0.25, a * a * 0.55)
}
fn draw_crown(x: f32, y: f32) -> Color {
    let px = 1.0 / 64.0;
    let band = ((x - 0.5).abs() - 0.40).max((y - 0.74).abs() - 0.12);
    let mut peaks = 1.0f32;
    for i in 0..3 {
        let t = (y - 0.18) / (0.66 - 0.18);
        if !(0.0..=1.0).contains(&t) { continue; }
        peaks = peaks.min((x - (0.20 + i as f32 * 0.30)).abs() - 0.14 * t);
    }
    let d = band.min(peaks);
    let a = edge(d, px * 1.5);
    if a <= 0.0 { return CLEAR; }
    let mut c = Color::rgb(1.0, 0.82, 0.20);
    if y > 0.70 && y < 0.78 && (x - 0.5).abs() < 0.06 { c = Color::rgb(0.86, 0.18, 0.24); }
    if d > -px * 3.0 { c = Color::rgb(0.40, 0.24, 0.04); }
    c.alpha(a)
}
