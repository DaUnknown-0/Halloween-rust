//! Park, for fun: strike the bell, wear the costume of the mascot, ride the Ferris wheel and look far over the park.
use crate::between::riding;
use crate::{air, park};
use atlas_base::{figure, prelude::*, props, view};
use figure::smooth;
use std::collections::{BTreeMap, BTreeSet};
use uses::Spot;

const OP: u8 = 13;
const BELL_ASK: u8 = 0;
const BELL: u8 = 1;
/// With 1 to put it on, 0 to take it off.
const SUIT_ASK: u8 = 2;
const SUIT: u8 = 3;
const WHEEL_ASK: u8 = 4;
const WHEEL: u8 = 5;
const NOBODY: u8 = 255;
const REACH: f32 = 1.3;

const TOWER: Vector2 = v2(-19.5, 11.1);
const TOWER_USE: Vector2 = v2(-18.5, 11.3);
const RISE: f32 = 0.45;
const HOLD: f32 = 0.35;
const FALL: f32 = 0.7;
/// The puck below and at the bell.
const PUCK: (f32, f32) = (0.68, 2.66);
const RACK: Vector2 = v2(-13.2, -14.4);
const RACK_USE: Vector2 = v2(-14.3, -14.4);
const HUB: Vector2 = v2(-0.5, 16.61);
const RADIUS: f32 = 3.0;
const BOARD: Vector2 = v2(0.4, 9.2);
/// Seconds to get in, to go around and to get out.
const IN: f32 = 1.0;
const ROUND: f32 = 16.0;
const OUT: f32 = 1.0;
/// How far below its hook one sits in a gondola.
const SEAT: f32 = 0.72;
static DING: Cue = Cue::stored(&maps::STORE, "sfx_ding");
pub static THUD: Cue = Cue::stored(&maps::STORE, "sfx_thud");
pub static POP: Cue = Cue::stored(&maps::STORE, "sfx_pop");
pub static CREAK: Cue = Cue::stored(&maps::STORE, "sfx_creak");

struct Tower { puck: Gc<SpriteRenderer>, light: Gc<SpriteRenderer> }
struct Wheel { ring: Gc<SpriteRenderer>, cars: Vec<Car>, stand: Gc<SpriteRenderer>, z: f32, alpha: Cell<f32>, by: Cell<f32> }
/// A gondola, its front hangs on its back.
struct Car { back: Gc<SpriteRenderer>, front: Gc<SpriteRenderer>, t: Gc<Transform>, z: Cell<f32> }
struct Spots { bell: Spot, suit: Spot, off: Spot, wheel: Spot }
/// The mascot instead of a player: whose, what of him is hidden for it, his name.
struct Mascot { of: u8, r: Gc<SpriteRenderer>, hidden: Vec<Gc<SpriteRenderer>>, name: Gc<GameObject>, look: f32, x: f32, stands: (f32, Vector2), step: bool }
struct State {
    tower: RefCell<Option<Tower>>, wheel: RefCell<Option<Wheel>>, spots: RefCell<Option<Spots>>, rack: Held<SpriteRenderer>, steps: [Held<Sprite>; 2], rack_alpha: Cell<f32>,
    struck: Cell<f32>, rung: Cell<bool>, bell_free: Cell<f32>, ping: Cell<f32>, pin: Held<SpriteRenderer>,
    wearer: Cell<Option<u8>>, worn: RefCell<BTreeSet<u8>>, rack_free: Cell<f32>, mascot: RefCell<Option<Mascot>>,
    rider: Cell<Option<u8>>, since: Cell<f32>, height: Cell<f32>, mine: Cell<bool>, again: RefCell<BTreeMap<u8, f32>>,
}
static S: MainCell<State> = MainCell::new(State {
    tower: RefCell::new(None), wheel: RefCell::new(None), spots: RefCell::new(None), rack: Held::new(SpriteRenderer::NULL), steps: [const { Held::new(Sprite::NULL) }; 2], rack_alpha: Cell::new(1.0),
    struck: Cell::new(-10.0), rung: Cell::new(true), bell_free: Cell::new(0.0), ping: Cell::new(0.0), pin: Held::new(SpriteRenderer::NULL),
    wearer: Cell::new(None), worn: RefCell::new(BTreeSet::new()), rack_free: Cell::new(0.0), mascot: RefCell::new(None),
    rider: Cell::new(None), since: Cell::new(0.0), height: Cell::new(0.0), mine: Cell::new(false), again: RefCell::new(BTreeMap::new()),
});
static F: Feature = Feature::new("park fun", |d| d.key == "park", built, || {
    undress();
    get_out();
    S.tower.take();
    S.wheel.take();
    S.spots.take();
    S.rack.set(SpriteRenderer::NULL);
    S.rack_alpha.set(1.0);
    S.struck.set(-10.0);
    S.rung.set(true);
    for c in [&S.bell_free, &S.rack_free, &S.ping] { c.set(0.0); }
    if S.pin.get().alive() { UObject::Destroy(S.pin.get().gameObject()); }
    S.pin.set(SpriteRenderer::NULL);
    S.wearer.set(None);
    S.worn.borrow_mut().clear();
    S.again.borrow_mut().clear();
}).sees(|_| air::lerp(1.0, 3.0, S.height.get()));
pub fn start() {
    place::add(&F);
    rpc::register(OP, |r, from| match r.ReadByte() {
        k @ (BELL_ASK | SUIT_ASK | WHEEL_ASK) if rpc::to_host() => asked(from, k, r.ReadByte()),
        k @ (BELL | SUIT | WHEEL) if rpc::from_host(from) && F.live() => done(k, r.ReadByte()),
        _ => (),
    });
}
/// Who wears the costume of the mascot.
pub fn wearer() -> Option<u8> { S.wearer.get() }

