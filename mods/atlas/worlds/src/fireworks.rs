//! Carnival: every now and then fireworks light up the whole sky, and everybody sees further for a moment. `rocket` lets a single one rise anywhere on a map.
use crate::air::{self, Clock, Dice};
use crate::park_fun::POP;
use atlas_base::prelude::*;
use std::f32::consts::TAU;

const OP: u8 = 25;
const BEFORE: f32 = 1.5;
const LASTS: f32 = 9.0;
/// How long the sparks of one rocket burn.
const BURNS: f32 = 2.2;
static RISE: Cue = Cue::stored(&maps::STORE, "sfx_whoosh");
const COLORS: [Color; 6] = [Color::rgb(1.0, 0.35, 0.4), Color::rgb(0.45, 0.8, 1.0), Color::rgb(1.0, 0.85, 0.35), Color::rgb(0.6, 1.0, 0.5), Color::rgb(0.9, 0.5, 1.0), Color::rgb(1.0, 0.6, 0.25)];

struct Dot { r: Gc<SpriteRenderer>, t: Gc<Transform>, way: Cell<Vector2> }
/// One rocket and its sparks. `stage`: 0 dark, 1 rises, 2 burns.
struct Burst { root: Gc<GameObject>, rocket: Dot, halo: Dot, sparks: Vec<Dot>, color: Cell<Color>, stage: Cell<u8> }
/// Where it bursts and how big, for this frame.
struct Look { from: Vector2, top: Vector2, radius: f32, spark: f32, halo: f32, light: f32 }
impl Burst {
    fn new(parent: Option<GameObject>, layer: i32, sparks: usize, rocket: f32) -> Burst {
        let root = GameObject::named("Atlas_Burst");
        root.set_layer(layer);
        if let Some(p) = parent { root.transform().SetParent_Transform_Boolean(p.transform(), false); }
        root.SetActive(false);
        let dot = |name: &str| { let r = place::child(root, name, layer).add::<SpriteRenderer>(); r.set_sprite(spark()); Dot { r: Gc::new(r), t: Gc::new(r.transform()), way: Cell::new(Vector2::ZERO) } };
        let b = Burst { rocket: dot("Rocket"), halo: dot("Halo"), sparks: (0..sparks).map(|_| dot("Spark")).collect(), root: Gc::new(root), color: Cell::new(Color::WHITE), stage: Cell::new(0) };
        b.rocket.t.set_localScale(v3(rocket, rocket, 1.0));
        b.rocket.r.set_color(Color::new(1.0, 0.9, 0.7, 0.9));
        b
    }
    fn order(&self, sparks: i32, halo: i32) { self.halo.r.set_sortingOrder(halo); for d in self.sparks.iter().chain([&self.rocket]) { d.r.set_sortingOrder(sparks); } }
    fn scatter(&self, dice: &mut Dice, near: f32) {
        let n = self.sparks.len() as f32;
        for (k, s) in self.sparks.iter().enumerate() { let a = (k as f32 + dice.range(-0.3, 0.3)) / n * TAU; s.way.set(v2(a.cos(), a.sin()) * dice.range(near, 1.05)); }
    }
    /// `t`: seconds since it burst, negative while it rises for `rise` seconds. True in the frame in which it bursts.
    fn show(&self, t: f32, rise: f32, calm: bool, l: &Look) -> bool {
        let stage = if t >= BURNS || t <= -rise { 0 } else if t < 0.0 { 1 } else { 2 };
        let before = self.stage.replace(stage);
        if stage != before {
            self.root.SetActive(stage != 0);
            if stage != 0 { self.rocket.r.set_enabled(stage == 1); self.halo.r.set_enabled(stage == 2 && !calm); for s in &self.sparks { s.r.set_enabled(stage == 2); } }
        }
        if stage == 0 { return false; }
        if stage == 1 {
            let u = 1.0 + t / rise;
            let q = (1.0 - u) * (1.0 - u);
            self.rocket.t.set_localPosition(v3(air::lerp(l.from.x, l.top.x, u) + (u * 9.0).sin() * 0.05, air::lerp(l.top.y, l.from.y, q), 0.0));
            return false;
        }
        let (life, q, c) = (t / BURNS, 1.0 - (t / 0.9).min(1.0), self.color.get());
        let (r, down, size, a) = (l.radius * (1.0 - q * q), 0.35 * t * t, l.spark * (1.2 - life * 0.6), (1.2 - life * 1.2).min(1.0));
        // twinkling and shrinking: one half of the sparks in every frame
        let half = (engine::frame_count() & 1) as usize;
        for (k, s) in self.sparks.iter().enumerate() {
            let w = s.way.get();
            s.t.set_localPosition(v3(l.top.x + w.x * r, l.top.y + w.y * r - down, 0.0));
            if k & 1 != half && before == 2 { continue; }
            s.t.set_localScale(v3(size, size, 1.0));
            s.r.set_color(c.alpha(a * if calm { 0.8 } else { 0.75 + 0.25 * (t * 30.0 + k as f32).sin() }));
        }
        if !calm {
            let h = (1.0 - t / 1.4).max(0.0);
            if before != 2 { self.halo.t.set_localScale(v3(l.halo, l.halo, 1.0)); }
            self.halo.t.set_localPosition(l.top.xy0());
            self.halo.r.set_color(c.alpha(l.light * h * h));
        }
        before != 2
    }
    fn dark(&self) { if self.stage.replace(0) != 0 && self.root.alive() { self.root.SetActive(false); } }
}
fn spark() -> Sprite {
    air::drawn(40, 32, 32, v2(0.5, 0.5), 100.0, |x, y| { let r = (x - 16.0).hypot(y - 16.0) / 16.0; let w = 0.784 + 0.216 * (1.0 - r * 2.0).max(0.0); Color::new(1.0, w, w, (1.0 - r).max(0.0).powf(1.6)) })
}

