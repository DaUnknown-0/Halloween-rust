//! What many things of the world need: chance that falls the same way on every computer, soft noise, is it on the screen, can I see it, small drawings.
use atlas_base::prelude::*;
use common::ui::{paint_colors, Kept};

/// `System.Random` with a seed: things stand where they stand for players with the C# version.
pub struct Dice { seeds: [i32; 56], a: usize, b: usize }
impl Dice {
    pub fn new(seed: i32) -> Self {
        let mut s = [0i32; 56];
        let (mut j, mut k, mut at) = (161803398 - seed.checked_abs().unwrap_or(i32::MAX), 1, 0);
        s[55] = j;
        for _ in 1..55 { at = (at + 21) % 55; s[at] = k; k = j - k; if k < 0 { k += i32::MAX; } j = s[at]; }
        for _ in 0..4 { for i in 1..56 { s[i] = s[i].wrapping_sub(s[1 + (i + 30) % 55]); if s[i] < 0 { s[i] += i32::MAX; } } }
        Dice { seeds: s, a: 0, b: 21 }
    }
    pub fn unit(&mut self) -> f64 { self.next() as f64 * (1.0 / i32::MAX as f64) }
    pub fn below(&mut self, n: i32) -> i32 { (self.unit() * n as f64) as i32 }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.unit() as f32 }
    fn next(&mut self) -> i32 {
        for i in [&mut self.a, &mut self.b] { *i += 1; if *i >= 56 { *i = 1; } }
        let mut r = self.seeds[self.a].wrapping_sub(self.seeds[self.b]);
        if r == i32::MAX { r -= 1; }
        if r < 0 { r += i32::MAX; }
        self.seeds[self.a] = r;
        r
    }
}

