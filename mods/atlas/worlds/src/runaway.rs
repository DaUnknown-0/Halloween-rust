//! Train: the regulator jams. Somebody has to pull the steam brake at one end and somebody has to wind the handbrake at the other until the train is under
//! control again. Alone one only holds it where it is.
use crate::emergency::{self, color, rest, seconds, tenths, FIXED, LOST, MEETING};
use alarm::{Alarm, Hint, Station};
use atlas_base::prelude::*;
use sabotage::Kind;
use std::collections::BTreeMap;

const OP: u8 = 18;
const START: u8 = 0;
const STATE: u8 = 1;
const END: u8 = 2;
const INPUT: u8 = 3;
const REACH: f32 = 1.4;
/// Percent at the beginning.
const FIRST: f32 = 30.0;
static RUSH: Cue = Cue::stored(&maps::STORE, "sfx_rush");
static BOOM: Cue = Cue::stored(&maps::STORE, "sfx_boom");
static ALARM: Alarm = Alarm::new("runaway", "Runaway Train");
/// `over`: how much too fast, 0 to 100. `there`: who works at which station, only on the host.
struct State { on: Cell<bool>, over: Cell<f32>, left: Cell<f32>, works: [Cell<bool>; 2], told: [Cell<bool>; 2], again: Cell<f32>, send: Cell<f32>, there: RefCell<BTreeMap<u8, u8>>, stations: RefCell<Vec<Station>> }
static S: MainCell<State> = MainCell::new(State {
    on: Cell::new(false), over: Cell::new(0.0), left: Cell::new(0.0), works: [const { Cell::new(false) }; 2], told: [const { Cell::new(false) }; 2], again: Cell::new(0.0), send: Cell::new(0.0), there: RefCell::new(BTreeMap::new()), stations: RefCell::new(Vec::new()),
});
static F: Feature = Feature::new("runaway", |d| d.runaway.is_some(), || {
    let hint = |text| Hint { text, up: 1.4, color: Color::rgb(1.0, 0.55, 0.45) };
    let one = |i: usize, label: &str, words, game: &'static str| { let s = alarm::station(at(i as u8), REACH, label, KIND.icon, hint(words), (v2(0.0, 0.4), 1.2), move || { games::open(game, || ()); }); s.on(false); s };
    *S.stations.borrow_mut() = vec![one(0, "BRAKE", "USE TO BRAKE", "brakelever"), one(1, "WIND", "USE TO WIND", "handbrake")];
}, || { S.on.set(false); clear(); S.stations.borrow_mut().clear(); ALARM.end(); });
static KIND: Kind = Kind { id: 6, on: |d| d.runaway.is_some(), spot: |d| d.runaway.map_or(Vector2::ZERO, |r| r.button), icon: "task_train_runaway_button.png", scale: 0.2, own: false, critical: true, start: begin_host, active: || S.on.get(), wait: || 0.0 };
pub fn start() {
    place::add(&F);
    sabotage::add(&KIND);
    rpc::register(OP, |r, from| match r.ReadByte() {
        INPUT if rpc::to_host() => asked(from, r.ReadByte(), r.ReadBoolean()),
        k if F.live() && rpc::from_host(from) => match k {
            START => begin(r.ReadUInt16() as f32 / 10.0),
            STATE => { S.over.set(r.ReadByte() as f32); S.left.set(r.ReadUInt16() as f32 / 10.0); let f = r.ReadByte(); for i in [0, 1] { S.works[i].set(f >> i & 1 != 0); } }
            END => end(r.ReadByte()),
            _ => (),
        },
        _ => (),
    });
}
/// How many times as fast as usual the train wants to be, when it has run away.
pub fn speed() -> Option<f32> { S.on.get().then(|| 1.0 + 1.6 * (S.over.get() / 100.0).clamp(0.0, 1.0)) }
fn at(station: u8) -> Vector2 { place::map().runaway.map_or(Vector2::ZERO, |r| if station == link::LEVER { r.brake } else { r.handbrake }) }
fn tell_game() { link::set(link::State { active: S.on.get(), level: S.over.get(), left: S.left.get() }); }
fn clear() {
    S.over.set(0.0);
    for i in [0, 1] { S.works[i].set(false); S.told[i].set(false); }
    S.there.borrow_mut().clear();
    tell_game();
}

// ---------------------------------------------------------------------------------------------- the host