fn built() {
    for c in [&DING, &THUD, &POP, &CREAK] { c.warm(); }
    let holder = air::group("Atlas_ParkFun", place::SHORT);
    let part = |name: &str, s: Sprite, at: Vector2, z: f32| air::part(holder, &format!("Atlas_Fun_{name}"), s, at.xy0().with_z(z), Vector2::ZERO);
    let task = |f: &str, pivot: f32| art::task(f, 100.0, v2(0.5, pivot));
    let block = |name: &str, min: Vector2, max: Vector2| { let o = place::child(holder, name, place::SHIP); o.transform().set_position(((min + max) * 0.5).xy0()); o.add::<BoxCollider2D>().set_size(max - min); };

    let z = place::depth(11.75);
    part("Lukas", task("task_park_lukas.png", 22.0 / 340.0), TOWER, z);
    let puck = part("LukasPuck", task("task_park_lukas_puck.png", 0.5), TOWER + v2(0.0, PUCK.0), z - 0.00002);
    let light = part("LukasGlow", park::shine(), TOWER + v2(0.0, PUCK.1 + 0.2), z - 0.00003);
    light.set_color(Color::CLEAR);
    block("Atlas_Fun_LukasBlock", v2(-19.95, 11.1), v2(-19.05, 11.75));
    *S.tower.borrow_mut() = Some(Tower { puck: Gc::new(puck), light: Gc::new(light) });

    for (i, s) in S.steps.iter().enumerate() { s.set(task(&format!("task_park_mascot_{i}.png"), 6.0 / 140.0)); }
    let rack = part("CostumeRack", S.steps[0].get(), RACK, place::depth(RACK.y + 0.2));
    rack.transform().set_localScale(v3(0.9, 0.9, 1.0));
    S.rack.set(rack);
    block("Atlas_Fun_RackBlock", RACK + v2(-0.45, -0.05), RACK + v2(0.45, 0.45));

    let stand = props::of_kind("riesenrad").first().map_or(SpriteRenderer::NULL, |p| p.1);
    let z = if stand.alive() { stand.transform().position().z } else { place::depth(HUB.y - 6.0) };
    let ring = part("WheelRing", task("task_park_wheel_ring.png", 0.5), HUB, z - 0.00002);
    let cars = (0..8).map(|k| {
        let car = |n: &str, z: f32| part(&format!("Gondola{n}_{k}"), task(&format!("task_park_gondola{n}_{}.png", k % 3), 0.94), hook(k, 0.0), z);
        let (back, front) = (car("", z - 0.00003), car("_front", z - 0.00004));
        front.transform().SetParent_Transform_Boolean(back.transform(), true);
        Car { back: Gc::new(back), front: Gc::new(front), t: Gc::new(back.transform()), z: Cell::new(z - 0.00004) }
    }).collect();
    *S.wheel.borrow_mut() = Some(Wheel { ring: Gc::new(ring), cars, stand: Gc::new(stand), z, alpha: Cell::new(1.0), by: Cell::new(0.0) });

    *S.spots.borrow_mut() = Some(Spots {
        bell: uses::spot(TOWER_USE, REACH, "STRIKE", "task_btn_lukas.png", || ask(BELL_ASK, 0)),
        // wherever he is
        off: uses::spot(RACK, 1000.0, "TAKE OFF", "task_btn_costume.png", || ask(SUIT_ASK, 0)),
        suit: uses::spot(RACK_USE, REACH, "COSTUME", "task_btn_costume.png", || ask(SUIT_ASK, 1)),
        wheel: uses::spot(BOARD, REACH, "RIDE", "task_btn_wheel.png", || ask(WHEEL_ASK, 0)),
    });
}