static PERM: [u8; 256] = [
    151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225, 140, 36, 103, 30, 69, 142, 8, 99, 37, 240, 21, 10, 23, 190, 6, 148, 247, 120, 234, 75, 0, 26, 197, 62, 94, 252, 219, 203, 117, 35, 11, 32, 57, 177, 33, 88, 237, 149, 56, 87, 174, 20, 125, 136, 171, 168, 68, 175,
    74, 165, 71, 134, 139, 48, 27, 166, 77, 146, 158, 231, 83, 111, 229, 122, 60, 211, 133, 230, 220, 105, 92, 41, 55, 46, 245, 40, 244, 102, 143, 54, 65, 25, 63, 161, 1, 216, 80, 73, 209, 76, 132, 187, 208, 89, 18, 169, 200, 196, 135, 130, 116, 188, 159, 86, 164, 100, 109, 198, 173, 186, 3, 64,
    52, 217, 226, 250, 124, 123, 5, 202, 38, 147, 118, 126, 255, 82, 85, 212, 207, 206, 59, 227, 47, 16, 58, 17, 182, 189, 28, 42, 223, 183, 170, 213, 119, 248, 152, 2, 44, 154, 163, 70, 221, 153, 101, 155, 167, 43, 172, 9, 129, 22, 39, 253, 19, 98, 108, 110, 79, 113, 224, 232, 178, 185, 112, 104,
    218, 246, 97, 228, 251, 34, 242, 193, 238, 210, 144, 12, 191, 179, 162, 241, 81, 51, 145, 235, 249, 14, 239, 107, 49, 192, 214, 31, 181, 199, 106, 157, 184, 84, 204, 176, 115, 121, 50, 45, 127, 4, 150, 254, 138, 236, 205, 93, 222, 114, 67, 29, 24, 72, 243, 141, 128, 195, 78, 66, 215, 61, 156, 180,
];
/// `Mathf.PerlinNoise`: about 0 to 1, soft.
pub fn noise(x: f32, y: f32) -> f32 {
    let p = |i: usize| PERM[i & 255] as usize;
    let grad = |hash: usize, x: f32, y: f32| { let h = hash & 15; let u = if h < 8 { x } else { y }; let v = if h < 4 { y } else if h == 12 || h == 14 { x } else { 0.0 }; (if h & 1 == 0 { u } else { -u }) + if h & 2 == 0 { v } else { -v } };
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (x, y) = (x.abs(), y.abs());
    let (xi, yi, x, y) = (x as usize, y as usize, x.fract(), y.fract());
    let (a, b, u, v) = (p(xi) + (yi & 255), p(xi + 1) + (yi & 255), ease(x), ease(y));
    let low = lerp(grad(p(p(a)), x, y), grad(p(p(b)), x - 1.0, y), u);
    let high = lerp(grad(p(p(a + 1)), x, y - 1.0), grad(p(p(b + 1)), x - 1.0, y - 1.0), u);
    (lerp(low, high, v) + 0.69) / 1.483
}
/// Chance of this computer: the host rolls, the others are told.
pub fn chance(p: f32) -> bool { Random::value() < p }
pub fn any(a: f32, b: f32) -> f32 { Random::Range(a, b) }
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// Is this place on the screen of the player, or not further away from it than `margin`? Nothing else needs to move.
/// While he looks at the cameras, every place is.
pub fn on_screen(p: Vector2, margin: f32) -> bool {
    static VIEW: MainCell<Cell<(i32, Vector2, Vector2)>> = MainCell::new(Cell::new((-1, Vector2::ZERO, Vector2::ZERO)));
    let n = engine::frame_count();
    let (mut at, mut mid, mut half) = VIEW.get();
    if at != n {
        let cameras = Minigame::Instance().live().is_some_and(|m| m.is::<SurveillanceMinigame>());
        let (h, w) = if cameras { (f32::INFINITY, f32::INFINITY) } else { engine::camera_half() };
        let c = Camera(engine::main_camera().0);
        (at, mid, half) = (n, if c.alive() { c.transform().position().xy() } else { Vector2::ZERO }, v2(w, h));
        VIEW.set((at, mid, half));
    }
    (p.x - mid.x).abs() < half.x + margin && (p.y - mid.y).abs() < half.y + margin
}
/// Could the player see something that reaches from `a` to `b`? The dead see everything.
pub fn seen(a: Vector2, b: Vector2) -> bool {
    let Some(me) = frame::me() else { return false };
    if me.dead { return true; }
    let r = ShipStatus::Instance().live().map_or(3.0, |s| s.CalculateLightRadius(me.who.Data()));
    [a, (a + b) * 0.5, b].into_iter().any(|p| (me.at - p).sqr_magnitude() <= r * r && place::in_view(me.at, p))
}
/// Do the two ways cross? `a` to `b` stands still.
pub fn cross(p: Vector2, q: Vector2, a: Vector2, b: Vector2) -> bool {
    let side = |u: Vector2, v: Vector2, w: Vector2| (v.x - u.x) * (w.y - u.y) - (v.y - u.y) * (w.x - u.x);
    side(a, b, p) * side(a, b, q) < 0.0 && side(p, q, a) * side(p, q, b) < 0.0
}
/// Louder when near: `to` at `far` and beyond.
pub fn volume(at: Vector2, from: f32, to: f32, far: f32) -> f32 { frame::me().map_or(to, |m| lerp(from, to, ((m.at - at).magnitude() / far).min(1.0))) }

/// An empty object in the scale of the map: children take `localPosition` as places on it.
pub fn group(name: &str, layer: i32) -> GameObject {
    let o = place::child(place::world(), name, layer);
    place::unscale(o.transform(), place::world().transform());
    o.transform().set_position(Vector3::ZERO);
    o
}

/// A picture in such a group, this wide and high. `ZERO`: as big as it is.
pub fn part(holder: GameObject, name: &str, s: Sprite, at: Vector3, size: Vector2) -> SpriteRenderer {
    let r = place::sprite(holder, name, place::SHORT, s, at);
    if size != Vector2::ZERO && s.alive() { let e = s.bounds().extents; r.transform().set_localScale(v3(size.x / (e.x * 2.0), size.y / (e.y * 2.0), 1.0)); }
    place::mask(r);
    r
}

