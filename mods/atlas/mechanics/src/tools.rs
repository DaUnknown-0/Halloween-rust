//! Small things that most games here need.
use atlas_base::prelude::*;

/// Below n.
pub fn pick(n: usize) -> usize { Random::Range_Int32_Int32(0, n as i32) as usize }
pub fn roll(a: f32, b: f32) -> f32 { Random::Range(a, b) }
pub fn sign() -> f32 { if Random::value() < 0.5 { -1.0 } else { 1.0 } }
pub fn shuffle<T>(l: &mut [T], pick: &mut dyn FnMut(usize) -> usize) { for i in (1..l.len()).rev() { l.swap(i, pick(i + 1)); } }
pub fn towards(from: f32, to: f32, by: f32) -> f32 { from + (to - from).clamp(-by, by) }
/// The short way round.
pub fn turn_to(from: f32, to: f32, by: f32) -> f32 { let d = kit::turn(from, to); if d.abs() <= by { to } else { from + d.signum() * by } }
/// Where `v` lies between two values.
pub fn part(v: f32, from: f32, to: f32) -> f32 { ((v - from) / (to - from)).clamp(0.0, 1.0) }
pub fn angle(d: Vector2) -> f32 { d.y.atan2(d.x).to_degrees() }
/// One step in this direction, 0 is right, 90 is up.
pub fn to(degrees: f32) -> Vector2 { let a = degrees.to_radians(); v2(a.cos(), a.sin()) }
/// Moves it and leaves its depth alone.
pub fn put(t: Transform, p: Vector2) { t.set_localPosition(p.xy0().with_z(t.localPosition().z)) }
/// The same with the depth of an order (see `Kit::sprite`), without asking the game for it.
pub fn put_at(t: Transform, p: Vector2, order: i32) { t.set_localPosition(p.xy0().with_z(order as f32 * -0.01)) }
pub fn aim(t: Transform, degrees: f32) { t.set_localRotation(Quaternion::euler_z(degrees)) }
pub fn grow(t: Transform, by: f32) { t.set_localScale(Vector3::ONE * by) }
pub fn at(t: Transform) -> Vector2 { t.localPosition().xy() }
/// A picture whose place in the depth and among the sprites is the same.
pub fn layer(r: SpriteRenderer, order: i32) { kit::set_order(r.transform(), order); r.set_sortingOrder(order); }

/// The dots of an RGBA32 texture of our own, in the memory of the game. `Apply` sends them to the graphics card.
pub fn dots(t: Texture2D) -> Option<&'static mut [[u8; 4]]> {
    let n = (t.width() * t.height()) as usize;
    let p = if t.isReadable() && t.format() == TextureFormat::RGBA32 && t.GetRawImageDataSize() == n as u64 * 4 { t.GetWritableImageData(0) as *mut [u8; 4] } else { core::ptr::null_mut() };
    if p.is_null() { None } else { Some(unsafe { core::slice::from_raw_parts_mut(p, n) }) }
}

/// A colour that is given to the game only when it changes.
#[derive(Default)]
pub struct Paint { of: Gc<SpriteRenderer>, now: Option<Color> }
impl Paint {
    pub fn new(r: SpriteRenderer) -> Self { Paint { of: Gc::new(r), now: None } }
    pub fn set(&mut self, c: Color) { if self.now.replace(c) != Some(c) { self.of.set_color(c); } }
}

/// Turns red when something is wrong and slowly white again.
#[derive(Default)]
pub struct Red { of: Gc<SpriteRenderer>, color: Color, left: f32 }
impl Red {
    pub fn new(r: SpriteRenderer, color: Color) -> Self { Red { of: Gc::new(r), color, left: 0.0 } }
    pub fn hit(&mut self) { self.left = 1.0; }
    pub fn paint(&self, c: Color) { self.of.set_color(c) }
    pub fn tick(&mut self, dt: f32) { if self.left > 0.0 { self.left = (self.left - dt * 2.0).max(0.0); self.of.set_color(Color::lerp(Color::WHITE, self.color, self.left)); } }
}

/// Words that change while one plays: written only when they do.
#[derive(Default)]
pub struct Say { of: Gc<TextMeshPro>, key: Option<i64>, color: Color }
impl Say {
    pub fn new(t: TextMeshPro) -> Self { Say { of: Gc::new(t), key: None, color: t.color() } }
    pub fn words(&mut self, s: &'static str) { let key = i64::MIN + s.as_ptr() as i64; if self.key.replace(key) != Some(key) { self.of.set_text(s); } }
    /// The same in the words of the map.
    pub fn told(&mut self, k: &Kit, s: &'static str) { let key = i64::MIN + s.as_ptr() as i64; if self.key.replace(key) != Some(key) { self.of.set_text(k.t(s)); } }
    /// `key` says when the text has to be made anew.
    pub fn number(&mut self, key: i64, text: impl FnOnce() -> String) { if self.key.replace(key) != Some(key) { self.of.set_text(text()); } }
    pub fn color(&mut self, c: Color) { if self.color != c { self.color = c; self.of.set_color(c); } }
}

/// Chance without the game: the same seed gives the same numbers.
pub fn dice(mut seed: u32) -> impl FnMut(usize) -> usize { move |n| { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as usize % n } }
/// Part of a circle, `from` and `by` in degrees.
pub fn arc(k: &Kit, middle: Vector2, r: f32, from: f32, by: f32, color: Color, width: f32, order: i32) -> LineRenderer {
    let n = (by.abs() / 7.5).ceil().max(8.0) as i32;
    let l = k.line(k.root.get(), color, width, order, n + 1);
    for i in 0..=n { kit::point(l, i, middle + to(from + by * i as f32 / n as f32) * r, order); }
    l
}
/// The bar at the bottom of the sabotages: how far it is, and words on it.
#[derive(Default)]
pub struct Bar { fill: Gc<Transform>, says: Say, shown: f32 }
impl Bar {
    pub fn new(k: &Kit, color: Color) -> Bar {
        let root = k.root.get();
        k.rect(root, v2(0.0, -2.05), v2(6.1, 0.34), Color::new(0.05, 0.06, 0.09, 0.95), 6);
        let fill = Gc::new(k.rect(root, v2(-3.0, -2.05), v2(0.01, 0.24), color, 7).transform());
        Bar { fill, says: Say::new(k.text(root, v2(0.0, -2.04), "", 1.35, Color::WHITE, 8)), shown: 0.0 }
    }
    /// `numbers`: what stands in the text.
    pub fn show(&mut self, part: f32, numbers: [i32; 2], text: impl FnOnce() -> String) {
        let w = (6.0 * part.clamp(0.0, 1.0)).max(0.01);
        if core::mem::replace(&mut self.shown, w) != w { self.fill.set_localScale(v3(w / 0.16, 0.24 / 0.16, 1.0)); put(self.fill.get(), v2(-3.0 + w / 2.0, -2.05)); }
        self.says.number((numbers[0] as i64) << 32 | numbers[1] as u32 as i64, text);
    }
}
/// What the reactor and the oxygen understand. Literals of the game: they have no memory there, so they cannot be read.
pub const ADD_USER: u8 = 64;
pub const REMOVE_USER: u8 = 32;
pub const CONSOLE_MASK: u8 = 3;
pub const RIGHT: Color = Color::rgb(0.5, 1.0, 0.6);
pub const NOT_YET: Color = Color::rgb(1.0, 0.75, 0.35);
