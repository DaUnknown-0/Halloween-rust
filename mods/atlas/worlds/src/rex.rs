//! Museum: an impostor wakes the rex. Somebody has to wind the music box and somebody has to hold the starlight until he sleeps again, or the impostors win.
//! His roars wake him up a little. The two games know him through `atlas_base::rex`.
use crate::air;
use alarm::{Alarm, Hint, Station};
use atlas_base::{map::inside, prelude::*, props};
use rex::Rex;
use sabotage::Kind;
use std::collections::BTreeMap;

const OP: u8 = 11;
const START: u8 = 0;
const STATE: u8 = 1;
const ROAR: u8 = 2;
const END: u8 = 3;
const INPUT: u8 = 4;
const SLEPT: u8 = 0;
const MEETING: u8 = 1;
const LOST: u8 = 2;
/// Before each roar he lifts his head.
const WARN: f32 = 1.6;
const REACH: f32 = 1.9;
const NECK: Vector2 = v2(-3.275, 6.787);
const JAW: Vector2 = v2(-3.475, 6.412);
const EYE: Vector2 = v2(-4.1, 7.145);
const AT: [Vector2; 2] = [v2(1.6, 2.2), v2(-10.4, -3.6)];
static VOICE: Cue = Cue::stored(&maps::STORE, "sfx_roar");
static ALARM: Alarm = Alarm::new("rex", "Rex Awake");
struct Rig { head: Gc<Transform>, jaw: Gc<Transform>, eye: Gc<SpriteRenderer>, eye_t: Gc<Transform> }
/// How his head moves: how awake he looks, how long he still roars.
#[derive(Clone, Copy)]
struct Pose { awake: f32, roars: f32, head: f32, jaw: f32 }
struct Host { ready: Cell<f32>, busy: Cell<bool>, roar: Cell<f32>, warned: Cell<bool>, send: Cell<f32>, there: RefCell<BTreeMap<u8, u8>> }
struct State { rig: RefCell<Option<Rig>>, pose: Cell<Pose>, shake: Cell<f32>, roar: Cell<f32>, told: [Cell<bool>; 2], again: Cell<f32>, tune: Cell<f32>, stations: RefCell<Vec<Station>>, host: Host }
const STILL: Pose = Pose { awake: 0.0, roars: 0.0, head: 0.0, jaw: 0.0 };
static S: MainCell<State> = MainCell::new(State {
    rig: RefCell::new(None), pose: Cell::new(STILL), shake: Cell::new(0.0), roar: Cell::new(-1.0), told: [const { Cell::new(false) }; 2], again: Cell::new(0.0), tune: Cell::new(0.0), stations: RefCell::new(Vec::new()),
    host: Host { ready: Cell::new(0.0), busy: Cell::new(false), roar: Cell::new(0.0), warned: Cell::new(false), send: Cell::new(0.0), there: RefCell::new(BTreeMap::new()) },
});
static F: Feature = Feature::new("rex", |d| d.key == "museum", built, || {
    ALARM.end();
    rex::reset();
    S.rig.take();
    S.stations.borrow_mut().clear();
    S.pose.set(STILL);
    shake(0.0);
    S.host.ready.set(0.0);
    S.host.busy.set(false);
});
static KIND: Kind = Kind { id: 3, on: |d| d.key == "museum", spot: |_| v2(-1.2, 6.0), icon: "task_museum_dino.png", scale: 0.2, own: false, critical: true, start: wake, active: || rex::now().awake, wait: || S.host.ready.get() - engine::time() };
pub fn start() {
    place::add(&F);
    sabotage::add(&KIND);
    rpc::register(OP, |r, from| match r.ReadByte() {
        INPUT if rpc::to_host() => asked(from, r.ReadByte(), r.ReadBoolean()),
        k if F.live() && rpc::from_host(from) => match k {
            START => begin(),
            STATE => { let (sleep, left, f) = (r.ReadByte() as f32, r.ReadUInt16() as f32 / 10.0, r.ReadByte()); rex::set(Rex { sleep, left, music: f & 1 != 0, light: f & 2 != 0, ..rex::now() }); }
            ROAR => S.roar.set(engine::time() + WARN),
            END => end(r.ReadByte()),
            _ => (),
        },
        _ => (),
    });
}
fn tell(sub: u8, w: impl FnOnce(MessageWriter)) { rpc::send(OP, |m| { m.Write_Byte(sub); w(m); }) }

// ---------------------------------------------------------------------------------------------- the host

