//! Light in the Amberhive: a lantern in every room, the sun that wanders over the well, golden pollen under the flowers. When the lights go out the lanterns
//! go dark one after the other. The host sends its clock once a second.
use super::*;
use atlas_base::{options, props};
use steps::{LASTS, PEOPLE};

pub const STATE: u8 = 16;
pub const PRINTS: u8 = 17;
/// The sun goes round once in so many seconds.
const DAY: f32 = 600.0;
/// The reactor: from here it gets dark.
const SOURCE: Vector2 = v2(-17.2, 0.0);
struct Lamp { jar: Gc<SpriteRenderer>, glow: Gc<SpriteRenderer>, at: Vector2, from: Cell<f32>, shown: Cell<f32> }
struct State {
    clock: Cell<f32>, synced: Cell<bool>, pollen: Cell<bool>, dark: Cell<bool>, led: Cell<bool>, paused: Cell<bool>, generation: Cell<i32>, since: Cell<f32>, lamps_rest: Cell<bool>,
    next_state: Cell<f32>, next_all: Cell<f32>, cursor: Cell<Option<usize>>, next_new: Cell<f32>, next_step: Cell<f32>, next_option: Cell<f32>,
    lamps: RefCell<Vec<Lamp>>, racks: RefCell<Vec<(Gc<SpriteRenderer>, Color)>>, sun: Held<SpriteRenderer>, sun_at: Cell<f32>, mat: Held<SpriteRenderer>, mat_on: Cell<bool>, flowers: Cell<Option<Vector2>>,
}
static S: MainCell<State> = MainCell::new(State {
    clock: Cell::new(0.0), synced: Cell::new(false), pollen: Cell::new(false), dark: Cell::new(false), led: Cell::new(false), paused: Cell::new(false), generation: Cell::new(0), since: Cell::new(-10.0), lamps_rest: Cell::new(false),
    next_state: Cell::new(0.0), next_all: Cell::new(0.0), cursor: Cell::new(None), next_new: Cell::new(0.0), next_step: Cell::new(0.0), next_option: Cell::new(0.0),
    lamps: RefCell::new(Vec::new()), racks: RefCell::new(Vec::new()), sun: Held::new(SpriteRenderer::NULL), sun_at: Cell::new(-1.0), mat: Held::new(SpriteRenderer::NULL), mat_on: Cell::new(true), flowers: Cell::new(None),
});
static F: Feature = Feature::new("hive life", |d| d.hive.is_some(), built, || { S.lamps.borrow_mut().clear(); S.racks.borrow_mut().clear(); S.sun.set(SpriteRenderer::NULL); S.mat.set(SpriteRenderer::NULL); });
pub fn start() { place::add(&F) }
pub fn clock() -> f32 { S.clock.get() }
pub fn generation() -> i32 { S.generation.get() }
pub fn synced() -> bool { S.synced.get() }
/// Does pollen stick to the feet in this round?
pub fn pollen() -> bool { S.pollen.get() }
pub fn in_pollen(p: Vector2) -> bool { S.flowers.get().is_some_and(|f| { let d = p - f; (d.x / 0.8).powi(2) + (d.y / 0.65).powi(2) <= 1.0 }) }
/// A drawing one unit wide. `f` gets -1 to 1, up is up.
pub fn drawn(key: i32, w: i32, h: i32, f: impl Fn(f32, f32) -> Color) -> Sprite { air::drawn(key, w, h, v2(0.5, 0.5), w as f32, |x, y| f(x / w as f32 * 2.0 - 1.0, y / h as f32 * 2.0 - 1.0)) }
/// Something of the life here, on the layer of the players.
pub fn piece(name: &str, s: Sprite, at: Vector2, z: f32, size: Vector2) -> SpriteRenderer {
    let r = place::sprite(super::S.root.get(), name, PEOPLE, s, at.xy0().with_z(z));
    r.transform().set_localScale(v3(size.x, size.y, 1.0));
    place::mask(r);
    r
}
pub fn glow() -> Sprite { drawn(101, 64, 64, |x, y| Color::WHITE.alpha((1.0 - x.hypot(y)).clamp(0.0, 1.0).powf(1.6))) }
fn jar() -> Sprite {
    drawn(102, 32, 44, |x, y| {
        if y > 0.65 && y < 0.83 && x.abs() < 0.7 { return Color::rgb(0.35, 0.23, 0.12); }
        let edge = x * x / 0.65 + y * y / 0.9;
        if edge > 1.0 { return Color::CLEAR; }
        let s = air::lerp(0.6, 1.0, 1.0 - edge);
        Color::new(s, s * 0.83, s * 0.4, ((1.0 - edge) * 12.0).min(1.0))
    })
}
fn beam() -> Sprite {
    drawn(103, 96, 128, |x, y| {
        let w = 0.09 + 0.85 * (1.0 - y) * 0.5;
        Color::WHITE.alpha(((1.0 - x.abs() / w) * 5.0).clamp(0.0, 1.0) * ((1.0 - y.abs()) * 5.0).clamp(0.0, 1.0) * (0.87 + 0.13 * (x / w * 29.0).sin()))
    })
}

