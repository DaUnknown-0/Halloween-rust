//! Museum: now and then the planetarium begins its show. The room gets dark, stars and planets turn under the dome, and whoever is inside sees less.
use crate::air::{self, Clock};
use atlas_base::{map::inside, prelude::*};

const OP: u8 = 14;
const BEFORE: f32 = 2.0;
const LASTS: f32 = 16.0;
const FADE: f32 = 1.5;
static CHIME: Cue = Cue::stored(&maps::STORE, "sfx_chime");
struct Sky { shade: Gc<SpriteRenderer>, sky: Gc<SpriteRenderer>, planets: [Gc<SpriteRenderer>; 3], middle: Vector2, half: Vector2, area: Vec<Vector2> }
struct State { sky: RefCell<Option<Sky>>, since: Cell<f32>, clock: Clock, level: Cell<f32>, shown: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { sky: RefCell::new(None), since: Cell::new(-100.0), clock: Clock::new(), level: Cell::new(0.0), shown: Cell::new(0.0) });
static F: Feature = Feature::new("planetarium", |d| d.key == "museum", built, || { S.sky.take(); S.since.set(-100.0); S.clock.stop(); S.level.set(0.0); S.shown.set(0.0); })
    .sees(|at| if S.level.get() > 0.0 && S.sky.borrow().as_ref().is_some_and(|s| inside(&s.area, at)) { air::lerp(1.0, 0.45, S.level.get()) } else { 1.0 });
pub fn start() {
    place::add(&F);
    rpc::register(OP, |_, from| if rpc::from_host(from) && F.live() { begin(); });
}
fn built() {
    CHIME.warm();
    let d = place::map();
    let Some(r) = d.rooms.iter().find(|r| r.room == SystemTypes::Nav) else { return };
    let (min, max) = r.area.iter().fold((r.area[0], r.area[0]), |(l, h), p| (v2(l.x.min(p.x), l.y.min(p.y)), v2(h.x.max(p.x), h.y.max(p.y))));
    let (middle, size) = ((min + max) * 0.5, max - min);
    let holder = air::group("Atlas_Planetarium", place::SHORT);
    let part = |name: &str, s: Sprite, z: f32, wide: Vector2| { let r = air::part(holder, &format!("Atlas_Planetarium_{name}"), s, middle.xy0().with_z(z), wide); r.set_enabled(false); Gc::new(r) };
    let task = |f: &str| art::task(f, 100.0, v2(0.5, 0.5));
    *S.sky.borrow_mut() = Some(Sky {
        shade: part("Shade", air::white(), 8.4, size),
        sky: part("Sky", task("task_museum_dome.png"), 8.35, Vector2::ONE * (size.x.min(size.y) * 0.95)),
        planets: [0, 1, 2].map(|i| part(&format!("Planet_{i}"), task(&format!("task_museum_planet_{i}.png")), 8.3, Vector2::ONE * ((0.35 + 0.18 * i as f32) * 1.5))),
        middle, half: size * 0.5, area: r.area.clone(),
    });
}
fn running() -> bool { engine::time() - S.since.get() < BEFORE + LASTS }
fn begin() {
    let Some(at) = S.sky.borrow().as_ref().map(|s| s.middle) else { return };
    S.since.set(engine::time());
    S.clock.again(BEFORE + LASTS + 45.0, BEFORE + LASTS + 75.0);
    CHIME.play(air::volume(at, 0.45, 0.08, 25.0));
    SHOW.wake();
    info!("[Atlas/Planetarium] show");
}
every_frame! { HOST @4; while { F.live() } { if !running() && S.clock.due((30.0, 45.0), || frame::critical() || frame::lights_out()) { begin(); rpc::send(OP, |_| ()); } } }
every_frame! { SHOW @8; while { F.live() && (running() || S.level.get() > 0.0) } {
    stay();
    if frame::meeting() { S.since.set(-100.0); }
    let (now, all) = (engine::time(), S.sky.borrow());
    let Some(s) = all.as_ref().filter(|s| s.sky.alive()) else { return };
    let t = now - S.since.get();
    let to = if running() { ((t - BEFORE) / FADE).min((BEFORE + LASTS - t) / FADE).clamp(0.0, 1.0) } else { 0.0 };
    let (old, step) = (S.level.get(), engine::delta_time() / FADE * 1.5);
    let level = if old < to { (old + step).min(to) } else { (old - step).max(to) };
    S.level.set(level);
    let show = [s.shade.get(), s.sky.get(), s.planets[0].get(), s.planets[1].get(), s.planets[2].get()];
    if (level > 0.0) != (old > 0.0) { for r in show { r.set_enabled(level > 0.0); } }
    if level <= 0.0 || !air::on_screen(s.middle, s.half.x.max(s.half.y)) { return; }
    // whoever comes in later has not seen it fade in
    if S.shown.replace(level) != level || old == 0.0 {
        s.shade.set_color(Color::new(0.02, 0.03, 0.08, 0.72 * level));
        s.sky.set_color(Color::new(0.75, 0.85, 1.0, level));
        for p in &s.planets { p.set_color(Color::WHITE.alpha(level)); }
    }
    s.sky.transform().set_localRotation(Quaternion::euler_z(now * 4.0));
    for (i, p) in s.planets.iter().enumerate() {
        let i = i as f32;
        let (a, r) = (now * (0.35 - i * 0.09) + i * 2.1, s.half.x.min(s.half.y) * 0.36 * (1.0 + i * 0.75));
        p.transform().set_position(v3(s.middle.x + a.cos() * r, s.middle.y + a.sin() * r * 0.8, 8.3));
    }
} }

il2::on_test! { "planetarium" => |a| { if a.first() == Some(&"show") { begin(); if now::am_host() { rpc::send(OP, |_| ()); } } if let (Some(s), Some(me), Some(&"go")) = (&*S.sky.borrow(), now::me(), a.first()) { me.NetTransform().RpcSnapTo(s.middle + v2(1.5, -1.5)); } format!("planetarium {:.2}", S.level.get()) }; }
