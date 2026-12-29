//! Museum: an arch in the doorway next to the foyer. It turns red when somebody walks through who killed in the last half minute.
use crate::air;
use crate::laser::{doorways, ends};
use atlas_base::{map::mid, prelude::*};
use std::collections::BTreeMap;

const FRESH: f32 = 30.0;
const RED: f32 = 3.0;
const GREEN: f32 = 0.9;
static BEEP: Cue = Cue::stored(&maps::STORE, "sfx_zap");
static CLEAN: Cue = Cue::stored(&maps::STORE, "sfx_ding");
struct Arch { a: Vector2, b: Vector2, beam: Gc<SpriteRenderer>, field: Gc<SpriteRenderer>, lamps: [Gc<SpriteRenderer>; 2] }
struct State { arch: RefCell<Option<Arch>>, kills: RefCell<BTreeMap<u8, f32>>, red: Cell<f32>, green: Cell<f32>, beep: Cell<f32>, shown: Cell<Color> }
static S: MainCell<State> = MainCell::new(State { arch: RefCell::new(None), kills: RefCell::new(BTreeMap::new()), red: Cell::new(0.0), green: Cell::new(0.0), beep: Cell::new(0.0), shown: Cell::new(Color::CLEAR) });
static F: Feature = Feature::new("scanner", |d| d.key == "museum" && options::scanner(), built, || { S.arch.take(); S.kills.borrow_mut().clear(); for c in [&S.red, &S.green, &S.beep] { c.set(0.0); } S.shown.set(Color::CLEAR); });
pub fn start() { place::add(&F) }

fn built() {
    for c in [&BEEP, &CLEAN] { c.warm(); }
    let d = place::map();
    let foyer = d.rooms.iter().find(|r| r.room == SystemTypes::Cafeteria).map_or(Vector2::ZERO, |r| mid(&r.area));
    // the others belong to the lasers
    let Some((s, upright)) = doorways(&d).into_iter().skip(1).step_by(2).min_by(|x, y| (x.0.at - foyer).sqr_magnitude().total_cmp(&(y.0.at - foyer).sqr_magnitude())) else { return };
    let (a, b) = ends(s, upright);
    let holder = air::group("Atlas_Scanner", place::SHORT);
    let part = |name: &str, s: Sprite, at: Vector3| { let r = place::sprite(holder, &format!("Atlas_Scanner_{name}"), place::SHORT, s, at); place::mask(r); r };
    let bar = |name: &str, wide: f32, z: f32| { let r = part(name, air::white(), v3(s.at.x, s.at.y, z)); r.transform().set_localScale(if upright { v3(wide, s.length, 1.0) } else { v3(s.length, wide, 1.0) }); Gc::new(r) };
    let (beam, field) = (bar("Beam", 0.22, 8.4), bar("Field", 1.1, 8.45));
    for (n, p) in [("PostA", a), ("PostB", b)] { part(n, post(), v3(p.x, p.y, p.y / 1000.0 - 0.01)); }
    let lamps = [("LampA", a), ("LampB", b)].map(|(n, p)| Gc::new(part(n, lamp(), v3(p.x, p.y + 1.25, p.y / 1000.0 - 0.02))));
    let blue = Color::new(0.35, 0.75, 1.0, 0.35);
    for (r, a) in [(beam.get(), 0.35), (field.get(), 0.1), (lamps[0].get(), 1.0), (lamps[1].get(), 1.0)] { r.set_color(blue.alpha(a)); }
    *S.arch.borrow_mut() = Some(Arch { a, b, beam, field, lamps });
}
patch! { KILL = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags); while { F.live() } postfix {
    if this.alive() && target.alive() && !this.same(target) && now::dead(target) { S.kills.borrow_mut().insert(this.PlayerId(), engine::time()); }
} }
/// Somebody has walked from `before` to `at`.
pub fn walked(id: u8, before: Vector2, at: Vector2) {
    let arch = S.arch.borrow();
    let Some(k) = arch.as_ref().filter(|k| F.live() && air::cross(before, at, k.a, k.b)) else { return };
    if frame::meeting() || frame::lights_out() { return; }
    let now = engine::time();
    if S.kills.borrow().get(&id).is_some_and(|t| now - t < FRESH) { S.red.set(now + RED); S.beep.set(now); }
    else if now >= S.red.get() { S.green.set(now + GREEN); if air::seen(k.a, k.b) { CLEAN.play(0.12); } }
}
every_frame! { TICK @2; while { F.live() } {
    let arch = S.arch.borrow();
    let Some(k) = arch.as_ref() else { return };
    let (now, power) = (engine::time(), !frame::lights_out());
    let c = if !power { S.red.set(0.0); S.green.set(0.0); Color::new(0.1, 0.1, 0.12, 0.35) }
        else if now < S.red.get() {
            if now >= S.beep.get() && air::seen(k.a, k.b) { BEEP.play(0.3); S.beep.set(now + 0.5); }
            if (now * 6.0).fract() < 0.55 || calm::on() { Color::new(1.0, 0.12, 0.1, 0.95) } else { Color::new(0.45, 0.05, 0.05, 0.6) }
        }
        else if now < S.green.get() { Color::new(0.25, 1.0, 0.35, 0.9) }
        else if !air::on_screen((k.a + k.b) * 0.5, 2.0) { return }
        else { Color::new(0.35, 0.75, 1.0, 0.35 + 0.08 * (now * 2.5).sin()) };
    let old = S.shown.get();
    if (c.a - old.a).abs() < 0.004 && c.alpha(0.0) == old.alpha(0.0) { return; }
    S.shown.set(c);
    if k.beam.alive() { k.beam.set_color(c); }
    if k.field.alive() { k.field.set_color(c.alpha(c.a * 0.3)); }
    if c.alpha(0.0) != old.alpha(0.0) { for l in k.lamps.iter().filter(|l| l.alive()) { l.set_color(c.alpha(1.0)); } }
} }