fn begin_host() -> bool {
    if !F.live() || S.on.get() { return false; }
    let sec = seconds(place::map().runaway.map_or(0.0, |r| r.seconds), 45.0);
    S.send.set(0.0);
    sabotage::hold(30.0);
    begin(sec);
    rpc::send(OP, |w| { w.Write_Byte(START); w.Write_UInt16(tenths(sec)); });
    true
}
/// Somebody pulls or winds, or stops. He can only be at one of the two.
fn asked(from: PlayerControl, station: u8, on: bool) {
    if !S.on.get() || station > 1 || !common::net::alive(from) { return; }
    let mut l = S.there.borrow_mut();
    if on { if uses::host_near(from, at(station), REACH) { l.insert(from.PlayerId(), station); } }
    else if l.get(&from.PlayerId()) == Some(&station) { l.remove(&from.PlayerId()); }
}
/// Percent a second.
fn rate(lever: bool, crank: bool) -> f32 { if lever && crank { -6.0 } else if lever || crank { 0.0 } else { 1.5 } }
fn host(dt: f32) {
    if frame::meeting() { return over(MEETING); }
    let mut l = S.there.borrow_mut();
    l.retain(|id, _| now::player(*id).is_some_and(common::net::alive));
    for i in [0, 1] { S.works[i].set(l.values().any(|s| *s == i as u8)); }
    drop(l);
    S.over.set((S.over.get() + rate(S.works[0].get(), S.works[1].get()) * dt).clamp(0.0, 100.0));
    S.left.set((S.left.get() - dt).max(0.0));
    sabotage::hold(30.0);
    let now = engine::time();
    if now >= S.send.get() { S.send.set(now + 0.25); state(); }
    if S.over.get() <= 0.0 { over(FIXED); } else if S.over.get() >= 100.0 || S.left.get() <= 0.0 { over(LOST); }
}
fn state() { rpc::send(OP, |w| { w.Write_Byte(STATE); w.Write_Byte(S.over.get().round_ties_even() as u8); w.Write_UInt16(tenths(S.left.get())); w.Write_Byte(S.works[0].get() as u8 | (S.works[1].get() as u8) << 1); }) }
fn over(how: u8) {
    state();
    end(how);
    rpc::send(OP, |w| { w.Write_Byte(END); w.Write_Byte(how); });
    rest();
    if how == LOST { emergency::impostors_win("the train has derailed"); }
}

// ---------------------------------------------------------------------------------------------- everybody

fn begin(sec: f32) {
    clear();
    S.on.set(true);
    S.over.set(FIRST);
    S.left.set(sec);
    for i in [link::LEVER, link::CRANK] { link::input(i, false); }
    link::strain(&link::RUNAWAY);
    tell_game();
    RUSH.play(0.8);
    ALARM.begin(&[at(0), at(1)]);
    for s in S.stations.borrow().iter() { s.on(true); }
    TICK.wake();
    info!("[Atlas/Runaway] the regulator jams: {sec:.0} s");
}
fn end(how: u8) {
    if !S.on.replace(false) { return; }
    clear();
    ALARM.end();
    for s in S.stations.borrow().iter() { s.on(false); }
    if how == LOST { BOOM.play(1.0); }
    info!("[Atlas/Runaway] {}", match how { FIXED => "under control", MEETING => "meeting", _ => "derailed" });
}
/// To the host, as soon as it changes and every 1.5 s: he forgets who dies or comes too late.
fn report(now: f32) {
    let again = now >= S.again.get();
    for i in [link::LEVER, link::CRANK] {
        let on = link::mine(i);
        if S.told[i as usize].replace(on) == on && !(again && on) { continue; }
        S.again.set(now + 1.5);
        if now::am_host() { if let Some(me) = now::me() { asked(me, i, on); } } else { rpc::send(OP, |w| { w.Write_Byte(INPUT); w.Write_Byte(i); w.Write(on); }); }
    }
}
static PACE: MainCell<emergency::Pace> = emergency::Pace::new();
every_frame! { TICK @8; while { F.live() && S.on.get() } {
    stay();
    let Some(dt) = PACE.look() else { return };
    report(engine::time());
    if now::am_host() { host(dt); } else { S.left.set((S.left.get() - dt).max(0.0)); }
    if !S.on.get() { return; }
    tell_game();
    let (left, over, lever, crank) = (S.left.get().ceil() as i32, S.over.get().round() as i32, S.works[0].get(), S.works[1].get());
    let word = |on: bool| if on { "ON" } else { "off" };
    ALARM.say([left, over, lever as i32, crank as i32], color(alarm::blink()), || (
        format!("RUNAWAY TRAIN  {left}s   (overspeed {over}%   brake {}   handbrake {})", word(lever), word(crank)), format!("{left}s</color> <color=#FFD27A>(overspeed {over}%)</color>"),
    ));
} }

il2::on_test! {
    // `do tormods runaway start|both|lose`: `both` as if somebody was at each station, `lose` leaves 1.5 s
    "runaway" => |a| {
        match a.first().copied().unwrap_or("") {
            "start" => { begin_host(); }
            "both" => { let mut l = S.there.borrow_mut(); let id = now::me().map_or(0, |m| m.PlayerId()); l.insert(id, 0); if let Some(p) = frame::all().iter().find(|p| p.id != id && !p.dead) { l.insert(p.id, 1); } }
            "lose" => S.left.set(1.5),
            _ => (),
        }
        format!("runaway {}, over {:.0}, left {:.1}, brake {}, handbrake {}", if S.on.get() { "active" } else { "idle" }, S.over.get(), S.left.get(), S.works[0].get(), S.works[1].get())
    };
}
#[cfg(test)]
#[test]
fn it_needs_two() { assert_eq!((rate(true, true), rate(true, false), rate(false, true), rate(false, false)), (-6.0, 0.0, 0.0, 1.5)); }