// Beside the common pause he has one of his own: a minute since the last sabotage of any kind began or ended.
every_frame! { PAUSE @16; while { F.live() && now::am_host() } {
    let busy = rex::now().awake || sabotage::system::<SabotageSystemType>(SystemTypes::Sabotage).is_some_and(|s| s.AnyActive());
    if S.host.busy.replace(busy) == busy { return; }
    S.host.ready.set(engine::time() + 60.0);
    sabotage::tell();
} }
fn wake() -> bool {
    if !F.live() || rex::now().awake || S.host.busy.get() || engine::time() < S.host.ready.get() { return false; }
    let h = &S.host;
    h.there.borrow_mut().clear();
    h.roar.set(engine::time() + air::any(5.5, 7.0));
    h.warned.set(false);
    h.send.set(0.0);
    begin();
    tell(START, |_| ());
    true
}
/// Somebody winds the box or holds the light, or stops. He can only be at one of the two.
fn asked(from: PlayerControl, station: u8, on: bool) {
    if !rex::now().awake || station > 1 || !common::net::alive(from) { return; }
    let mut l = S.host.there.borrow_mut();
    if on { if uses::host_near(from, AT[station as usize], REACH) { l.insert(from.PlayerId(), station); } }
    else if l.get(&from.PlayerId()) == Some(&station) { l.remove(&from.PlayerId()); }
}
/// How fast he falls asleep, in percent per second.
fn rate(music: bool, light: bool, sleep: f32) -> f32 { if music && light { 6.0 } else if music || light { 2.0 } else if sleep > 0.0 { -1.0 } else { 0.0 } }
fn host(dt: f32) {
    if frame::meeting() { return over(MEETING); }
    let (h, now, mut r) = (&S.host, engine::time(), rex::now());
    let mut l = h.there.borrow_mut();
    l.retain(|id, _| now::player(*id).is_some_and(common::net::alive));
    (r.music, r.light) = (l.values().any(|s| *s == rex::MUSIC), l.values().any(|s| *s == rex::LIGHT));
    drop(l);
    r.sleep = (r.sleep + rate(r.music, r.light, r.sleep) * dt).clamp(0.0, 100.0);
    r.left = (r.left - dt).max(0.0);
    if now >= h.roar.get() - WARN && !h.warned.replace(true) { S.roar.set(now + WARN); tell(ROAR, |_| ()); }
    if now >= h.roar.get() { r.sleep = (r.sleep - 6.0).max(0.0); h.roar.set(now + air::any(10.0, 13.0)); h.warned.set(false); }
    rex::set(r);
    sabotage::hold(30.0);
    if now >= h.send.get() { h.send.set(now + 0.25); state(); }
    if r.sleep >= 100.0 { over(SLEPT); } else if r.left <= 0.0 { over(LOST); }
}
fn state() {
    let r = rex::now();
    tell(STATE, |w| { w.Write_Byte(r.sleep.round() as u8); w.Write_UInt16((r.left * 10.0).round() as u16); w.Write_Byte(r.music as u8 | (r.light as u8) << 1); });
}
fn over(result: u8) {
    state();
    end(result);
    tell(END, |w| w.Write_Byte(result));
    sabotage::game_pause(30.0);
    sabotage::pause(30.0);
    if result == LOST && !now::free_play() { if let Some(m) = GameManager::Instance().live() { m.RpcEndGame(GameOverReason::ImpostorBySabotage, false); } }
}

// ---------------------------------------------------------------------------------------------- everybody

