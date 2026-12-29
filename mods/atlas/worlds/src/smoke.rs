//! Train: the tender burns and its smoke fills the cars. Everybody sees less and less until the three hatches in the roof are open; when time is up the impostors win.
use crate::emergency::{self, color, rest, seconds, tenths, FIXED, LOST, MEETING};
use crate::air;
use alarm::{Alarm, Hint, Station};
use atlas_base::prelude::*;
use sabotage::Kind;

const OP: u8 = 19;
const START: u8 = 0;
const STATE: u8 = 1;
const END: u8 = 2;
const OPEN: u8 = 3;
const REACH: f32 = 1.4;
/// What is left of the sight in the thickest smoke.
const SIGHT: f32 = 0.32;
static FIRE: Cue = Cue::stored(&maps::STORE, "sfx_fire");
static WHOOSH: Cue = Cue::stored(&maps::STORE, "sfx_whoosh");
static ALARM: Alarm = Alarm::new("smoke", "Smoke in the Cars");
/// `open`: a bit for every hatch.
struct State { on: Cell<bool>, left: Cell<f32>, open: Cell<u8>, density: Cell<f32>, send: Cell<f32>, stations: RefCell<Vec<(Vector2, Station)>> }
static S: MainCell<State> = MainCell::new(State { on: Cell::new(false), left: Cell::new(0.0), open: Cell::new(0), density: Cell::new(0.0), send: Cell::new(0.0), stations: RefCell::new(Vec::new()) });
static F: Feature = Feature::new("smoke", |d| d.smoke.is_some(), || {
    let hint = Hint { text: "USE TO OPEN THE HATCH", up: 1.4, color: Color::rgb(1.0, 0.55, 0.45) };
    *S.stations.borrow_mut() = hatches().into_iter().enumerate().map(|(i, at)| { let s = alarm::station(at, REACH, "OPEN", KIND.icon, hint, (v2(0.0, 0.4), 1.2), move || crank(i as u8)); s.on(false); (at, s) }).collect();
}, || { S.on.set(false); S.open.set(0); S.density.set(0.0); tell_game(); S.stations.borrow_mut().clear(); ALARM.end(); }).sees(|_| air::lerp(1.0, SIGHT, S.density.get()));
static KIND: Kind = Kind { id: 7, on: |d| d.smoke.is_some(), spot: |d| d.smoke.as_ref().map_or(Vector2::ZERO, |s| s.button), icon: "task_train_smoke_button.png", scale: 0.2, own: false, critical: true, start: begin_host, active: || S.on.get(), wait: || 0.0 };
pub fn start() {
    place::add(&F);
    sabotage::add(&KIND);
    rpc::register(OP, |r, from| match r.ReadByte() {
        OPEN if rpc::to_host() => asked(from, r.ReadByte()),
        k if F.live() && rpc::from_host(from) => match k {
            START => begin(r.ReadUInt16() as f32 / 10.0),
            STATE => { S.left.set(r.ReadUInt16() as f32 / 10.0); S.open.set(r.ReadByte()); }
            END => end(r.ReadByte()),
            _ => (),
        },
        _ => (),
    });
}
pub fn active() -> bool { S.on.get() }
/// 0 none, 1 as thick as it gets.
pub fn density() -> f32 { S.density.get() }
/// Is hatch `i` open now? When the fire is out all are shut again.
pub fn is_open(i: usize) -> bool { S.on.get() && S.open.get() >> i & 1 != 0 }
fn hatches() -> Vec<Vector2> { place::map().smoke.as_ref().map_or(Vec::new(), |s| s.hatches.iter().copied().take(8).collect()) }
fn count() -> (u32, u32) { let n = S.stations.borrow().len() as u32; ((S.open.get() as u32 & ((1 << n) - 1)).count_ones(), n) }
fn tell_game() { link::SMOKE.set(link::State { active: S.on.get(), left: S.left.get(), level: 0.0 }); }
/// The second hatch of the train is beside a wall one could reach through.
fn sees(from: Vector2, i: usize, hatch: Vector2) -> bool { i != 1 || !place::is("train") || place::clear_line(from, hatch) }

// ---------------------------------------------------------------------------------------------- the host