// ---------------------------------------------------------------------------------------------- who may do what

fn ask(k: u8, arg: u8) { if now::am_host() { if let Some(me) = now::me() { asked(me, k, arg); } } else { rpc::send(OP, |w| { w.Write_Byte(k); w.Write_Byte(arg); }); } }
/// Host.
fn asked(who: PlayerControl, k: u8, arg: u8) {
    if !F.live() || !who.alive() { return; }
    let (id, t) = (who.PlayerId(), engine::time());
    if k == SUIT_ASK && arg != 1 { if S.wearer.get() == Some(id) { tell(SUIT, NOBODY); } return; }
    if S.rider.get() == Some(id) || riding(id) || now::meeting_or_exile() || now::data(who).is_none_or(|d| d.IsDead() || d.Disconnected()) { return; }
    let may = match k {
        BELL_ASK => t >= S.bell_free.get() && uses::host_near(who, TOWER_USE, REACH),
        SUIT_ASK => S.wearer.get().is_none() && !S.worn.borrow().contains(&id) && t >= S.rack_free.get() && uses::host_near(who, RACK_USE, REACH),
        _ => S.rider.get().is_none() && !frame::critical() && !who.inVent() && (who.GetTruePosition() - BOARD).magnitude() <= 2.5 && t >= pause(id),
    };
    if may { tell(k + 1, id); }
}
fn tell(k: u8, id: u8) { done(k, id); rpc::send(OP, |w| { w.Write_Byte(k); w.Write_Byte(id); w.Write_Byte(0); }); }
fn done(k: u8, id: u8) {
    info!("[Atlas/ParkFun] {} {id}", ["", "bell", "", "costume", "", "wheel"][k as usize]);
    let t = engine::time();
    match k {
        BELL => { S.struck.set(t); S.rung.set(false); S.bell_free.set(t + 25.0); THUD.play(air::volume(TOWER, 0.5, 0.05, 12.0)); STRIKE.wake(); }
        SUIT => dress((id != NOBODY).then_some(id)),
        _ => get_in(id),
    }
}
fn pause(id: u8) -> f32 { S.again.borrow().get(&id).copied().unwrap_or(0.0) }

// What the button says, and what the host takes back
every_frame! { TICK @4; while { F.live() } {
    if frame::meeting() { S.worn.borrow_mut().clear(); return dress(None); }
    let all = S.spots.borrow();
    let (Some(l), Some(me)) = (all.as_ref(), frame::me()) else { return };
    let (t, id, on) = (engine::time(), me.who.PlayerId(), S.wearer.get());
    let wait = |s: &Spot, until: f32, word: &str| { s.ready(t >= until); if t < until { s.label(&format!("WAIT {}", (until - t).ceil())); } else { s.label(word); } };
    wait(&l.bell, S.bell_free.get(), "STRIKE");
    l.off.on(on == Some(id));
    l.suit.on(on.is_none());
    if S.worn.borrow().contains(&id) { l.suit.ready(false); l.suit.label("WORN"); } else { wait(&l.suit, S.rack_free.get(), "COSTUME"); }
    l.wheel.on(S.rider.get().is_none());
    wait(&l.wheel, pause(id), "RIDE");
    drop(all);
    if on.is_some_and(|w| now::am_host() && now::player(w).and_then(now::data).is_none_or(|d| d.IsDead() || d.Disconnected())) { tell(SUIT, NOBODY); }
    let a = if on.is_some() { 0.0 } else if t < S.rack_free.get() { 0.55 } else { 1.0 };
    if S.rack_alpha.replace(a) != a && S.rack.get().alive() { S.rack.get().set_color(Color::WHITE.alpha(a)); }
    // who stands behind the wheel sees through all of it
    if let Some(w) = S.wheel.borrow().as_ref().filter(|w| w.stand.alive() && air::on_screen(HUB, 4.0)) {
        let a = w.stand.color().a;
        if (a - w.alpha.get()).abs() >= 0.002 { w.alpha.set(a); let c = Color::WHITE.alpha(a); w.ring.set_color(c); for x in w.cars.iter() { x.back.set_color(c); x.front.set_color(c); } }
    }
} }