il2::on_test! {
    // `do tormods scan kill`: the player kills somebody, wherever he is; `scan a`, then `scan b`: walks through the arch
    "scan" => |a| {
        let all = S.arch.borrow();
        let (Some(k), Some(me)) = (all.as_ref(), now::me()) else { return "no arch".into() };
        match a.first().copied().unwrap_or("") { "kill" => if let Some(p) = frame::all().iter().find(|p| !p.me && !p.dead) { me.RpcMurderPlayer(p.who, true); }, s @ ("a" | "b") => me.NetTransform().RpcSnapTo(crate::laser::beside(k.a, k.b, s == "b")), _ => () }
        format!("arch at {:.1}/{:.1}, red {:.1}, green {:.1}", k.a.x, k.a.y, S.red.get() - engine::time(), S.green.get() - engine::time())
    };
}

fn post() -> Sprite {
    air::drawn(10, 24, 120, v2(0.5, 0.04), 80.0, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let within = |a: i32, b: i32, c: i32, d: i32| x >= a && x <= b && y >= c && y <= d;
        let (foot, pole, head) = (within(1, 22, 0, 7), within(6, 17, 6, 108), within(3, 20, 96, 112));
        if !(foot || pole || head) { return Color::CLEAR; }
        if !(within(2, 21, 1, 6) || (pole && within(7, 16, 6, 108)) || within(4, 19, 97, 111)) { return Color::rgb(0.11, 0.118, 0.149); }
        let s = 0.55 + 0.45 * ((x - 4) as f32 / 16.0 * std::f32::consts::PI).sin();
        let (a, b) = if head { ([70.0, 78.0, 96.0], [40.0, 40.0, 45.0]) } else { ([120.0, 128.0, 140.0], [60.0, 60.0, 65.0]) };
        Color::rgb((a[0] * s + b[0]) / 255.0, (a[1] * s + b[1]) / 255.0, (a[2] * s + b[2]) / 255.0)
    })
}
fn lamp() -> Sprite {
    air::drawn(11, 20, 20, v2(0.5, 0.5), 80.0, |x, y| match (x - 10.0).hypot(y - 10.0) { d if d > 9.5 => Color::CLEAR, d if d > 7.5 => Color::rgb(0.118, 0.118, 0.141), d => { let v = air::lerp(1.0, 0.745, d / 7.5); Color::rgb(v, v, v) } })
}
