//! Train: the conductor comes. Within a minute everybody alive has to have his ticket stamped at one of the two machines. Whoever has not is thrown off.
use crate::emergency::{self, color, rest, seconds, tenths, FIXED, LOST, MEETING};
use alarm::{Alarm, Hint, Station};
use atlas_base::prelude::*;
use sabotage::Kind;
use std::collections::BTreeSet;

const OP: u8 = 17;
const START: u8 = 0;
const STATE: u8 = 1;
const END: u8 = 2;
const STAMP: u8 = 3;
const REACH: f32 = 1.3;
static DING: Cue = Cue::stored(&maps::STORE, "sfx_ding");
static ALARM: Alarm = Alarm::new("ticket", "Conductor's Round");
struct State { on: Cell<bool>, left: Cell<f32>, stamped: RefCell<BTreeSet<u8>>, send: Cell<f32>, stations: RefCell<Vec<(Vector2, Station)>> }
static S: MainCell<State> = MainCell::new(State { on: Cell::new(false), left: Cell::new(0.0), stamped: RefCell::new(BTreeSet::new()), send: Cell::new(0.0), stations: RefCell::new(Vec::new()) });
static F: Feature = Feature::new("ticket", |d| d.ticket.is_some(), || {
    let hint = Hint { text: "USE TO STAMP", up: 1.4, color: Color::rgb(1.0, 0.85, 0.45) };
    *S.stations.borrow_mut() = places().into_iter().map(|at| { let s = alarm::station(at, REACH, "STAMP", KIND.icon, hint, (v2(0.0, 0.4), 1.2), open); s.on(false); (at, s) }).collect();
}, || {
    S.on.set(false);
    tell_game();
    S.stamped.borrow_mut().clear();
    S.stations.borrow_mut().clear();
    ALARM.end();
});
static KIND: Kind = Kind { id: 5, on: |d| d.ticket.is_some(), spot: |d| d.ticket.as_ref().map_or(Vector2::ZERO, |t| t.button), icon: "task_ticket_button.png", scale: 0.2, own: false, critical: true, start: begin_host, active: || S.on.get(), wait: || 0.0 };
pub fn start() {
    place::add(&F);
    sabotage::add(&KIND);
    rpc::register(OP, |r, from| match r.ReadByte() {
        STAMP if rpc::to_host() => stamp(from),
        k if F.live() && rpc::from_host(from) => match k {
            START => begin(r.ReadUInt16() as f32 / 10.0),
            STATE => { S.left.set(r.ReadUInt16() as f32 / 10.0); *S.stamped.borrow_mut() = ids(r).into_iter().collect(); }
            END => { let how = r.ReadByte(); end(how, &ids(r)); }
            _ => (),
        },
        _ => (),
    });
}
fn ids(r: MessageReader) -> Vec<u8> { (0..r.ReadByte()).map(|_| r.ReadByte()).collect() }
fn write(w: MessageWriter, l: &[u8]) { w.Write_Byte(l.len() as u8); for id in l { w.Write_Byte(*id); } }
fn places() -> Vec<Vector2> { place::map().ticket.as_ref().map_or(Vec::new(), |t| t.stations.clone()) }
/// Whose ticket counts.
fn needed() -> Vec<u8> { now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead() && !d.Disconnected())).map(|p| p.PlayerId()).collect() }
fn is_stamped(id: u8) -> bool { S.stamped.borrow().contains(&id) }
/// The game with the punch closes itself when it is over.
fn tell_game() { link::TICKET.set(link::State { active: S.on.get(), left: S.left.get(), level: 0.0 }); }

// ---------------------------------------------------------------------------------------------- the host

fn begin_host() -> bool {
    if !F.live() || S.on.get() { return false; }
    let sec = seconds(place::map().ticket.as_ref().map_or(0.0, |t| t.seconds), 60.0);
    S.send.set(0.0);
    sabotage::hold(30.0);
    begin(sec);
    rpc::send(OP, |w| { w.Write_Byte(START); w.Write_UInt16(tenths(sec)); });
    true
}
fn stamp(from: PlayerControl) {
    if !S.on.get() || !places().iter().any(|p| uses::host_near(from, *p, REACH) && place::clear_line(from.GetTruePosition(), *p)) { return; }
    if S.stamped.borrow_mut().insert(from.PlayerId()) { info!("[Atlas/Ticket] stamped {}/{}", S.stamped.borrow().len(), needed().len()); }
}
fn host(dt: f32) {
    if frame::meeting() { return over(MEETING, &[]); }
    S.left.set((S.left.get() - dt).max(0.0));
    sabotage::hold(30.0);
    let (now, needed) = (engine::time(), needed());
    let late: Vec<u8> = needed.iter().copied().filter(|id| !is_stamped(*id)).collect();
    if now >= S.send.get() { S.send.set(now + 0.5); state(); }
    if late.is_empty() && !needed.is_empty() { over(FIXED, &[]); } else if S.left.get() <= 0.0 { over(LOST, &late); }
}
fn state() { let l: Vec<u8> = S.stamped.borrow().iter().copied().collect(); rpc::send(OP, |w| { w.Write_Byte(STATE); w.Write_UInt16(tenths(S.left.get())); write(w, &l); }); }
fn over(how: u8, late: &[u8]) {
    state();
    rpc::send(OP, |w| { w.Write_Byte(END); w.Write_Byte(how); write(w, late); });
    end(how, late);
    rest();
}

