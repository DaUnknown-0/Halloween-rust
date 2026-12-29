//! Park: the rides run by themselves. While one does, its crossing, gate or bridge is shut. The turnstiles turn one way only, and the ghost train takes a picture of whoever is inside.
use crate::air;
use crate::park_fun::{self, CREAK, THUD};
use atlas_base::{guard, map::inside, prelude::*};
use sabotage::Kind;

const OP: u8 = 10;
const PHOTO: u8 = 0xF0;
const MASCOT: u8 = 254;
/// The bell rings this long before anything moves.
const BELL: f32 = 2.0;
type Area = (Vector2, Vector2);
const CROSSINGS: [Area; 2] = [(v2(6.8, 11.0), v2(8.0, 14.2)), (v2(10.5, 7.3), v2(13.7, 8.5))];
const DISC_GATE: Area = (v2(-16.5, 5.99), v2(-14.0, 6.51));
const BRIDGE: Area = (v2(17.0, -8.7), v2(19.0, -7.3));
/// The first lets one in, to the north. The second lets one out.
const TURNS: [Area; 2] = [(v2(-4.5, -3.5), v2(-2.0, -3.0)), (v2(2.0, -3.5), v2(4.5, -3.0))];
const DISC: Vector2 = v2(-14.0, 1.5);
const SCREEN: Vector2 = v2(-18.8, -12.6);
static TRACK: [Vector2; 5] = [v2(23.9, 7.9), v2(7.4, 7.9), v2(7.4, 18.4), v2(23.9, 18.4), v2(23.9, 7.9)];
static CANAL: [Vector2; 2] = [v2(21.5, -8.0), v2(9.5, -8.0)];
static TUNNEL: [Vector2; 8] = [v2(-15.0, -4.2), v2(-15.0, -5.0), v2(-13.6, -5.0), v2(-13.6, -7.3), v2(-16.4, -7.3), v2(-16.4, -9.8), v2(-15.0, -9.8), v2(-15.0, -10.9)];
const LAMPS: [Vector2; 14] = [
    v2(-7.5, 2.75), v2(7.75, 0.75), v2(-1.0, 7.5), v2(-7.75, 11.25), v2(-16.25, 7.25), v2(6.75, 11.6), v2(11.1, 7.5),
    v2(5.5, -5.75), v2(10.5, -5.75), v2(16.0, -4.0), v2(-9.5, -11.75), v2(10.5, -11.75), v2(-11.5, -15.25), v2(14.5, -11.75),
];
const LIT: Color = Color::rgb(1.0, 0.15, 0.12);
const DARK: Color = Color::rgb(0.35, 0.08, 0.08);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Ride { Coaster = 1, Carousel, Ghost, Flume, Jam }
use Ride::*;
const RIDES: [Ride; 5] = [Coaster, Carousel, Ghost, Flume, Jam];
impl Ride {
    fn of(n: u8) -> Option<Ride> { RIDES.into_iter().find(|r| *r as u8 == n) }
    fn by_chance(p: f32) -> Ride { if p < 0.35 { Coaster } else if p < 0.55 { Carousel } else if p < 0.75 { Ghost } else if p < 0.9 { Flume } else { Jam } }
    fn lasts(self) -> f32 { BELL + [6.0, 10.0, 4.0, 6.0, 5.0][self as usize - 1] }
    fn at(self) -> Vector2 { let room = |r| place::map().center(r).unwrap_or(Vector2::ZERO); match self { Coaster => room(SystemTypes::Reactor), Carousel => DISC, Ghost => room(SystemTypes::Laboratory), Flume => BRIDGE.0, Jam => (TURNS[0].0 + TURNS[1].1) * 0.5 } }
}
static BELLS: Cue = Cue::stored(&maps::STORE, "sfx_ding");
static RUSH: Cue = Cue::stored(&maps::STORE, "sfx_rush");
static CLOCK: Cue = Cue::stored(&maps::STORE, "sfx_clock");
static SPLASH: Cue = Cue::stored(&maps::STORE, "sfx_splash");
static SLAM: Cue = Cue::stored(&maps::STORE, "sfx_slam");