// ---------------------------------------------------------------------------------------------- the bell

every_frame! { STRIKE @8; while { F.live() } {
    let t = engine::time() - S.struck.get();
    if t < RISE + 1.3 { stay(); }
    if t >= RISE && !S.rung.replace(true) { DING.play(air::volume(TOWER, 0.9, 0.35, 35.0)); S.ping.set(engine::time() + 4.0); PING.wake(); }
    let all = S.tower.borrow();
    let Some(w) = all.as_ref() else { return };
    w.puck.transform().set_position(v3(TOWER.x, TOWER.y + air::lerp(PUCK.0, PUCK.1, puck(t)), w.puck.transform().position().z));
    let l = if t >= RISE { (1.0 - (t - RISE) / 1.2).max(0.0) } else { 0.0 };
    w.light.set_color(Color::new(1.0, 0.85, 0.45, 0.8 * l));
} }
fn puck(t: f32) -> f32 {
    let (up, down) = ((1.0 - t / RISE).max(0.0), ((t - RISE - HOLD) / FALL).clamp(0.0, 1.0));
    1.0 - up * up - down * down
}
// Everybody who has the map open sees where it rang
every_frame! { PING @8; while { F.live() } {
    let (t, map, pin) = (engine::time(), MapBehaviour::Instance(), S.pin.get());
    let here = if map.alive() && map.IsOpen() { map.HerePoint() } else { SpriteRenderer::NULL };
    let on = t < S.ping.get() && here.alive();
    if t < S.ping.get() { stay(); }
    if !on { if pin.alive() { pin.set_enabled(false); } return; }
    let space = here.transform().parent();
    let pin = if pin.alive() && pin.transform().parent().same(space) { pin } else {
        let r = place::child(space.gameObject(), "Atlas_FunPing", here.gameObject().layer()).add::<SpriteRenderer>();
        r.set_sprite(air::drawn(67, 48, 48, v2(0.5, 0.5), 100.0, |x, y| if (17.0..=23.5).contains(&(x - 24.0).hypot(y - 24.0)) { Color::WHITE } else { Color::CLEAR }));
        r.set_sharedMaterial(here.sharedMaterial());
        r.set_sortingLayerID(here.sortingLayerID());
        r.set_sortingOrder(here.sortingOrder() + 1);
        S.pin.set(r);
        r
    };
    let k = (t * 1.6).fract();
    pin.set_enabled(true);
    pin.transform().set_localPosition((TOWER * (1.0 / ShipStatus::Instance().live().map_or(1.0, |s| s.MapScale()))).xy0().with_z(here.transform().localPosition().z - 0.01));
    pin.transform().set_localScale(Vector3::ONE * (0.7 + k * 1.1));
    pin.set_color(Color::new(1.0, 0.82, 0.3, 1.0 - k));
} }

// ---------------------------------------------------------------------------------------------- the costume