fn built() {
    let (d, host) = (place::map(), now::am_host());
    for c in [&S.clock, &S.next_state, &S.next_all, &S.next_new, &S.next_step, &S.next_option] { c.set(0.0); }
    S.since.set(-10.0);
    S.sun_at.set(-1.0);
    S.generation.set(0);
    S.cursor.set(None);
    for (c, v) in [(&S.led, host), (&S.synced, host), (&S.pollen, host && options::pollen()), (&S.dark, false), (&S.paused, false), (&S.lamps_rest, false)] { c.set(v); }
    S.flowers.set(d.props.iter().find(|p| p.kind == "flower_pots").map(|p| v2((p.foot.0 + p.foot.1) / 2.0 - 1.05, p.base + 0.55)));
    let mat = piece("PollenMat", glow(), S.flowers.get().unwrap_or(Vector2::ZERO), place::FLOOR_Z - 0.7, v2(1.6, 1.3));
    mat.set_color(Color::new(1.0, 0.64, 0.06, 0.32));
    mat.set_enabled(false);
    S.mat.set(mat);
    let mut lamps: Vec<Lamp> = d.rooms.iter().filter(|r| r.area.len() > 2).map(|r| {
        let at = v2(atlas_base::map::mid(&r.area).x, r.area.iter().map(|p| p.y).fold(f32::MIN, f32::max).max(atlas_base::map::mid(&r.area).y) - 0.7);
        let z = place::depth(at.y);
        Lamp { jar: Gc::new(piece(&format!("GlowHoneyLantern_{}", r.key), jar(), at, z, v2(0.42, 0.58))), glow: Gc::new(piece(&format!("GlowHoneyHalo_{}", r.key), glow(), at, z - 0.001, v2(2.6, 2.2))), at, from: Cell::new(1.0), shown: Cell::new(-1.0) }
    }).collect();
    lamps.sort_by(|a, b| (a.at - SOURCE).sqr_magnitude().total_cmp(&(b.at - SOURCE).sqr_magnitude()));
    *S.lamps.borrow_mut() = lamps;
    let sun = piece("CrownSun", beam(), Vector2::ZERO, place::FLOOR_Z - 0.8, v2(7.0, 4.8));
    sun.set_enabled(host);
    S.sun.set(sun);
    *S.racks.borrow_mut() = ["glow_rack", "lantern_cart"].iter().flat_map(|k| props::of_kind(k)).map(|p| (Gc::new(p.1), p.1.color())).collect();
}

every_frame! { TICK @8; while { F.live() } {
    stay();
    let (dt, now, paused, host) = (engine::delta_time().clamp(0.0, 0.2), engine::time(), frame::meeting(), now::am_host());
    if S.led.replace(host) != host && host { S.synced.set(true); S.sun.get().set_enabled(true); anew(); }
    if !paused { S.clock.set(clock() + dt); }
    if S.paused.replace(paused) != paused { if paused { if host { anew(); } else { steps::clear(); } } else if host { S.next_all.set(now + 1.5); } }
    lamps();
    if engine::frame_count() % 2 == 0 { return; }
    if host { lead(now, paused); }
    sun();
    let (mat, on) = (S.mat.get(), S.flowers.get().is_some() && pollen() && synced() && !paused);
    if S.mat_on.get() != on && mat.alive() { S.mat_on.set(on); mat.set_enabled(on); }
} }
/// Host: what was sent of the prints is void.
fn anew() { steps::clear(); S.generation.set(generation() + 1); S.next_state.set(0.0); S.cursor.set(None); }
fn lead(now: f32, paused: bool) {
    if now >= S.next_option.get() { S.next_option.set(now + 0.25); let on = options::pollen(); if S.pollen.replace(on) != on { anew(); } }
    let dark = frame::lights_out();
    if S.dark.get() != dark {
        let levels: Vec<f32> = (0..S.lamps.borrow().len()).map(light).collect();
        for (l, v) in S.lamps.borrow().iter().zip(levels) { l.from.set(v); }
        S.dark.set(dark);
        S.since.set(clock());
        S.lamps_rest.set(false);
        S.next_state.set(0.0);
    }
    if !paused && pollen() && clock() >= S.next_step.get() { S.next_step.set(clock() + 0.08); steps::lead(); }
    if now >= S.next_state.get() {
        S.next_state.set(now + 1.0);
        rpc::send(OP, |w| {
            w.Write_Byte(STATE); w.Write_Byte(1); w.Write_Single(clock()); w.Write_Int32(generation()); w.Write(pollen()); w.Write(dark); w.Write_Single(S.since.get());
            let l = S.lamps.borrow();
            w.Write_Byte(l.len() as u8);
            for l in l.iter() { w.Write_Single(l.from.get()); }
        });
    }
    if S.cursor.get().is_none() && now >= S.next_all.get() { S.next_all.set(now + LASTS); if steps::any() { S.cursor.set(Some(0)); } }
    if let Some(at) = S.cursor.get() { S.cursor.set(steps::send_from(at)); }
    if steps::waiting() && now >= S.next_new.get() { S.next_new.set(now + 0.1); steps::send_new(); }
}
pub fn receive(what: u8, r: MessageReader) {
    if now::am_host() { return; }
    let sane = |c: f32| c.is_finite() && (0.0..=604800.0).contains(&c);
    if what == STATE && r.ReadByte() == 1 {
        let (clock, generation, pollen, dark, since, n) = (r.ReadSingle(), r.ReadInt32(), r.ReadBoolean(), r.ReadBoolean(), r.ReadSingle(), r.ReadByte());
        if !sane(clock) || !since.is_finite() || since > clock || n as usize != S.lamps.borrow().len() { return; }
        let levels: Vec<f32> = (0..n).map(|_| r.ReadSingle()).collect();
        if levels.iter().any(|l| !(0.0..=1.0).contains(l)) { return; }
        if S.generation.replace(generation) != generation || !pollen { steps::clear(); }
        S.clock.set(clock); S.pollen.set(pollen); S.dark.set(dark); S.since.set(since); S.lamps_rest.set(false);
        for (l, v) in S.lamps.borrow().iter().zip(levels) { l.from.set(v); }
        if !S.synced.replace(true) && S.sun.get().alive() { S.sun.get().set_enabled(true); }
    } else if what == PRINTS {
        let (generation, clock, n) = (r.ReadInt32(), r.ReadSingle(), r.ReadByte());
        if synced() && pollen() && !now::meeting_or_exile() && generation == self::generation() && sane(clock) && steps::receive(r, clock, n).is_some() { S.clock.set(clock); }
    }
}