fn begin() {
    rex::set(Rex { awake: true, left: 65.0, roars: rex::now().roars, ..Rex::default() });
    S.roar.set(-1.0);
    for i in [0, 1] { rex::input(i, false); S.told[i as usize].set(false); }
    roar();
    ALARM.begin(&AT);
    S.stations.borrow().iter().for_each(|s| s.on(true));
    TICK.wake();
    info!("[Atlas/Rex] awake");
}
fn end(result: u8) {
    let r = rex::now();
    if !r.awake { return; }
    rex::set(Rex { awake: false, sleep: if result == SLEPT { 100.0 } else { r.sleep }, warn: 0.0, music: false, light: false, ..r });
    S.roar.set(-1.0);
    ALARM.end();
    S.stations.borrow().iter().for_each(|s| s.on(false));
    info!("[Atlas/Rex] {}", match result { SLEPT => "asleep", MEETING => "meeting", _ => "the impostors win" });
}
every_frame! { TICK @8; while { F.live() && (rex::now().awake || S.pose.get().awake > 0.0 || S.shake.get() > 0.0) } {
    stay();
    let (now, dt) = (engine::time(), engine::delta_time());
    if S.shake.get() > 0.0 { shake(S.shake.get() - dt); }
    move_head(now, dt);
    if !rex::now().awake { return; }
    report(now);
    if now::am_host() { host(dt); } else { let r = rex::now(); rex::set(Rex { left: (r.left - dt).max(0.0), ..r }); }
    let mut r = rex::now();
    if !r.awake { return; }
    if S.roar.get() > 0.0 {
        r.warn = (1.0 - (S.roar.get() - now) / WARN).clamp(0.0, 1.0);
        if now >= S.roar.get() { S.roar.set(-1.0); r.warn = 0.0; r.roars += 1; roar(); }
        rex::set(r);
    }
    let (left, sleep, blink) = (r.left.ceil() as i32, r.sleep as i32, alarm::blink());
    ALARM.say([left, sleep, blink as i32, 0], if blink { Color::rgb(1.0, 0.45, 0.4) } else { Color::rgb(1.0, 0.29, 0.25) }, || (format!("REX AWAKE  {left}s   (asleep {sleep}%)"), format!("{left}s</color> <color=#{}>(asleep {sleep}%)</color>", if blink { "FFD27A" } else { "FFFFFF" })));
    // the lullaby, for whoever stands near the box and does not turn it himself
    let v = if r.music && !rex::mine(rex::MUSIC) { air::volume(AT[0], 0.5, 0.0, 10.0) } else { 0.0 };
    let beat = if v > 0.02 { S.tune.get() + dt * 3.1 } else { 0.0 };
    S.tune.set(beat.fract());
    if beat >= 1.0 { rex::note(v, 1.0); }
} }
/// To the host, as soon as it changes and every 1.5 s: he forgets who dies or comes too late.
fn report(now: f32) {
    let again = now >= S.again.get();
    for i in [0u8, 1] {
        let on = rex::mine(i);
        if S.told[i as usize].replace(on) == on && !(again && on) { continue; }
        S.again.set(now + 1.5);
        if now::am_host() { if let Some(me) = now::me() { asked(me, i, on); } } else { tell(INPUT, |w| { w.Write_Byte(i); w.Write(on); }); }
    }
}
fn roar() {
    S.pose.set(Pose { roars: 1.2, awake: S.pose.get().awake.max(0.001), ..S.pose.get() });
    let Some(me) = frame::me() else { return };
    VOICE.play(if (me.at - NECK).sqr_magnitude() < 81.0 { 0.95 } else { 0.5 });
    if place::map().rooms.iter().any(|r| r.name == "Rotunda" && inside(&r.area, me.at)) && !calm::on() { shake(0.7); }
}
/// The picture trembles for so many seconds.
fn shake(left: f32) {
    if S.shake.replace(left.max(0.0)) <= 0.0 && left <= 0.0 { return; }
    let Some(c) = now::hud().and_then(|h| h.PlayerCam().live()) else { return };
    c.set_shakeAmount(if left <= 0.0 { 0.0 } else { 0.09 * (left / 0.7 + 0.3).min(1.0) });
    c.set_shakePeriod(30.0);
}

// ---------------------------------------------------------------------------------------------- the skeleton