fn dress(id: Option<u8>) {
    if S.wearer.get() == id { return; }
    if S.wearer.get().is_some() { S.rack_free.set(engine::time() + 10.0); }
    POP.play(0.3);
    undress();
    S.wearer.set(id);
    if let Some(id) = id { S.worn.borrow_mut().insert(id); SHOW.wake(); }
}
fn undress() {
    let Some(m) = S.mascot.take() else { return };
    for r in m.hidden.iter().filter(|r| r.alive()) { r.set_forceRenderingOff(false); }
    if m.name.alive() { m.name.SetActive(true); }
    if m.r.alive() { UObject::Destroy(m.r.gameObject()); }
}
// After the ride: then his size and his seat are the ones of this frame
late_frame! { SHOW @8; while { F.live() } {
    let Some(id) = S.wearer.get() else { return };
    stay();
    let Some(p) = now::player(id).filter(|p| !now::dead(*p) && !frame::meeting()) else { return undress() };
    let mut all = S.mascot.borrow_mut();
    let new = !all.as_ref().is_some_and(|m| m.of == id && m.r.alive());
    let (t, body) = (engine::time(), p.transform());
    let x = body.position().x;
    let m = all.get_or_insert_with(|| {
        let r = place::child(p.gameObject(), "Atlas_Mascot", p.gameObject().layer()).add::<SpriteRenderer>();
        r.set_sprite(S.steps[0].get());
        place::mask(r);
        Mascot { of: id, r: Gc::new(r), hidden: Vec::new(), name: Gc::new(body.Find(Str::new("Names")).live().map_or(GameObject::NULL, |n| n.gameObject())), look: 0.0, x, stands: (0.0, Vector2::ZERO), step: false }
    });
    // what he puts on meanwhile is hidden too
    if new || t >= m.look {
        m.look = t + 0.5;
        for part in ["BodyForms", "Cosmetics"] {
            let Some(o) = body.Find(Str::new(part)).live() else { continue };
            for r in o.gameObject().all_in_children::<SpriteRenderer>(true).iter().filter(|r| r.alive() && !r.forceRenderingOff()) { r.set_forceRenderingOff(true); m.hidden.push(Gc::new(r)); }
        }
    }
    if m.name.alive() && m.name.activeSelf() { m.name.SetActive(false); }
    let (scale, dt, sprite) = (body.lossyScale().x.max(0.05), engine::delta_time(), m.r.get());
    // he takes it along into a seat
    let (up, size) = figure::shown(id);
    if m.stands != (scale, up) {
        m.stands = (scale, up);
        let k = 0.95 * size / (S.steps[0].get().bounds().extents.x * 2.0 * scale);
        sprite.transform().set_localScale(v3(k, k, 1.0));
        // in a seat behind the front of the gondola
        sprite.transform().set_localPosition(v3(up.x, up.y - place::feet() * size / scale, if up == Vector2::ZERO { -0.001 } else { -0.0002 }));
    }
    let v = if dt > 0.0 { (x - std::mem::replace(&mut m.x, x)) / dt } else { 0.0 };
    if v.abs() > 0.2 && sprite.flipX() != (v < 0.0) { sprite.set_flipX(v < 0.0); }
    let walks = v.abs() > 0.2 || p.MyPhysics().live().and_then(|m| m.body().live()).is_some_and(|b| b.velocity().sqr_magnitude() > 0.05);
    let step = walks && (t * 6.0).fract() < 0.5;
    if std::mem::replace(&mut m.step, step) != step { sprite.set_sprite(S.steps[step as usize].get()); }
    let on = p.Visible() && !p.inVent();
    if sprite.enabled() != on { sprite.set_enabled(on); }
} }

// ---------------------------------------------------------------------------------------------- the wheel

/// Where gondola `k` hangs after `turn` degrees. The first one stands below at the start.
fn hook(k: usize, turn: f32) -> Vector2 { let a = (270.0 + k as f32 * 45.0 - turn).to_radians(); HUB + v2(a.cos(), a.sin()) * RADIUS }
fn turn(w: &Wheel, by: f32) {
    if w.by.replace(by) == by { return; }
    w.ring.transform().set_localRotation(Quaternion::euler_z(-by));
    // their group stands at zero
    for (k, c) in w.cars.iter().enumerate() { c.t.set_localPosition(hook(k, by).xy0().with_z(w.z - 0.00003)); }
}
/// How far he is in his seat `t` seconds after the start: 0 on the ground, 1 in it.
fn seated(t: f32) -> f32 { smooth((t / IN).clamp(0.0, 1.0)) * (1.0 - smooth(((t - IN - ROUND) / OUT).clamp(0.0, 1.0))) }
fn get_in(id: u8) {
    get_out();
    let t = engine::time();
    S.rider.set(Some(id));
    S.since.set(t);
    S.again.borrow_mut().insert(id, t + IN + ROUND + OUT + 45.0);
    if let Some(me) = now::me().filter(|m| m.PlayerId() == id) {
        S.mine.set(true);
        me.NetTransform().RpcSnapTo(BOARD + v2(0.0, place::feet()));
        figure::stop(me);
    }
    CREAK.play(air::volume(BOARD, 0.4, 0.05, 15.0));
    RIDE.wake();
}
fn get_out() {
    let Some(id) = S.rider.take() else { return };
    if let Some(p) = now::player(id) { figure::pose(p, Vector2::ZERO, 1.0, 0.0); figure::solid(p, true); }
    if S.mine.replace(false) {
        S.height.set(0.0);
        view::restore();
        if let Some(me) = now::me().filter(|_| !now::meeting()) { me.set_moveable(true); }
    }
    if let Some(w) = S.wheel.borrow().as_ref().filter(|w| w.ring.alive()) { turn(w, 0.0); front(w, w.z - 0.00004); }
}
/// The front of the lowest gondola: before the wheel, or before the one who sits in it.
fn front(w: &Wheel, z: f32) { if let Some(c) = w.cars.first() { if c.z.replace(z) != z { let t = c.front.transform(); t.set_position(t.position().with_z(z)); } } }
every_frame! { RIDE @8; while { F.live() } {
    let Some(id) = S.rider.get() else { return };
    stay();
    let t = engine::time() - S.since.get();
    let Some(p) = now::player(id).filter(|p| t <= IN + ROUND + OUT && !frame::critical() && !figure::must_leave(*p)) else { return get_out() };
    let all = S.wheel.borrow();
    let Some(w) = all.as_ref() else { return };
    let by = 360.0 * smooth(((t - IN) / ROUND).clamp(0.0, 1.0));
    if S.mine.get() || air::on_screen(HUB, 5.0) || t > IN + ROUND { turn(w, by); }
    let (k, at) = (seated(t), p.transform().position());
    let (size, seat) = (air::lerp(1.0, 0.55, k), hook(0, by) - v2(0.0, SEAT));
    let feet = at.xy() - v2(0.0, place::feet() * size);
    figure::pose(p, (seat - feet) * k, size, 0.75);
    figure::solid(p, false);
    FRONT.wake();
    if !S.mine.get() { return; }
    if p.moveable() { p.set_moveable(false); }
    figure::stop(p);
    let high = ((seat.y - (HUB.y - RADIUS - SEAT)) / (2.0 * RADIUS)).clamp(0.0, 1.0) * k;
    S.height.set(high);
    view::zoom(6.0, high);
    view::offset((seat - at.xy()) * (k * 0.55));
} }