// ---------------------------------------------------------------------------------------------- the show over the carnival

struct Plan { at: f32, x: f32, y: f32, rise: f32, size: f32 }
struct Show { since: Cell<f32>, clock: Clock, flash: Cell<f32>, color: Cell<Color>, root: Held<GameObject>, veil: Held<SpriteRenderer>, plan: RefCell<Vec<(Plan, Burst)>> }
static S: MainCell<Show> = MainCell::new(Show { since: Cell::new(-100.0), clock: Clock::new(), flash: Cell::new(0.0), color: Cell::new(Color::WHITE), root: Held::new(GameObject::NULL), veil: Held::new(SpriteRenderer::NULL), plan: RefCell::new(Vec::new()) });
static F: Feature = Feature::new("fireworks", |d| d.key == "park", || { RISE.warm(); ready(); }, || {
    S.since.set(-100.0);
    S.clock.stop();
    S.flash.set(0.0);
    S.plan.borrow_mut().clear();
    if S.root.get().alive() { UObject::Destroy(S.root.get()); }
    S.root.set(GameObject::NULL);
}).sees(|_| 1.0 + 0.35 * S.flash.get());
pub fn start() {
    place::add(&F);
    rpc::register(OP, |r, from| if rpc::from_host(from) && F.live() { begin(r.ReadByte()); });
}
fn running() -> bool { engine::time() - S.since.get() < BEFORE + LASTS + 2.0 }
fn plan(i: usize, n: usize, dice: &mut Dice) -> (Plan, usize) {
    let at = BEFORE + i as f32 * (LASTS - 2.2) / n as f32 + dice.range(-0.2, 0.35);
    let p = Plan { at, x: dice.range(-0.42, 0.42), y: dice.range(0.12, 0.42), rise: dice.range(0.8, 1.1), size: dice.range(0.85, 1.3) };
    (p, dice.below(COLORS.len() as i32) as usize)
}
/// The rockets are made with the map: 300 objects at the start of a show would be seen as a jerk.
fn ready() -> bool {
    let Some(hud) = now::hud() else { return false };
    if S.root.get().alive() { return true; }
    let root = place::child(hud.gameObject(), "Atlas_Fireworks", place::UI);
    root.transform().set_localPosition(v3(0.0, 0.0, 2.0));
    let veil = place::child(root, "Veil", place::UI).add::<SpriteRenderer>();
    veil.set_sprite(air::white());
    veil.set_sortingOrder(-20);
    veil.transform().set_localScale(v3(40.0, 24.0, 1.0));
    veil.set_enabled(false);
    S.root.set(root);
    S.veil.set(veil);
    let mut dice = Dice::new(0);
    *S.plan.borrow_mut() = (0..9).map(|i| { let b = Burst::new(Some(root), place::UI, 30, 0.9); b.order(-10, -12); (plan(i, 9, &mut dice).0, b) }).collect();
    true
}
fn begin(seed: u8) {
    if !ready() { return; }
    S.since.set(engine::time());
    S.clock.again(BEFORE + LASTS + 70.0, BEFORE + LASTS + 110.0);
    let mut dice = Dice::new(seed as i32 * 7919 + 17);
    for (i, (p, b)) in S.plan.borrow_mut().iter_mut().enumerate() {
        b.dark();
        let (new, c) = plan(i, 9, &mut dice);
        *p = new;
        b.color.set(COLORS[c]);
        b.scatter(&mut dice, 0.75);
    }
    RISE.play(0.35);
    SHOW.wake();
    info!("[Atlas/Fireworks] show {seed}");
}
every_frame! { HOST @4; while { F.live() } { if options::FIREWORKS.get() && !running() && S.clock.due((45.0, 70.0), frame::critical) { let seed = Random::Range_Int32_Int32(0, 256) as u8; begin(seed); rpc::send(OP, |w| w.Write_Byte(seed)); } } }
every_frame! { SHOW @8; while { S.root.get().alive() && (running() || S.flash.get() > 0.0) } {
    stay();
    if frame::meeting() { S.since.set(-100.0); }
    let (t, calm) = (engine::time() - S.since.get(), calm::on());
    let (h, w) = engine::camera_half();
    let mut flash = 0f32;
    for (p, b) in S.plan.borrow().iter() {
        let t = t - p.at;
        let look = Look { from: v2(p.x * 2.0 * w, -h * 1.1), top: v2(p.x * 2.0 * w, p.y * 2.0 * h), radius: p.size * h * 0.42, spark: 1.25, halo: p.size * h * 2.6, light: 0.32 };
        if b.show(t, p.rise, calm, &look) { POP.play(0.3); S.color.set(b.color.get()); }
        if t >= 0.0 { flash = flash.max(1.0 - t / 1.1); }
    }
    let f = flash.max(S.flash.get() - engine::delta_time() * 2.0).max(0.0);
    S.flash.set(f);
    let veil = S.veil.get();
    veil.set_enabled(f > 0.0 && !calm);
    if f > 0.0 && !calm { veil.set_color(S.color.get().alpha(0.1 * f)); }
} }