fn built() {
    rex::reset();
    VOICE.warm();
    let hint = |text| Hint { text, up: 1.6, color: Color::rgb(1.0, 0.55, 0.45) };
    let station = |i: usize, label: &str, icon: &'static str, words, game: &'static str| { let s = alarm::station(AT[i], REACH, label, icon, hint(words), (v2(0.0, 0.5), 1.4), move || { games::open(game, || ()); }); s.on(false); s };
    *S.stations.borrow_mut() = vec![station(0, "WIND", "task_key.png", "USE TO WIND", "rexmusic"), station(1, "ALIGN", "task_light_source.png", "USE TO ALIGN", "rexlight")];
    let one = |kind: &str| props::of_kind(kind).first().map(|p| p.1);
    let (Some(body), Some(head), Some(jaw)) = (one("dino_rex"), one("dino_rex_head"), one("dino_rex_jaw")) else { return warning!("[Atlas/Rex] his bones are not on this map") };
    let z = body.transform().position().z;
    // what turns, around the place where it hangs
    let joint = |parent: GameObject, name: &str, at: Vector2, z: f32| { let o = place::child(parent, name, place::SHORT); o.transform().set_position(at.xy0().with_z(z)); o };
    let hang = |r: SpriteRenderer, on: GameObject, z: f32| { let p = r.transform().position(); r.transform().SetParent_Transform_Boolean(on.transform(), true); r.transform().set_position(p.with_z(z)); };
    let neck = joint(body.transform().parent().gameObject(), "Atlas_RexHead", NECK, z - 0.0003);
    hang(head, neck, z - 0.0003);
    let chin = joint(neck, "Atlas_RexJaw", JAW, z - 0.00015);
    hang(jaw, chin, z - 0.00015);
    let eye = joint(neck, "Atlas_RexEye", EYE, z - 0.0004).add::<SpriteRenderer>();
    eye.set_sprite(glow());
    eye.set_enabled(false);
    *S.rig.borrow_mut() = Some(Rig { head: Gc::new(neck.transform()), jaw: Gc::new(chin.transform()), eye: Gc::new(eye), eye_t: Gc::new(eye.transform()) });
}
fn move_head(t: f32, dt: f32) {
    let (r, old) = (rex::now(), S.pose.get());
    let towards = |v: f32, to: f32, by: f32| if v < to { (v + by).min(to) } else { (v - by).max(to) };
    let mut p = Pose { awake: towards(old.awake, r.awake as i32 as f32, dt * if r.awake { 1.6 } else { 0.35 }), roars: (old.roars - dt).max(0.0), ..old };
    let wild = if r.awake { 1.0 - r.sleep / 100.0 } else { 0.0 };
    let sway = (t * 1.5).sin() * (2.0 + 4.0 * wild) + (t * 3.7).sin() * 0.8 * wild;
    let lift = if p.roars > 0.0 { -11.0 + (t * 40.0).sin() * 1.5 } else { -r.warn * 7.0 };
    let open = if p.roars > 0.0 { 24.0 } else if r.warn > 0.0 { 5.0 + 14.0 * r.warn } else { 2.0 + 1.5 * (t * 6.0).sin() };
    let k = 1.0 - (-dt * 9.0).exp();
    p.head = air::lerp(p.head, (sway + lift) * p.awake, k);
    p.jaw = air::lerp(p.jaw, open * p.awake, k);
    // the last frame leaves him as he stood
    if p.awake <= 0.0 { p = STILL; }
    S.pose.set(p);
    let rig = S.rig.borrow();
    let Some(b) = rig.as_ref().filter(|b| b.head.alive() && b.jaw.alive() && b.eye.alive() && (p.awake <= 0.0 || air::on_screen(NECK, 6.0))) else { return };
    b.head.set_localRotation(Quaternion::euler_z(p.head));
    b.jaw.set_localRotation(Quaternion::euler_z(p.jaw));
    if (p.awake > 0.0) != b.eye.enabled() { b.eye.set_enabled(p.awake > 0.0); }
    b.eye.set_color(Color::new(1.0, 0.22, 0.12, p.awake * (0.75 + 0.25 * (t * 9.0).sin())));
    b.eye_t.set_localScale(Vector3::ONE * (0.6 + 0.12 * (t * 9.0).sin() + if p.roars > 0.0 { 0.25 } else { 0.0 }));
}
fn glow() -> Sprite {
    air::drawn(50, 64, 64, v2(0.5, 0.5), 64.0, |x, y| { let d = (x - 32.0).hypot(y - 32.0) / 32.0; let a = (1.0 - d).max(0.0); Color::WHITE.alpha((a * a * (0.6 + 0.8 * (1.0 - d * 3.0).max(0.0))).min(1.0)) })
}

// He stands in the way of the security doors
patch! { DOORS = ShipStatus::M_CloseDoorsOfType, (this: ShipStatus, room: SystemTypes); while { rex::now().awake } prefix { if room == SystemTypes::Security { return Skip; } Run } }

il2::on_test! {
    // `do tormods rex wake`: at once; `both`: as if somebody was at each station; `lose`: 1.5 s left; anything else says how he is
    "rex" => |a| {
        match a.first().copied().unwrap_or("") {
            "wake" => { S.host.ready.set(0.0); wake(); }
            "both" => { let mut l = S.host.there.borrow_mut(); let id = now::me().map_or(0, |m| m.PlayerId()); l.insert(id, 0); if let Some(p) = frame::all().iter().find(|p| p.id != id && !p.dead) { l.insert(p.id, 1); } }
            "lose" => rex::set(Rex { left: 1.5, ..rex::now() }),
            _ => (),
        }
        let r = rex::now();
        format!("rex {}, sleep {:.0}, left {:.1}, music {}, light {}, roars {}, rests {:.0}", if r.awake { "awake" } else { "asleep" }, r.sleep, r.left, r.music, r.light, r.roars, (S.host.ready.get() - engine::time()).max(0.0))
    };
}

#[cfg(test)]
#[test]
fn two_are_three_times_as_fast_as_one() {
    assert_eq!((rate(true, true, 0.0), rate(true, false, 0.0), rate(false, true, 5.0), rate(false, false, 5.0), rate(false, false, 0.0)), (6.0, 2.0, 2.0, -1.0, 0.0));
}