fn begin_host() -> bool {
    if !F.live() || S.on.get() { return false; }
    let sec = seconds(place::map().smoke.as_ref().map_or(0.0, |s| s.seconds), 60.0);
    S.send.set(0.0);
    sabotage::hold(30.0);
    begin(sec);
    rpc::send(OP, |w| { w.Write_Byte(START); w.Write_UInt16(tenths(sec)); });
    true
}
fn asked(from: PlayerControl, i: u8) {
    let Some(at) = hatches().get(i as usize).copied().filter(|_| S.on.get() && !is_open(i as usize)) else { return };
    if !uses::host_near(from, at, REACH) || !sees(from.GetTruePosition(), i as usize, at) { return; }
    S.open.set(S.open.get() | 1 << i);
    info!("[Atlas/Smoke] hatch {i} open, {:?}", count());
}
fn host(dt: f32) {
    if frame::meeting() { return over(MEETING); }
    S.left.set((S.left.get() - dt).max(0.0));
    sabotage::hold(30.0);
    let (now, (open, all)) = (engine::time(), count());
    if now >= S.send.get() { S.send.set(now + 0.5); state(); }
    if open >= all { over(FIXED); } else if S.left.get() <= 0.0 { over(LOST); }
}
fn state() { rpc::send(OP, |w| { w.Write_Byte(STATE); w.Write_UInt16(tenths(S.left.get())); w.Write_Byte(S.open.get()); }) }
fn over(how: u8) {
    state();
    end(how);
    rpc::send(OP, |w| { w.Write_Byte(END); w.Write_Byte(how); });
    rest();
    if how == LOST { emergency::impostors_win("the cars are full of smoke"); }
}

// ---------------------------------------------------------------------------------------------- everybody

fn begin(sec: f32) {
    S.on.set(true);
    S.left.set(sec);
    S.open.set(0);
    tell_game();
    FIRE.play(0.8);
    ALARM.begin(&hatches());
    TICK.wake();
    info!("[Atlas/Smoke] the tender burns: {sec:.0} s");
}
fn end(how: u8) {
    if !S.on.replace(false) { return; }
    tell_game();
    ALARM.end();
    for (_, s) in S.stations.borrow().iter() { s.on(false); }
    info!("[Atlas/Smoke] {}", match how { FIXED => "all hatches are open", MEETING => "meeting", _ => "time is up" });
}
fn crank(i: u8) {
    link::on_hatch(move || {
        if !S.on.get() { return; }
        WHOOSH.play(0.7);
        if now::am_host() { if let Some(me) = now::me() { asked(me, i); } } else { rpc::send(OP, |w| { w.Write_Byte(OPEN); w.Write_Byte(i); }); }
    });
    games::open("hatchcrank", || ());
}
/// One step nearer to how thick it wants to be: it comes slowly and goes quickly.
fn drift(now: f32, to: f32, dt: f32) -> f32 { if to > now { (now + 0.07 * dt).min(to) } else { (now - 0.25 * dt).max(to) } }
static PACE: MainCell<emergency::Pace> = emergency::Pace::new();
every_frame! { TICK @8; while { F.live() && (S.on.get() || S.density.get() > 0.0) } {
    stay();
    let Some(dt) = PACE.look() else { return };
    let (open, all) = count();
    S.density.set(drift(S.density.get(), if S.on.get() { (all - open) as f32 / all.max(1) as f32 } else { 0.0 }, dt));
    if !S.on.get() { return; }
    if now::am_host() { host(dt); } else { S.left.set((S.left.get() - dt).max(0.0)); }
    if !S.on.get() { return; }
    tell_game();
    for (i, (at, s)) in S.stations.borrow().iter().enumerate() {
        let shut = !is_open(i);
        s.on(shut && frame::me().is_some_and(|m| (m.at - *at).sqr_magnitude() < REACH * REACH && sees(m.at, i, *at)));
        ALARM.arrow(i, shut);
    }
    let (left, (open, all)) = (S.left.get().ceil() as i32, count());
    ALARM.say([left, open as i32, all as i32, 0], color(alarm::blink()), || (format!("SMOKE IN THE CARS  {left}s   (hatches open {open}/{all})"), format!("{left}s</color> <color=#FFD27A>(hatches {open}/{all})</color>")));
} }

il2::on_test! {
    // `do tormods smoke start|open 0|all|lose`
    "smoke" => |a| {
        match a.first().copied().unwrap_or("") {
            "start" => { begin_host(); }
            "open" => S.open.set(S.open.get() | 1 << a.get(1).and_then(|n| n.parse::<u8>().ok()).unwrap_or(0).min(7)),
            "all" => S.open.set(255),
            "lose" => S.left.set(1.5),
            _ => (),
        }
        format!("smoke {}, left {:.1}, open {:?}, density {:.2}", if S.on.get() { "active" } else { "idle" }, S.left.get(), count(), S.density.get())
    };
}
#[cfg(test)]
#[test]
fn smoke_comes_slowly() {
    let up = (0..600).fold(0.0, |d, _| drift(d, 1.0, 1.0 / 60.0));
    assert!((up - 0.7).abs() < 0.01);
    assert_eq!(drift(0.1, 0.0, 1.0), 0.0);
}