// ---------------------------------------------------------------------------------------------- single rockets

struct Rocket { b: Burst, busy: bool, t: f32, at: Vector2, rise: f32, drift: f32, size: f32, volume: f32 }
static ROCKETS: MainCell<RefCell<Vec<Rocket>>> = MainCell::new(RefCell::new(Vec::new()));
/// The bang of a rocket, for fireworks of other mods. Null while it is on its way.
pub fn bang() -> AudioClip { POP.get() }
/// One rocket at a place of the map, on this screen only. `over`: above the darkness, seen by everybody who looks there. False when too many fly.
pub fn rocket(burst: Vector2, size: f32, color: Option<Color>, volume: f32, rise: f32, over: bool) -> bool {
    if now::hud().is_none() { return false; }
    let mut l = ROCKETS.borrow_mut();
    l.retain(|r| r.b.root.alive());
    let i = match l.iter().position(|r| !r.busy) {
        Some(i) => i,
        None if l.len() >= 14 => return false,
        None => { let b = Burst::new(None, place::EFFECTS, 26, 0.7); l.push(Rocket { b, busy: false, t: 0.0, at: burst, rise, drift: 0.0, size, volume }); l.len() - 1 }
    };
    let mut dice = Dice::new(Random::Range_Int32_Int32(0, i32::MAX));
    let r = &mut l[i];
    r.b.root.transform().set_position(v3(0.0, 0.0, if over { -5.0 } else { -1.0 }));
    r.b.order(if over { 30 } else { 0 }, if over { 30 } else { 0 });
    r.b.color.set(color.unwrap_or(COLORS[dice.below(COLORS.len() as i32) as usize]));
    r.b.scatter(&mut dice, 0.72);
    (r.busy, r.at, r.size, r.volume, r.rise, r.drift) = (true, burst, size.clamp(0.3, 5.0), volume.clamp(0.0, 1.0), rise.clamp(0.0, 20.0), dice.range(-0.5, 0.5));
    r.t = -r.lift();
    if r.rise > 0.0 { r.sound(&RISE, 0.7); }
    drop(l);
    FLY.wake();
    true
}
pub fn clear() { for r in ROCKETS.take() { if r.b.root.alive() { UObject::Destroy(r.b.root.get()); } } }
impl Rocket {
    /// Seconds until it bursts.
    fn lift(&self) -> f32 { if self.rise > 0.0 { (0.5 + self.rise * 0.12).clamp(0.6, 1.6) } else { 0.0 } }
    fn sound(&self, c: &'static Cue, share: f32) {
        let near = frame::me().map_or(1.0, |m| 1.0 - (((m.at - self.at).magnitude() - 6.0) / 20.0).clamp(0.0, 1.0));
        if near > 0.02 && self.volume > 0.0 && !frame::meeting() { c.play(self.volume * share * near); }
    }
}
every_frame! { FLY @8; while { ROCKETS.borrow().iter().any(|r| r.busy) } {
    stay();
    let (dt, calm) = (engine::delta_time(), calm::on());
    for r in ROCKETS.borrow_mut().iter_mut().filter(|r| r.busy) {
        if !r.b.root.alive() { r.busy = false; continue; }
        // a rocket without a way up bursts in its first frame
        let first = r.t == 0.0 && r.rise <= 0.0;
        r.t += dt;
        if r.t >= BURNS { r.busy = false; r.b.dark(); continue; }
        let look = Look { from: r.at + v2(r.drift, -r.rise), top: r.at, radius: r.size, spark: 0.55 + 0.35 * r.size.min(2.5), halo: r.size * 7.0, light: 0.28 };
        let lift = r.lift().max(0.01);
        // the first frame begins a little after the start of the way
        if r.b.show(r.t.max(0.001 - lift), lift, calm, &look) || first { r.sound(&POP, 1.0); }
    }
} }