// ---------------------------------------------------------------------------------------------- everybody

fn begin(sec: f32) {
    S.on.set(true);
    S.left.set(sec);
    S.stamped.borrow_mut().clear();
    tell_game();
    DING.play(0.9);
    ALARM.begin(&places());
    TICK.wake();
    info!("[Atlas/Ticket] the conductor comes: {sec:.0} s");
}
fn end(how: u8, late: &[u8]) {
    if !S.on.replace(false) { return; }
    tell_game();
    ALARM.end();
    for (_, s) in S.stations.borrow().iter() { s.on(false); }
    let n = if how == LOST { late.iter().filter(|id| guard(|| throw_off(**id)).unwrap_or(false)).count() } else { 0 };
    info!("[Atlas/Ticket] {}", match how { FIXED => "all tickets are stamped".into(), MEETING => "meeting".into(), _ => format!("time is up, {n} thrown off the train") });
}
/// Whoever hides in a vent is pulled out of it first.
fn throw_off(id: u8) -> bool {
    let Some(p) = now::player(id).filter(|p| now::data(*p).is_some_and(|d| !d.IsDead())) else { return false };
    if now::free_play() && now::me().is_some_and(|m| m.same(p)) { info!("[Atlas/Ticket] Freeplay: this player would be thrown off now"); return false; }
    if p.inVent() {
        if let Some(m) = p.MyPhysics().live() { let _ = guard(|| m.ExitAllVents()); }
        p.set_inVent(false);
        if now::mine(p) { if let Some(v) = Vent::currentVent().live() { v.SetButtons(false); } p.set_moveable(true); }
    }
    p.Exiled();
    true
}
fn mine() -> bool { frame::me().is_some_and(|m| is_stamped(m.who.PlayerId())) }
fn open() {
    link::on_stamp(|| {
        if !S.on.get() || mine() { return; }
        DING.play(0.7);
        if now::am_host() { if let Some(me) = now::me() { stamp(me); } } else { rpc::send(OP, |w| w.Write_Byte(STAMP)); }
    });
    games::open("ticketpunch", || ());
}
static PACE: MainCell<emergency::Pace> = emergency::Pace::new();
every_frame! { TICK @8; while { F.live() && S.on.get() } {
    stay();
    let Some(dt) = PACE.look() else { return };
    if now::am_host() { host(dt); } else { S.left.set((S.left.get() - dt).max(0.0)); }
    if !S.on.get() { return; }
    tell_game();
    let (mine, dead) = (mine(), frame::me().is_none_or(|m| m.dead));
    // the machines stand in cars: one does not reach them through the wall
    for (i, (at, s)) in S.stations.borrow().iter().enumerate() {
        s.on(!mine && frame::me().is_some_and(|m| (m.at - *at).sqr_magnitude() < REACH * REACH && place::clear_line(m.at, *at)));
        ALARM.arrow(i, !mine);
    }
    ALARM.quiet(mine);
    let (left, done, all, blink) = (S.left.get().ceil() as i32, S.stamped.borrow().len(), needed().len(), alarm::blink() && !mine && !dead);
    ALARM.say([left, done as i32, all as i32, mine as i32 | (dead as i32) << 1], color(blink), || (
        format!("CONDUCTOR'S ROUND  {left}s   ({done}/{all} stamped){}", if dead { "" } else if mine { "   <color=#7CE07C>your ticket is stamped</color>" } else { "   <color=#FFD27A>stamp your ticket!</color>" }),
        format!("{left}s</color> {} <color=#FFFFFF>({done}/{all})</color>", if mine { "<color=#7CE07C>ticket stamped</color>" } else { "<color=#FFD27A>stamp your ticket!</color>" }),
    ));
} }

il2::on_test! {
    // `do tormods ticket start|all|lose|bots`: `all` stamps everybody, `bots` everybody but this player, `lose` leaves 1.5 s
    "ticket" => |a| {
        match a.first().copied().unwrap_or("") {
            "start" => { begin_host(); }
            "all" => S.stamped.borrow_mut().extend(needed()),
            "bots" => { let me = now::me().map(|m| m.PlayerId()); S.stamped.borrow_mut().extend(needed().into_iter().filter(|id| Some(*id) != me)); }
            "lose" => S.left.set(1.5),
            _ => (),
        }
        format!("ticket {}, left {:.1}, stamped {}/{}, mine {}", if S.on.get() { "round" } else { "idle" }, S.left.get(), S.stamped.borrow().len(), needed().len(), mine())
    };
}