/// What shuts a way: something that stops players, a bar, a lamp at each end.
struct Gate { stop: Gc<BoxCollider2D>, bar: Gc<SpriteRenderer>, lamps: Vec<Gc<SpriteRenderer>>, shut: Cell<bool>, barred: Cell<bool>, color: Cell<Color> }
impl Gate {
    fn new(holder: GameObject, (min, max): Area, look: Sprite, tint: Color, lamps: bool) -> Gate {
        let (mid, size) = ((min + max) * 0.5, max - min);
        let upright = size.y > size.x;
        let o = place::child(holder, "Atlas_ParkBlocker", place::SHIP);
        o.transform().set_position(mid.xy0());
        let stop = o.add::<BoxCollider2D>();
        stop.set_size(size);
        o.SetActive(false);
        let len = size.x.max(size.y);
        let bar = air::part(holder, "Atlas_Park_Bar", look, mid.xy0().with_z(place::depth(mid.y - 0.05)), v2(len, len * 0.14));
        bar.transform().set_localRotation(Quaternion::euler_z(if upright { 90.0 } else { 0.0 }));
        bar.set_color(tint);
        bar.gameObject().SetActive(false);
        let half = if upright { v2(0.0, size.y / 2.0 + 0.25) } else { v2(size.x / 2.0 + 0.25, 0.0) };
        let lamps = [mid - half, mid + half].into_iter().filter(|_| lamps).map(|p| Gc::new(air::part(holder, "Atlas_Park_Lamp", dot(), p.xy0().with_z(place::depth(p.y - 0.2)), Vector2::ONE * 0.34))).collect();
        Gate { stop: Gc::new(stop), bar: Gc::new(bar), lamps, shut: Cell::new(false), barred: Cell::new(false), color: Cell::new(Color::CLEAR) }
    }
    /// Where a bar comes down, nobody stays under it.
    fn set(&self, shut: bool, bar: bool, lamp: Color) {
        if self.shut.replace(shut) != shut {
            if bar { guard::clear(self.stop.get(), "park gate"); }
            self.stop.gameObject().SetActive(shut);
        }
        if self.barred.replace(bar) != bar { self.bar.gameObject().SetActive(bar); }
        if self.color.replace(lamp) != lamp { for l in &self.lamps { l.set_color(lamp); } }
    }
}
/// Something that drives along a way.
struct Car { r: Gc<SpriteRenderer>, way: &'static [Vector2], on: Cell<bool>, turn: Cell<f32> }
impl Car {
    fn new(holder: GameObject, name: &str, file: &str, way: &'static [Vector2]) -> Car {
        let r = air::part(holder, name, art::task(file, 100.0, v2(0.5, 0.5)), way[0].xy0(), Vector2::ZERO);
        r.gameObject().SetActive(false);
        Car { r: Gc::new(r), way, on: Cell::new(false), turn: Cell::new(0.0) }
    }
    /// `u` of the way, hidden before and after. Where it is.
    fn go(&self, u: f32) -> Option<Vector2> {
        let there = along(self.way, u);
        if self.on.replace(there.is_some()) != there.is_some() { self.r.gameObject().SetActive(there.is_some()); }
        let (p, dir) = there?;
        self.r.transform().set_position(p.xy0().with_z(place::depth(p.y - 0.4)));
        let a = dir.y.atan2(dir.x).to_degrees();
        if self.turn.replace(a) != a { self.r.transform().set_localRotation(Quaternion::euler_z(a)); }
        Some(p)
    }
}
struct Park {
    crossings: [Gate; 2], disc_gate: Gate, bridge: Gate, turns: [Gate; 2], train: Car, boat: Car, ghost: Car, disc: Gc<SpriteRenderer>, flash: Gc<SpriteRenderer>,
    people: Vec<[Gc<SpriteRenderer>; 2]>, lamps: Vec<(Gc<SpriteRenderer>, Gc<SpriteRenderer>)>, lamp: [Gc<Sprite>; 2], tunnel: Vec<Vector2>,
}
/// `ride`: which one, since when. `heard`: its second sound is over.
struct State { park: RefCell<Option<Park>>, ride: Cell<Option<(Ride, f32)>>, heard: Cell<bool>, next: Cell<f32>, flash: Cell<f32>, level: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { park: RefCell::new(None), ride: Cell::new(None), heard: Cell::new(false), next: Cell::new(-1.0), flash: Cell::new(0.0), level: Cell::new(1.0) });
static F: Feature = Feature::new("park", |d| d.key == "park", built, || { S.park.take(); S.ride.set(None); S.next.set(-1.0); S.flash.set(0.0); S.level.set(1.0); })
    .sees(|at| if S.park.borrow().as_ref().is_some_and(|p| inside(&p.tunnel, at)) { 0.35 } else { 1.0 });
static KIND: Kind = Kind {
    id: 2, on: |d| d.key == "park", spot: |_| v2(16.8, 3.2), icon: "task_button.png", scale: 0.45, own: false, critical: false,
    start: || F.live() && S.ride.get().is_none() && { host_starts(Coaster); sabotage::game_pause(30.0); true }, active: || F.live() && S.ride.get().is_some(), wait: || 0.0,
};
pub fn start() {
    place::add(&F);
    sabotage::add(&KIND);
    rpc::register(OP, |r, from| if F.live() && rpc::from_host(from) { match r.ReadByte() { PHOTO => { let n = r.ReadByte(); show(&(0..n).map(|_| r.ReadByte()).collect::<Vec<_>>()); } k => if let Some(k) = Ride::of(k) { begin(k); } } });
}

fn built() {
    for c in [&BELLS, &RUSH, &CLOCK, &SPLASH, &SLAM] { c.warm(); }
    let d = place::map();
    let holder = air::group("Atlas_Park", place::SHORT);
    let at = |p: Vector2, front: f32| p.xy0().with_z(place::depth(front));
    let gate = |a: Area, look: Sprite, tint: Color, lamps: bool| Gate::new(holder, a, look, tint, lamps);
    let lamp = ["task_park_lamppost.png", "task_park_lamppost_off.png"].map(|f| Gc::new(art::task(f, 160.0, v2(0.5, 0.3189))));
    let lamps = LAMPS.iter().filter(|_| lamp[0].alive()).map(|p| {
        let light = air::part(holder, "Atlas_Park_LampGlow", shine(), p.xy0().with_z(8.5), Vector2::ONE * 4.6);
        light.set_color(WARM);
        (Gc::new(air::part(holder, "Atlas_Park_Lamp", lamp[0].get(), at(*p, p.y), Vector2::ZERO)), Gc::new(light))
    }).collect();
    let disc = air::part(holder, "Atlas_Park_Carousel", disc(), at(DISC, DISC.y - 2.8), Vector2::ONE * 5.6);
    disc.set_color(Color::new(1.0, 0.92, 0.85, 0.35));
    disc.set_enabled(false);
    let tunnel = d.rooms.iter().find(|r| r.room == SystemTypes::Laboratory).map_or(Vec::new(), |r| r.area.clone());
    let mid = Ghost.at();
    let flash = air::part(holder, "Atlas_Park_GhostFlash", dot(), at(mid, mid.y - 7.0), Vector2::ONE * 14.0);
    flash.set_color(Color::CLEAR);
    air::part(holder, "Atlas_Park_RidePhoto", art::task("task_park_ridephoto.png", 100.0, v2(0.5, 0.5)), at(SCREEN, SCREEN.y - 0.8), v2(2.2, 1.32));
    let people = (0..8).map(|i| {
        let p = SCREEN + v2(-0.8 + (i % 4) as f32 * 0.53, if i < 4 { 0.22 } else { -0.36 });
        [("Figure", figure(), 0.81), ("Visor", visor(), 0.82)].map(|(n, s, front)| { let r = air::part(holder, &format!("Atlas_Park_Photo{n}_{i}"), s, at(p, SCREEN.y - front), v2(0.42, 0.483)); r.gameObject().SetActive(false); Gc::new(r) })
    }).collect();
    *S.park.borrow_mut() = Some(Park {
        crossings: CROSSINGS.map(|a| gate(a, stripes(), Color::WHITE, true)),
        disc_gate: gate(DISC_GATE, rope(), Color::rgb(1.0, 0.85, 0.3), false),
        bridge: gate(BRIDGE, rope(), Color::rgb(0.7, 0.9, 1.0), true),
        turns: TURNS.map(|a| gate(a, stripes(), Color::rgb(0.75, 0.75, 0.8), true)),
        train: Car::new(holder, "Atlas_Park_Train", "task_park_train.png", &TRACK),
        boat: Car::new(holder, "Atlas_Park_Boat", "task_park_boat.png", &CANAL),
        ghost: Car::new(holder, "Atlas_Park_GhostCar", "task_park_ghostcar.png", &TUNNEL),
        disc: Gc::new(disc), flash: Gc::new(flash), people, lamps, lamp, tunnel,
    });
    RUN.wake();
}

// ---------------------------------------------------------------------------------------------- the rides

every_frame! { HOST @4; while { F.live() && now::am_host() } {
    if frame::meeting() { return; }
    let t = engine::time();
    if S.next.get() < 0.0 { S.next.set(t + 20.0); }
    if S.ride.get().is_some() || t < S.next.get() { return; }
    if frame::critical() { S.next.set(t + 5.0); return; }
    host_starts(Ride::by_chance(Random::value()));
} }
fn host_starts(r: Ride) {
    begin(r);
    rpc::send(OP, |w| w.Write_Byte(r as u8));
    S.next.set(engine::time() + r.lasts() + air::any(22.0, 38.0));
}
fn begin(r: Ride) {
    if !F.live() { return; }
    info!("[Atlas/Park] {r:?}");
    S.ride.set(Some((r, engine::time())));
    S.heard.set(false);
    sound(if r == Ghost { &CREAK } else { &BELLS }, 0.45, r.at());
    RUN.wake();
}
fn sound(c: &'static Cue, v: f32, at: Vector2) { c.play(air::volume(at, v, v * 0.15, 35.0)); }
/// Seconds since the bell stopped, below zero while it still rings.
fn since(r: Ride) -> Option<f32> { S.ride.get().filter(|(k, _)| *k == r).map(|(_, t)| engine::time() - t - BELL) }
fn blink() -> bool { S.ride.get().is_some_and(|(_, t)| ((engine::time() - t) * 2.5).fract() < 0.5) }

every_frame! { RUN @8; while { F.live() } {
    let all = S.park.borrow();
    let Some(p) = all.as_ref() else { return };
    if S.flash.get() > 0.0 { stay(); S.flash.set((S.flash.get() - engine::delta_time() * 2.5).max(0.0)); p.flash.set_color(Color::WHITE.alpha(S.flash.get())); }
    if let Some((r, t)) = S.ride.get() { if engine::time() - t > r.lasts() { S.ride.set(None); } else { stay(); } }
    let once = |on: bool, c: &'static Cue, v: f32, at: Vector2| on && !S.heard.replace(true) && { sound(c, v, at); true };
    let gate = |shut: bool| (shut, shut, if shut { LIT } else { DARK });
    let shut = |g: &Gate, (shut, bar, lamp): (bool, bool, Color)| g.set(shut, bar, lamp);

    let train = since(Coaster).and_then(|t| { once(t >= 0.0, &RUSH, 0.55, Coaster.at()); p.train.go(t / 6.0) });
    for (g, a) in p.crossings.iter().zip(CROSSINGS) { shut(g, gate(train.is_some_and(|t| away(a, t) < 2.8))); }
    if train.is_none() { p.train.go(-1.0); }

    let turning = since(Carousel).filter(|t| *t >= 0.0);
    once(turning.is_some(), &CLOCK, 0.4, DISC);
    if p.disc_gate.shut.get() != turning.is_some() { p.disc.set_enabled(turning.is_some()); }
    shut(&p.disc_gate, gate(turning.is_some()));
    if let Some(t) = turning { p.disc.transform().set_localRotation(Quaternion::euler_z(t * -120.0)); }

    let tunnel = since(Ghost);
    p.ghost.go(tunnel.map_or(-1.0, |t| if t < 0.0 { t } else { (t / 3.0).min(1.0) }));
    if once(tunnel.is_some_and(|t| t >= 3.0), &THUD, 0.35, Ghost.at()) { photo(p); }

    let boat = since(Flume);
    p.boat.go(boat.map_or(-1.0, |t| if t < 0.0 { t } else { (t / 3.0).min(1.0) }));
    let up = boat.is_some_and(|t| t >= 2.0);
    once(up, &SPLASH, 0.5, BRIDGE.0);
    p.bridge.set(up, up, if up || (boat.is_some() && blink()) { LIT } else { DARK });

    once(since(Jam).is_some_and(|t| t >= 0.0), &SLAM, 0.35, Jam.at());
} }
// Whoever comes from the wrong side finds the turnstile shut
every_frame! { TURN @2; while { F.live() } {
    let all = S.park.borrow();
    let Some(p) = all.as_ref() else { return };
    let jam = since(Jam).is_some_and(|t| t >= 0.0);
    let me = frame::me().filter(|m| !m.dead).map(|m| m.at);
    for (i, (g, (min, max))) in p.turns.iter().zip(TURNS).enumerate() {
        let wrong = me.is_some_and(|m| if i == 0 { m.y > max.y } else { m.y < min.y });
        let near = me.is_some_and(|m| m.x > min.x - 3.0 && m.x < max.x + 3.0);
        g.set(jam || (wrong && near), jam, if jam { if blink() { LIT } else { Color::rgb(0.5, 0.1, 0.1) } } else if wrong { Color::rgb(0.8, 0.25, 0.2) } else { Color::rgb(0.25, 0.85, 0.35) });
    }
} }
/// Where one is after `u` of the way, and which way it goes there.
fn along(way: &[Vector2], u: f32) -> Option<(Vector2, Vector2)> {
    let legs = || way.windows(2).map(|w| (w[0], w[1] - w[0]));
    if !(0.0..=1.0).contains(&u) { return None; }
    let mut left = u * legs().map(|l| l.1.magnitude()).sum::<f32>();
    let last = way.len().checked_sub(2)?;
    for (i, (from, d)) in legs().enumerate() {
        let long = d.magnitude();
        if left <= long || i == last { return Some((from + d * (left / long).clamp(0.0, 1.0), d)); }
        left -= long;
    }
    None
}
fn away((min, max): Area, p: Vector2) -> f32 { (min.x - p.x).max(p.x - max.x).max(0.0).hypot((min.y - p.y).max(p.y - max.y).max(0.0)) }

// ---------------------------------------------------------------------------------------------- the picture

fn photo(p: &Park) {
    S.flash.set(if calm::on() { 0.3 } else { 0.85 });
    p.flash.set_color(Color::WHITE.alpha(S.flash.get()));
    if !now::am_host() { return; }
    let color = |who: PlayerControl| who.cosmetics().live().map_or(0, |c| c.ColorId()).clamp(0, 253) as u8;
    let l: Vec<u8> = frame::all().iter().filter(|q| !q.dead && !q.in_vent && inside(&p.tunnel, q.at) && q.who.Visible() && now::data(q.who).is_some_and(|d| !d.Disconnected()))
        .take(p.people.len()).map(|q| if park_fun::wearer() == Some(q.id) { MASCOT } else { color(q.who) }).collect();
    hang(p, &l);
    rpc::send(OP, |w| { w.Write_Byte(PHOTO); w.Write_Byte(l.len() as u8); for c in &l { w.Write_Byte(*c); } });
}
fn show(l: &[u8]) { if let Some(p) = &*S.park.borrow() { hang(p, l); } }
fn hang(p: &Park, l: &[u8]) {
    let colors = Palette::PlayerColors();
    for (i, [body, visor]) in p.people.iter().enumerate() {
        for r in [body, visor] { r.gameObject().SetActive(i < l.len()); }
        if let Some(c) = l.get(i) { body.set_color(if *c == MASCOT { Color::rgb(0.95, 0.9, 0.8) } else { colors.slice().get(*c as usize).copied().map_or(Color::rgb(0.5, 0.5, 0.5), Color::from) }); }
    }
    info!("[Atlas/Park] ghost train photo: {} rider(s)", l.len());
}

// ---------------------------------------------------------------------------------------------- the lamps

const WARM: Color = Color::new(1.0, 0.78, 0.48, 0.3);
// They go out with the light and flicker on the way
every_frame! { LIGHTS @8; while { F.live() } {
    let (old, to) = (S.level.get(), if frame::lights_out() { 0.0 } else { 1.0 });
    if old == to { return; }
    stay();
    let dt = engine::delta_time();
    let l = if old < to { (old + dt * 0.8).min(1.0) } else { (old - dt * 1.6).max(0.0) };
    S.level.set(l);
    let all = S.park.borrow();
    let Some(p) = all.as_ref() else { return };
    for (i, (post, light)) in p.lamps.iter().enumerate() {
        let f = if l > 0.0 && l < 1.0 { (l + (air::noise(i as f32 * 3.1, engine::time() * 9.0) - 0.5) * 0.8).clamp(0.0, 1.0) } else { l };
        light.set_color(WARM.alpha(0.3 * f));
        post.set_sprite(p.lamp[(f <= 0.5) as usize].get());
    }
} }

// ---------------------------------------------------------------------------------------------- drawings, all one unit wide

fn b(r: u8, g: u8, b: u8) -> Color { Color::rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0) }
const MID: Vector2 = v2(0.5, 0.5);
fn stripes() -> Sprite { air::drawn(60, 64, 10, MID, 64.0, |x, y| match y as i32 { 0 | 9 => b(20, 16, 24), y if (x as i32 + y) / 6 % 2 == 0 => b(220, 40, 44), _ => b(245, 242, 236) }) }
fn rope() -> Sprite { air::drawn(61, 64, 8, MID, 64.0, |x, y| match y as i32 { 0 | 7 => b(30, 22, 12), _ if x as i32 / 5 % 2 == 0 => b(236, 190, 60), _ => b(30, 30, 34) }) }
fn dot() -> Sprite { air::drawn(62, 32, 32, MID, 32.0, |x, y| match (x - 16.0).hypot(y - 16.0) { r if r > 15.5 => Color::CLEAR, r if r > 13.5 => b(20, 16, 24), _ => Color::WHITE }) }
/// The edge falls off softly to nothing.
pub fn shine() -> Sprite { air::drawn(63, 64, 64, MID, 64.0, |x, y| Color::WHITE.alpha((1.0 - (x - 32.0).hypot(y - 32.0) / 32.0).max(0.0).powi(2))) }
fn disc() -> Sprite {
    air::drawn(64, 96, 96, MID, 96.0, |x, y| {
        let (x, y) = (x - 48.0, y - 48.0);
        let even = ((y.atan2(x) + std::f32::consts::PI) / std::f32::consts::TAU * 12.0) as i32 % 2 == 0;
        match x.hypot(y) { r if r > 47.5 => Color::CLEAR, r if r > 45.0 => b(20, 16, 24), r if r < 8.0 || (r > 40.0 && even) => b(250, 214, 90), r if r > 40.0 => b(200, 60, 120), _ if even => b(230, 90, 150), _ => b(250, 236, 220) }
    })
}
fn figure() -> Sprite {
    air::drawn(65, 20, 24, MID, 20.0, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let body = (4..=15).contains(&x) && (3..=19).contains(&y) && !(y > 16 && !(6..=13).contains(&x)) && !(y < 6 && x > 8 && x < 11);
        if body || ((1..=4).contains(&x) && (7..=15).contains(&y)) { Color::WHITE } else { Color::CLEAR }
    })
}
fn visor() -> Sprite { air::drawn(66, 20, 24, MID, 20.0, |x, y| if (9.0..17.0).contains(&x) && (12.0..17.0).contains(&y) { b(150, 210, 230) } else { Color::CLEAR }) }