il2::on_test! {
    // `do tormods fireworks show`: the same as if the host had begun it; `rockets`: three of them around the player
    "fireworks" => |a| {
        let at = frame::me().map_or(Vector2::ZERO, |m| m.at);
        match a.first().copied().unwrap_or("") {
            "show" => { begin(3); if now::am_host() { rpc::send(OP, |w| w.Write_Byte(3)); } }
            "rockets" => { rocket(at + v2(-2.2, 1.2), 1.6, None, 0.12, 0.0, true); rocket(at + v2(2.2, 1.6), 1.2, Some(Color::rgb(0.0, 1.0, 1.0)), 0.12, 3.0, true); rocket(at + v2(0.2, 1.9), 1.8, None, 0.12, 1.5, true); }
            _ => (),
        }
        format!("show {}, rockets {}", running(), ROCKETS.borrow().iter().filter(|r| r.busy).count())
    };
}

#[cfg(test)]
#[test]
fn everybody_sees_the_same_show() {
    let mut a = Dice::new(42 * 7919 + 17);
    let (p, c) = plan(0, 9, &mut a);
    assert!((BEFORE - 0.2..BEFORE + 0.35).contains(&p.at) && (-0.42..0.42).contains(&p.x) && (0.12..0.42).contains(&p.y) && c < 6);
}