// How near to the camera a player is, is only settled at the end of the frame
late_frame! { FRONT @8; while { F.live() } {
    let Some(p) = S.rider.get().and_then(now::player) else { return };
    stay();
    let all = S.wheel.borrow();
    if let Some(w) = all.as_ref() { front(w, if seated(engine::time() - S.since.get()) > 0.5 { p.transform().position().z - 0.0005 } else { w.z - 0.00004 }); }
} }

il2::on_test! {
    // `do tormods fun bell|suit|off|wheel|other suit|other wheel|state`: puts the player there and asks the host. `top` skips to the highest place
    "fun" => |a| {
        let (other, a) = if a.first() == Some(&"other") { (true, &a[1..]) } else { (false, &a[..]) };
        let who = if other { frame::all().iter().find(|p| !p.me && !p.dead).map(|p| p.who) } else { now::me() };
        let go = |at: Vector2, k: u8, arg: u8| if let Some(p) = who { let at = at + v2(0.0, place::feet()); if other { p.NetTransform().SnapTo(at); } else { p.NetTransform().RpcSnapTo(at); } if other { asked(p, k, arg); } else { ask(k, arg); } };
        match a.first().copied().unwrap_or("") {
            "bell" => go(TOWER_USE, BELL_ASK, 0),
            "suit" => go(RACK_USE, SUIT_ASK, 1),
            "off" => ask(SUIT_ASK, 0),
            "wheel" => go(BOARD, WHEEL_ASK, 0),
            "top" => S.since.set(S.since.get() - (IN + ROUND / 2.0 - (engine::time() - S.since.get()))),
            _ => (),
        }
        let deep = |t: Option<Transform>| t.filter(|t| t.alive()).map_or(9.0, |t| t.position().z);
        let depth = [deep(S.rider.get().and_then(now::player).map(|p| p.transform())), deep(S.mascot.borrow().as_ref().map(|m| m.r.transform())), deep(S.wheel.borrow().as_ref().and_then(|w| w.cars.first().map(|c| c.front.transform())))];
        format!("wearer {:?}, rider {:?}, high {:.2}, bell in {:.1}, depth of rider, mascot, gondola {depth:.5?}", S.wearer.get(), S.rider.get(), S.height.get(), (S.bell_free.get() - engine::time()).max(0.0))
    };
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn up_and_down() {
        assert_eq!((puck(0.0), puck(RISE), puck(RISE + HOLD), puck(9.0)), (0.0, 1.0, 1.0, 0.0));
        assert!((hook(0, 0.0) - v2(HUB.x, HUB.y - RADIUS)).magnitude() < 0.001 && (hook(0, 180.0) - v2(HUB.x, HUB.y + RADIUS)).magnitude() < 0.001);
        assert_eq!([0.0, IN, 9.0, IN + ROUND, IN + ROUND + OUT].map(seated), [0.0, 1.0, 1.0, 1.0, 0.0]);
    }
}