/// Where everybody was in the frame before, for things one walks through.
pub struct Steps(Vec<(u8, Vector2)>);
impl Steps {
    pub const fn new() -> Self { Steps(Vec::new()) }
    pub fn clear(&mut self) { self.0.clear() }
    /// Whoever has walked: he, from where. Not the dead, nobody in a vent, nobody who was put somewhere else.
    pub fn walked(&mut self, mut f: impl FnMut(&frame::Someone, Vector2)) {
        for p in frame::all().iter() {
            let i = self.0.iter().position(|l| l.0 == p.id);
            if p.dead || p.in_vent { if let Some(i) = i { self.0.swap_remove(i); } continue; }
            let Some(i) = i else { self.0.push((p.id, p.at)); continue };
            let before = std::mem::replace(&mut self.0[i].1, p.at);
            if before != p.at && (before - p.at).sqr_magnitude() < 9.0 { f(p, before); }
        }
    }
}

/// When the host starts the next show. It waits while something critical runs, and for 8 s after a meeting.
pub struct Clock(Cell<f32>);
impl Clock {
    pub const fn new() -> Self { Clock(Cell::new(-1.0)) }
    pub fn stop(&self) { self.0.set(-1.0) }
    pub fn again(&self, from: f32, to: f32) { self.0.set(engine::time() + any(from, to)) }
    /// In every frame. The first one comes after `first` seconds.
    pub fn due(&self, first: (f32, f32), busy: impl Fn() -> bool) -> bool {
        let now = engine::time();
        if frame::meeting() { if self.0.get() >= 0.0 { self.0.set(self.0.get().max(now + 8.0)); } return false; }
        if !now::am_host() { return false; }
        if self.0.get() < 0.0 { self.again(first.0, first.1); }
        if now < self.0.get() { return false; }
        if busy() { self.0.set(now + 5.0); return false; }
        true
    }
}

/// Drawings of this package, each made once. `color` counts pixels from the lower left corner.
pub fn drawn(key: i32, w: i32, h: i32, pivot: Vector2, ppu: f32, color: impl Fn(f32, f32) -> Color) -> Sprite {
    static ALL: Kept = Kept::new();
    ALL.or(key, || { let t = paint_colors(w, h, |x, y| color(x, h as f32 - y)); art::cut(t, art::whole(t), pivot, ppu) })
}
/// White, one unit wide.
pub fn white() -> Sprite { drawn(0, 4, 4, v2(0.5, 0.5), 4.0, |_, _| Color::WHITE) }
/// A small light: a bright middle and a soft edge.
pub fn glow() -> Sprite {
    drawn(1, 32, 32, v2(0.5, 0.5), 32.0, |x, y| { let r = (x - 16.0).hypot(y - 16.0) / 16.0; Color::WHITE.alpha(((1.0 - r).max(0.0).powi(3) * 0.9).max(((0.16 - r) * 14.0).clamp(0.0, 1.0))) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_same_numbers_as_dotnet() {
        assert_eq!((Dice::new(0).next(), Dice::new(42).next()), (1559595546, 1434747710));
        assert!((Dice::new(42).unit() - 0.6681064659115423).abs() < 1e-15);
        let mut d = Dice::new(7);
        assert!((0..1000).all(|_| (0..5).contains(&d.below(5))));
    }
    #[test]
    fn soft_noise() {
        for i in 0..2000 { let (x, y) = (i as f32 * 0.137, i as f32 * 0.071); let n = noise(x, y); assert!((-0.05..=1.05).contains(&n), "{n}"); assert!((n - noise(x + 0.001, y)).abs() < 0.01); }
        assert!((noise(3.0, 8.0) - 0.69 / 1.483).abs() < 1e-6);
    }
    #[test]
    fn ways() {
        let (a, b) = (v2(0.0, -1.0), v2(0.0, 1.0));
        assert!(cross(v2(-1.0, 0.0), v2(1.0, 0.2), a, b));
        assert!(!cross(v2(-1.0, 2.0), v2(1.0, 2.2), a, b));
        assert!(!cross(v2(-1.0, 0.0), v2(-0.5, 0.2), a, b));
    }
}
