//! What the winter games draw themselves: rounded plates, small signs, glows, the dark around a light, bits that fly and puffs that rise.
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use common::ui::{paint_colors, Kept};

pub const INK: Color = Color::rgb(0.13, 0.1, 0.09);
pub const METAL: Color = Color::rgb(0.55, 0.56, 0.6);
pub const SLOT: Color = Color::rgb(0.14, 0.13, 0.14);
pub const MIDDLE: Vector2 = v2(0.5, 0.5);
pub static CLICK: Cue = Cue::stored(&maps::STORE, "sfx_task_click");
pub static POP: Cue = Cue::stored(&maps::STORE, "sfx_task_pop");
pub static THUD: Cue = Cue::stored(&maps::STORE, "sfx_task_thud");
pub static SPARK: Cue = Cue::stored(&maps::STORE, "sfx_task_spark");

pub fn smooth(k: f32) -> f32 { let k = k.clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
/// Fast at first, then slower.
pub fn ease(k: f32) -> f32 { let k = 1.0 - k.clamp(0.0, 1.0); 1.0 - k * k }
pub fn lerp(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }
pub fn stretch(t: Transform, x: f32, y: f32) { t.set_localScale(v3(x, y, 1.0)) }
pub fn hide(r: SpriteRenderer) { r.gameObject().SetActive(false) }
pub fn show(r: SpriteRenderer) { r.gameObject().SetActive(true) }

/// The words above the game. Every game has some, so the sounds are unpacked here in the background: the first click would wait for its sound otherwise.
pub fn words(k: &Kit, y: f32, size: f32, text: &str) -> Say {
    for c in [&CLICK, &POP, &THUD, &SPARK] { c.warm(); }
    Say::new(k.text(k.root.get(), v2(0.0, y), text, size, Color::WHITE, 30))
}
pub fn head(k: &Kit, text: &str) -> Say { words(k, 2.05, 2.3, text) }
pub fn spark(k: &Kit, at: Vector2, size: f32, color: Color, order: i32) -> SpriteRenderer { k.rect(k.root.get(), at, v2(size, size), color, order) }
/// The background, if this map has one for the game.
pub fn scene(k: &Kit, file: &str) {
    let own = format!("task_{}_{}", k.map.prefix, file.trim_start_matches("task_"));
    let found = [file, &own].into_iter().find(|f| k.has(f));
    if let Some(f) = found { k.sprite(k.root.get(), f, v2(0.0, -0.03), 1); }
}

// ---------------------------------------------------------------------------------------------- plates and signs

/// How round the corners of a plate are, and the point it is held by.
#[derive(Clone, Copy)]
pub struct Form { pub radius: f32, pub pivot: Vector2, pub soft: bool }
impl Form {
    pub const fn round(radius: f32) -> Form { Form { radius, pivot: MIDDLE, soft: false } }
    /// Without ink and with a faint edge: shadows and coloured zones.
    pub const fn soft(radius: f32) -> Form { Form { radius, pivot: MIDDLE, soft: true } }
    /// Grows upwards.
    pub const fn standing(self) -> Form { Form { pivot: v2(0.5, 0.0), ..self } }
    /// Grows to the right.
    pub const fn lying(self) -> Form { Form { pivot: v2(0.0, 0.5), ..self } }
    fn sprite(self, size: Vector2) -> Sprite {
        static PLATES: Kept = Kept::new();
        let ppu = (24.0 / self.radius.min(size.x.min(size.y) * 0.5).max(0.01)).round().clamp(20.0, 2400.0);
        let key = ppu as i32 * 100 + (self.pivot.x * 10.0) as i32 * 10 + (self.pivot.y * 10.0) as i32;
        PLATES.or(if self.soft { -key } else { key }, || {
            let t = if self.soft { SOFT.or(plate_soft) } else { HARD.or(plate) };
            Sprite::Create_Texture2D_Rect_Vector2_Single_UInt32_SpriteMeshType_Vector4(t, art::whole(t), self.pivot, ppu, 0, SpriteMeshType::FullRect, Vector4::new(24.0, 24.0, 24.0, 24.0))
        })
    }
}
/// A texture made here that stays.
struct Drawn(MainCell<Held<Texture2D>>);
impl Drawn { fn or(&self, make: fn() -> Texture2D) -> Texture2D { if !self.0.get().alive() { let t = make(); keep(t); self.0.set(t); } self.0.get() } }
static HARD: Drawn = Drawn(MainCell::new(Held::new(Texture2D::NULL)));
static SOFT: Drawn = Drawn(MainCell::new(Held::new(Texture2D::NULL)));
/// How far a dot of the 64 dots is from the edge of the plate, inside below 0.
fn edge(x: f32, y: f32) -> f32 { let (a, b) = ((x - 32.0).abs() - 8.0, (y - 32.0).abs() - 8.0); a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0) - 23.0 }
/// White, shaded at the bottom, with ink around it.
fn inked(d: f32, ink: f32, shade: f32) -> Color {
    let k = (d + ink + 0.5).clamp(0.0, 1.0);
    let v = shade * (1.0 - k);
    Color::lerp(Color::rgb(v, v, v), INK, k).alpha((0.5 - d).clamp(0.0, 1.0))
}
fn plate() -> Texture2D { paint_colors(64, 64, |x, y| inked(edge(x, y), 6.0, if y > 49.0 { 0.78 } else { 1.0 })) }
fn plate_soft() -> Texture2D { paint_colors(64, 64, |x, y| Color::WHITE.alpha((-edge(x, y) / 10.0).clamp(0.0, 1.0))) }
pub fn plate_of(k: &Kit, parent: GameObject, at: Vector2, size: Vector2, color: Color, order: i32, form: Form) -> SpriteRenderer {
    let r = k.show(parent, "plate", form.sprite(size), at, order);
    r.set_drawMode(SpriteDrawMode::Sliced);
    r.set_size(size);
    r.set_color(color);
    r
}
pub fn pill(k: &Kit, parent: GameObject, at: Vector2, size: Vector2, color: Color, order: i32, radius: f32) -> SpriteRenderer { plate_of(k, parent, at, size, color, order, Form::round(radius)) }
pub fn resize(r: SpriteRenderer, size: Vector2, form: Form) { let s = form.sprite(size); if !r.sprite().same(s) { r.set_sprite(s); } r.set_size(size); }
pub fn shadow(k: &Kit, parent: GameObject, at: Vector2, w: f32, h: f32, order: i32, dark: f32) -> SpriteRenderer { plate_of(k, parent, at, v2(w, h), Color::new(0.0, 0.0, 0.0, dark), order, Form::soft(h * 0.5)) }
/// A plate with a slot in it, in which something slides from left to right.
pub fn slot(k: &Kit, at: Vector2, size: Vector2, order: i32) {
    pill(k, k.root.get(), at, size, METAL, order, 0.1_f32.min(size.x.min(size.y) * 0.5));
    pill(k, k.root.get(), at, v2(size.x - 0.22, 0.11), SLOT, order + 1, 0.055);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sign { Tick, Arrow, Dot, Drop }
fn stroke(u: f32, v: f32, a: Vector2, b: Vector2) -> f32 { kit::to_segment(v2(u, v), a, b) }
fn sign_edge(s: Sign, u: f32, v: f32) -> f32 {
    match s {
        Sign::Tick => stroke(u, v, v2(-0.55, 0.02), v2(-0.2, -0.4)).min(stroke(u, v, v2(-0.2, -0.45), v2(0.66, 0.55))) - 0.24,
        Sign::Arrow => ((-u - 0.05).max(0.5 * u + 0.866 * v - 0.42).max(0.5 * u - 0.866 * v - 0.42) - 0.06).min(stroke(u, v, v2(-0.72, 0.0), v2(0.1, 0.0)) - 0.25),
        Sign::Drop => (u.hypot(v + 0.25) - 0.55).min((u.abs() * 0.83 + (v - 0.85) * 0.55).max(-v - 0.3)),
        Sign::Dot => u.hypot(v) - 0.78,
    }
}
pub fn sign(k: &Kit, parent: GameObject, at: Vector2, s: Sign, size: f32, color: Color, order: i32) -> SpriteRenderer {
    static SIGNS: Kept = Kept::new();
    let sprite = SIGNS.or(s as i32, || {
        let t = paint_colors(64, 64, |x, y| { let (u, v) = (x / 32.0 - 1.0, 1.0 - y / 32.0); inked(sign_edge(s, u, v) * 32.0, 4.0, if v < -0.25 && s != Sign::Tick { 0.8 } else { 1.0 }) });
        art::cut(t, art::whole(t), MIDDLE, 64.0)
    });
    let r = k.show(parent, "sign", sprite, at, order);
    grow(r.transform(), size);
    r.set_color(color);
    r
}
/// A plain disc.
pub fn disc(k: &Kit, parent: GameObject, at: Vector2, size: f32, color: Color, order: i32) -> SpriteRenderer { k.symbol(parent, at, 2, size, color, order) }

// ---------------------------------------------------------------------------------------------- light and dark

#[derive(Clone, Copy)]
enum Round { Glow, Hole, Sharp }
fn round(k: &Kit, parent: GameObject, at: Vector2, wide: f32, color: Color, order: i32, what: Round) -> SpriteRenderer {
    static ROUNDS: Kept = Kept::new();
    let sprite = ROUNDS.or(what as i32, || {
        let n = if let Round::Sharp = what { 256 } else { 128 };
        let half = n as f32 / 2.0;
        let t = paint_colors(n, n, |x, y| {
            let d = (x / half - 1.0).hypot(y / half - 1.0);
            Color::WHITE.alpha(match what { Round::Glow => 1.0 - smooth((d - 0.1) / 0.9), Round::Hole => smooth((d - 0.55) / 0.45), Round::Sharp => ((d - 0.985) * half + 0.5).clamp(0.0, 1.0) })
        });
        art::cut(t, art::whole(t), MIDDLE, n as f32)
    });
    let r = k.show(parent, "round", sprite, at, order);
    stretch(r.transform(), wide, wide);
    r.set_color(color);
    r
}
/// Light that fades towards its edge.
pub fn glow(k: &Kit, parent: GameObject, at: Vector2, wide: f32, color: Color, order: i32) -> SpriteRenderer { round(k, parent, at, wide, color, order, Round::Glow) }
/// Everything is dark but a circle.
#[derive(Default)]
pub struct Dark { low: Vector2, high: Vector2, color: Color, hole: Gc<SpriteRenderer>, sides: Vec<Gc<SpriteRenderer>>, pub at: Vector2, pub radius: f32, faded: f32 }
impl Dark {
    pub fn new(k: &Kit, low: Vector2, high: Vector2, color: Color, order: i32, sharp: bool) -> Dark {
        let (root, m) = (k.root.get(), (low + high) * 0.5);
        let hole = Gc::new(round(k, root, m, 1.0, color, order, if sharp { Round::Sharp } else { Round::Hole }));
        Dark { low, high, color, hole, sides: (0..4).map(|_| Gc::new(k.rect(root, m, Vector2::ONE, color, order))).collect(), at: m, radius: 0.0, faded: 1.0 }
    }
    /// The circle never leaves the area.
    pub fn set(&mut self, at: Vector2, radius: f32) {
        let (r, l, h) = (radius.max(0.05), self.low, self.high);
        let at = v2(at.x.clamp(l.x + r, (h.x - r).max(l.x + r)), at.y.clamp(l.y + r, (h.y - r).max(l.y + r)));
        if (at, r) == (self.at, self.radius) { return; }
        (self.at, self.radius) = (at, r);
        // they overlap a little, so that no light comes through between them
        let o = 0.01;
        put(self.hole.transform(), at);
        stretch(self.hole.transform(), r * 2.0 + o, r * 2.0 + o);
        for (s, (low, high)) in self.sides.iter().zip([
            (l, v2(at.x - r + o, h.y)), (v2(at.x + r - o, l.y), h),
            (v2(at.x - r - o / 2.0, l.y), v2(at.x + r + o / 2.0, at.y - r + o)), (v2(at.x - r - o / 2.0, at.y + r - o), v2(at.x + r + o / 2.0, h.y)),
        ]) { fit(s.get(), low, high); }
    }
    pub fn fade(&mut self, by: f32) {
        let by = by.clamp(0.0, 1.0);
        if core::mem::replace(&mut self.faded, by) == by { return; }
        let c = self.color.alpha(self.color.a * by);
        self.hole.set_color(c);
        for s in &self.sides { s.set_color(c); }
    }
}
/// A rectangle (see `Kit::rect`) from corner to corner.
pub fn fit(r: SpriteRenderer, low: Vector2, high: Vector2) {
    let s = high - low;
    let on = s.x > 0.011 && s.y > 0.011;
    r.set_enabled(on);
    if on { put(r.transform(), (low + high) * 0.5); stretch(r.transform(), s.x / 0.16, s.y / 0.16); }
}

// ---------------------------------------------------------------------------------------------- things that move

static C_VECTOR3: il2::meta::ClassRef = il2::meta::ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine\0", "Vector3\0");
il2::icall! { fn set_points(l: LineRenderer, points: Arr<Vector3>) = "UnityEngine.LineRenderer::SetPositions" }
/// A line of many points that all move: one call into the engine instead of one for each.
#[derive(Default)]
pub struct Curve { pub of: Gc<LineRenderer>, points: Gc<Arr<Vector3>> }
impl Curve {
    pub fn new(of: LineRenderer, points: usize) -> Curve { Curve { of: Gc::new(of), points: Gc::new(Arr::values(C_VECTOR3.get(), &vec![Vector3::ZERO; points])) } }
    /// `at` says where a point is, from how far along the line it is (0 to 1).
    pub fn draw(&self, order: i32, at: impl Fn(f32) -> Vector2) {
        let n = self.points.len();
        for i in 0..n { let p = at(i as f32 / (n - 1) as f32).xy0().with_z(order as f32 * -0.01); unsafe { *self.points.data().add(i) = p; } }
        if self.of.alive() { set_points(self.of.get(), self.points.get()); }
    }
}

/// Goes from one colour to the other when something is wrong and slowly back.
#[derive(Default)]
pub struct Blush { of: Gc<SpriteRenderer>, calm: Color, hot: Color, rate: f32, left: f32 }
impl Blush {
    /// `rate`: 2 needs half a second.
    pub fn new(r: SpriteRenderer, calm: Color, hot: Color, rate: f32) -> Blush { Blush { of: Gc::new(r), calm, hot, rate, left: 0.0 } }
    pub fn hit(&mut self) { self.left = 1.0; }
    pub fn tick(&mut self, dt: f32) { if self.left > 0.0 { self.left = (self.left - dt * self.rate).max(0.0); self.of.set_color(Color::lerp(self.calm, self.hot, self.left)); } }
}

struct Bit { of: Gc<SpriteRenderer>, order: i32, at: Vector2, speed: Vector2, color: Color, left: f32, life: f32, turn: f32, spin: f32 }
/// Sparks, crumbs and rings: they fly, fall, fade and are gone.
#[derive(Default)]
pub struct Bits(Vec<Bit>);
impl Bits {
    /// It stands at `at` with this order and colour and turns by `spin` degrees in a second.
    pub fn add(&mut self, r: SpriteRenderer, at: Vector2, order: i32, color: Color, speed: Vector2, life: f32, spin: f32) { self.0.push(Bit { of: Gc::new(r), order, at, speed, color, left: life, life, turn: 0.0, spin }); }
    pub fn tick(&mut self, dt: f32, gravity: f32) {
        self.0.retain_mut(|b| {
            b.left -= dt;
            if b.left <= 0.0 { UObject::Destroy(b.of.gameObject()); return false; }
            b.speed.y -= gravity * dt;
            b.at = b.at + b.speed * dt;
            let t = b.of.transform();
            put_at(t, b.at, b.order);
            if b.spin != 0.0 { b.turn += b.spin * dt; aim(t, b.turn); }
            let seen = b.left / (b.life * 0.35);
            if seen < 1.0 { b.of.set_color(b.color.alpha(b.color.a * seen)); }
            true
        });
    }
}

struct Puff { of: Gc<SpriteRenderer>, from: Vector2, age: f32, life: f32 }
/// Smoke, steam and dust from one place.
#[derive(Default)]
pub struct Puffs { l: Vec<Puff>, color: Color, order: i32, next: usize, due: f32, pub from: Vector2, pub spread: f32, pub rise: f32, pub size: f32, pub rate: f32, pub on: bool }
impl Puffs {
    pub fn new(k: &Kit, parent: GameObject, count: usize, color: Color, order: i32) -> Puffs {
        let l = (0..count).map(|_| { let r = disc(k, parent, Vector2::ZERO, 0.35, color, order); r.set_enabled(false); Puff { of: Gc::new(r), from: Vector2::ZERO, age: 1.0, life: 1.0 } }).collect();
        Puffs { l, color, order, next: 0, due: 0.0, from: Vector2::ZERO, spread: 0.4, rise: 0.7, size: 0.35, rate: 4.0, on: true }
    }
    pub fn tick(&mut self, dt: f32) {
        if self.on { self.due += dt * self.rate; }
        while self.due >= 1.0 {
            self.due -= 1.0;
            let n = self.next;
            self.next = (n + 1) % self.l.len();
            let p = &mut self.l[n];
            (p.from, p.age, p.life) = (self.from + v2(roll(-self.spread, self.spread), roll(-0.05, 0.05)), 0.0, roll(0.9, 1.4));
            p.of.set_enabled(true);
        }
        for (i, p) in self.l.iter_mut().enumerate().filter(|p| p.1.age < p.1.life) {
            p.age += dt;
            if p.age >= p.life { p.of.set_enabled(false); continue; }
            let k = p.age / p.life;
            let t = p.of.transform();
            put_at(t, p.from + v2(((p.age + i as f32) * 3.0).sin() * 0.08, self.rise * k), self.order);
            stretch(t, self.size * (0.6 + k * 0.9), self.size * (0.6 + k * 0.9));
            p.of.set_color(self.color.alpha(self.color.a * (1.0 - k) * (k * 6.0).min(1.0)));
        }
    }
}

/// Chance with a seed. `of_round` gives the same riddle until the next round begins, however often one opens the game.
#[derive(Default)]
pub struct Luck(u64);
impl Luck {
    pub fn new(seed: u64) -> Luck { Luck(seed) }
    pub fn of_round(salt: u64) -> Luck { Luck(ShipStatus::Instance().live().map_or(Random::Range_Int32_Int32(1, i32::MAX), |s| s.GetInstanceID()) as u32 as u64 * 7919 + salt * 104729) }
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ z >> 31) >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn below(&mut self, n: usize) -> usize { (self.unit() * n as f32) as usize }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.unit() }
}
#[test]
fn luck_repeats_and_stays_inside() {
    let (mut a, mut b) = (Luck::new(7), Luck::new(7));
    let mut seen = [0; 6];
    for _ in 0..600 { let n = a.below(6); assert_eq!(n, b.below(6)); seen[n] += 1; }
    assert!(seen.iter().all(|n| (60..140).contains(n)), "{seen:?}");
    assert!((0..100).all(|_| (2.0..3.0).contains(&a.range(2.0, 3.0))));
}
#[test]
fn plates_are_round_and_inked() {
    assert!(edge(32.0, 32.0) < -20.0 && edge(1.0, 1.0) > 3.0 && edge(32.0, 1.5) < 0.5);
    let c = plate_dot(32.0, 3.0);
    assert!((c.r - INK.r).abs() < 0.02 && c.a == 1.0);
    assert_eq!(plate_dot(32.0, 32.0), Color::WHITE);
}
#[cfg(test)]
fn plate_dot(x: f32, y: f32) -> Color { inked(edge(x, y), 6.0, 1.0) }