/// How bright lamp `i` is `age` seconds after the light went out or came back.
fn fade(from: f32, dark: bool, i: usize, age: f32) -> f32 { air::lerp(from, if dark { 0.0 } else { 1.0 }, atlas_base::figure::smooth(((age - i as f32 * 0.13) / 0.45).clamp(0.0, 1.0))) }
fn light(i: usize) -> f32 { fade(S.lamps.borrow()[i].from.get(), S.dark.get(), i, clock() - S.since.get()) }
fn lamps() {
    if S.lamps_rest.get() { return; }
    let l = S.lamps.borrow();
    S.lamps_rest.set(clock() - S.since.get() > 0.5 + l.len() as f32 * 0.13);
    for (i, l) in l.iter().enumerate() {
        let k = light(i);
        if l.shown.replace(k) == k || !l.jar.alive() || !l.glow.alive() { continue; }
        l.glow.set_color(Color::new(1.0, 0.64, 0.13, k * 0.3));
        l.jar.set_color(Color::rgb(air::lerp(0.18, 1.0, k), air::lerp(0.12, 0.81, k), air::lerp(0.08, 0.31, k)));
        if i > 0 { continue; }
        // the racks with the glowing jars belong to the first one
        let b = air::lerp(0.24, 1.0, k);
        for (r, c) in S.racks.borrow().iter().filter(|r| r.0.alive()) { r.set_color(Color::new(c.r * b, c.g * b, c.b * b, r.color().a)); }
    }
}
fn sun() {
    let r = S.sun.get();
    if (clock() - S.sun_at.get()).abs() < 0.2 || !air::on_screen(v2(0.0, 0.4), 6.0) || !r.alive() { return; }
    S.sun_at.set(clock());
    let (s, c) = (clock() / DAY * core::f32::consts::TAU).sin_cos();
    r.transform().SetPositionAndRotation(v3(s * 2.5, 0.4 + c * 0.9, place::FLOOR_Z - 0.8), Quaternion::euler_z(-24.0 + s * 32.0));
    r.set_color(Color::new(1.0, 0.83, 0.42, 0.14 + 0.035 * c));
}
pub fn state() -> String { format!("life {:.1}, pollen {}, dark {}, lamps {:.2}", clock(), pollen(), S.dark.get(), S.lamps.borrow().iter().map(|l| l.shown.get()).sum::<f32>()) }

#[cfg(test)]
#[test]
fn one_after_the_other() {
    assert_eq!((fade(1.0, true, 0, 0.45), fade(1.0, true, 3, 0.39), fade(1.0, true, 3, 0.84), fade(0.4, false, 0, 1.0)), (0.0, 1.0, 0.0, 1.0));
    assert!((fade(1.0, true, 0, 0.225) - 0.5).abs() < 1e-5);
}