il2::on_test! {
    // `do tormods park coaster|carousel|ghost|flume|jam`: the host starts it at once; `guest`: somebody sits in the ghost train
    "park" => |a| {
        if let Some(r) = RIDES.into_iter().find(|r| format!("{r:?}").eq_ignore_ascii_case(a.first().copied().unwrap_or(""))) { host_starts(r); }
        if a.first() == Some(&"guest") { if let Some(p) = frame::all().iter().find(|p| !p.me && !p.dead) { p.who.NetTransform().SnapTo(v2(-15.2, -7.0)); } }
        let all = S.park.borrow();
        let Some(p) = all.as_ref() else { return "no park".into() };
        let shut = |g: &Gate| if g.shut.get() { "shut" } else { "open" };
        format!("park {:?}, crossings {} {}, carousel {}, bridge {}, in {}, out {}, lamps {:.1}", S.ride.get().map(|r| r.0), shut(&p.crossings[0]), shut(&p.crossings[1]), shut(&p.disc_gate), shut(&p.bridge), shut(&p.turns[0]), shut(&p.turns[1]), S.level.get())
    };
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_train_goes_around() {
        assert_eq!(along(&TRACK, 0.0), Some((TRACK[0], v2(-16.5, 0.0))));
        let (at, dir) = along(&TRACK, 1.0).unwrap();
        assert!((at - TRACK[4]).magnitude() < 0.01 && dir.y < 0.0);
        assert_eq!(along(&TRACK, 1.001), None);
        assert_eq!(along(&TRACK, -0.1), None);
        assert!((along(&CANAL, 0.5).unwrap().0 - v2(15.5, -8.0)).magnitude() < 0.001);
    }
    #[test]
    fn how_far_from_the_crossing() {
        assert_eq!(away(CROSSINGS[1], v2(12.0, 8.0)), 0.0);
        assert!((away(CROSSINGS[1], v2(16.7, 12.5)) - 5.0).abs() < 0.001);
        // a train of 3.6 m has left the crossing when it opens
        let shut: Vec<f32> = (0..=600).map(|i| i as f32 / 600.0).filter(|u| away(CROSSINGS[1], along(&TRACK, *u).unwrap().0) < 2.8).collect();
        assert!(shut.len() > 30 && shut[0] < 0.2);
    }
    #[test]
    fn every_ride_has_its_share() { assert_eq!([0.0, 0.4, 0.6, 0.8, 0.95].map(Ride::by_chance), RIDES); assert_eq!((Ride::of(5), Ride::of(9), Flume.lasts()), (Some(Jam), None, 8.0)); }
}
