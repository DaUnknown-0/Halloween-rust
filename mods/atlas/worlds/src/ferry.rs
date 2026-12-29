//! Something that carries one player between two landings: the canoe of the forest, the shuttle of the park. Who stands where it waits gets in, who stands on
//! the other side calls it. The host decides. Other packages add their own with [`add`] when their map is built.
use crate::{air, between};
use atlas_base::{figure, peers, prelude::*};
use figure::smooth;
use std::rc::Rc;
use uses::Spot;

const OP: u8 = 15;
const ASK: u8 = 0;
const GO: u8 = 1;
const AT: u8 = 2;
const EMPTY: u8 = 255;
/// Seconds to step in and out.
const STEP: f32 = 0.45;
/// How far away somebody may be who asks, and how near he has to be for the button.
const NEAR: f32 = 2.5;
static SPLASH: Cue = Cue::stored(&maps::STORE, "sfx_splash");
static CLACK: Cue = Cue::stored(&maps::STORE, "sfx_clack");

pub struct Route {
    pub name: &'static str,
    pub picture: &'static str,
    pub path: Vec<Vector2>,
    /// Where one gets in and out, at the begin and at the end of the path.
    pub ends: [Vector2; 2],
    /// Metres a second with somebody in it, and empty.
    pub speed: f32,
    pub call_speed: f32,
    /// How big the rider is shown.
    pub rider: f32,
    pub icon: &'static str,
    pub sound: &'static Cue,
    pub style: Style,
}
pub struct Style {
    pub ppu: f32,
    pub pivot: Vector2,
    /// It does not turn with the path.
    pub upright: bool,
    pub seat: Vector2,
    /// Two of them that swap places: one can always get in on either side.
    pub twin: bool,
    /// This part of the path is nowhere on the map and takes so many seconds. The rider is moved over it.
    pub gap: Option<(usize, f32)>,
    /// Why nobody can ride now.
    pub blocked: Option<fn() -> Option<String>>,
    pub radius: f32,
    pub label: &'static str,
}
impl Default for Style { fn default() -> Style { Style { ppu: 100.0, pivot: v2(0.5, 0.5), upright: false, seat: Vector2::ZERO, twin: false, gap: None, blocked: None, radius: 1.3, label: "RIDE" } } }

/// The path, with a gap as long as it takes to get over it.
struct Track { path: Vec<Vector2>, legs: Vec<f32>, long: f32 }
#[derive(Clone, Copy, PartialEq, Debug)]
struct Point { at: Vector2, along: Vector2, leg: usize, t: f32 }
impl Track {
    fn new(path: Vec<Vector2>, gap: Option<(usize, f32)>, speed: f32) -> Track {
        assert!(path.len() > 1, "a ferry needs a way");
        let legs: Vec<f32> = path.windows(2).enumerate().map(|(i, p)| match gap { Some((g, s)) if g == i => s.max(0.1) * speed, _ => (p[1] - p[0]).magnitude() }).collect();
        Track { long: legs.iter().sum(), path, legs }
    }
    fn at(&self, k: f32) -> Point {
        let (mut left, last) = (k.clamp(0.0, 1.0) * self.long, self.legs.len() - 1);
        let leg = self.legs.iter().position(|l| { let here = left <= *l; if !here { left -= l; } here });
        // rounding may leave a hair behind the last one
        let (leg, t) = leg.map_or((last, 1.0), |i| (i, if self.legs[i] > 0.0 { (left / self.legs[i]).clamp(0.0, 1.0) } else { 0.0 }));
        Point { at: Vector2::lerp(self.path[leg], self.path[leg + 1], t), along: self.path[leg + 1] - self.path[leg], leg, t }
    }
}
/// A ride: begun when, by whom, from which side.
#[derive(Clone, Copy)]
struct Ride { since: f32, who: Option<u8>, from: u8 }
pub struct Ferry { id: u8, r: Route, track: Track, cars: [Gc<SpriteRenderer>; 2], at: Cell<u8>, ride: Cell<Option<Ride>>, mine: Cell<bool>, gap: Cell<Option<f32>>, gap_left: Cell<f32>, jumped: Cell<bool>, spots: [Spot; 2] }
static S: MainCell<RefCell<Vec<Rc<Ferry>>>> = MainCell::new(RefCell::new(Vec::new()));
static F: Feature = Feature::new("ferry", |_| true, || {
    let d = place::map();
    if d.key == "wald" {
        add(Route { name: "canoe", picture: "task_wald_canoe.png", path: vec![v2(24.4, -9.4), v2(24.2, -3.0), v2(23.8, 6.0), v2(23.4, 10.25)], ends: [v2(22.9, -9.9), v2(20.6, 10.25)], speed: 3.6, call_speed: 6.0, rider: 0.85, icon: "task_btn_canoe.png", sound: &SPLASH, style: Style::default() });
    }
    if d.key == "park" {
        add(Route { name: "shuttle", picture: "task_park_shuttle.png", path: vec![v2(17.2, 7.9), v2(7.4, 7.9), v2(7.4, 20.9), v2(-5.2, 20.9)], ends: [v2(17.2, 5.3), v2(-4.6, 18.55)], speed: 9.0, call_speed: 14.0, rider: 0.8, icon: "task_btn_coaster.png", sound: &CLACK, style: Style::default() });
    }
}, || { let all = S.take(); for f in &all { f.end(End::Gone); } });
pub fn start() {
    place::add(&F);
    between::riders(|id| S.borrow().iter().any(|f| f.rider() == Some(id)));
    rpc::register(OP, |r, from| {
        let [sub, id, a, b] = [r.ReadByte(), r.ReadByte(), r.ReadByte(), r.ReadByte()];
        let Some(f) = S.borrow().get(id as usize).cloned() else { return };
        match sub {
            ASK if rpc::to_host() => f.asked(from, a),
            GO if rpc::from_host(from) => f.go(Some(a).filter(|a| *a != EMPTY), b.min(1)),
            AT if rpc::from_host(from) && f.ride.get().is_none() && a < 2 => { f.at.set(a); f.rest(); }
            _ => (),
        }
    });
    // who comes in the middle of a ride finds it where it is going to
    peers::on_arrival(|| if rpc::to_host() { for f in S.borrow().iter().filter(|f| !f.r.style.twin) { f.send(AT, f.ride.get().map_or(f.at.get(), |r| 1 - r.from), 0); } });
}
pub fn find(name: &str) -> Option<Rc<Ferry>> { S.borrow().iter().find(|f| f.r.name == name).cloned() }
/// For this map, as long as it stands.
pub fn add(r: Route) -> Rc<Ferry> {
    let id = S.borrow().len() as u8;
    let car = |of: &str| {
        let s = art::task(r.picture, r.style.ppu, r.style.pivot);
        if !s.alive() { return SpriteRenderer::NULL; }
        let c = place::child(place::world(), &format!("Atlas_Ferry_{}{of}", r.name), place::SHORT).add::<SpriteRenderer>();
        place::unscale(c.transform(), place::world().transform());
        c.set_sprite(s);
        place::mask(c);
        c
    };
    let cars = [Gc::new(car("")), Gc::new(if r.style.twin { car("_2") } else { SpriteRenderer::NULL })];
    let spots = [0u8, 1].map(|side| uses::spot(r.ends[side as usize], r.style.radius, r.style.label, r.icon, move || if let Some(f) = S.borrow().get(id as usize).cloned() { f.ask(side) }));
    let f = Rc::new(Ferry { id, track: Track::new(r.path.clone(), r.style.gap, r.speed), r, cars, at: Cell::new(0), ride: Cell::new(None), mine: Cell::new(false), gap: Cell::new(None), gap_left: Cell::new(-100.0), jumped: Cell::new(false), spots });
    info!("[Atlas/Ferry] {}: {:.1} s per ride", f.r.name, f.seconds());
    S.borrow_mut().push(f.clone());
    f.rest();
    TICK.wake();
    f
}

#[derive(Clone, Copy, PartialEq)]
enum End { There, CutShort, Gone }
impl Ferry {
    pub fn running(&self) -> bool { self.ride.get().is_some() }
    pub fn rider(&self) -> Option<u8> { self.ride.get().and_then(|r| r.who) }
    /// The side it came from.
    pub fn from(&self) -> u8 { self.ride.get().map_or(0, |r| r.from) }
    /// The local player sits in it.
    pub fn mine(&self) -> bool { self.mine.get() }
    pub fn elapsed(&self) -> f32 { self.ride.get().map_or(0.0, |r| engine::time() - r.since) }
    /// A whole ride with somebody in it.
    pub fn seconds(&self) -> f32 { self.track.long / self.r.speed + 2.0 * STEP }
    /// How far over the gap, in the direction of the ride.
    pub fn gap(&self) -> Option<f32> { self.gap.get() }
    pub fn end_at(&self, side: usize) -> Vector2 { self.r.ends[side] }
    /// The one that is ridden (or waits), and the other of two.
    pub fn car(&self) -> SpriteRenderer { self.cars[self.used()].get() }
    pub fn other_car(&self) -> SpriteRenderer { if self.r.style.twin { self.cars[1 - self.used()].get() } else { SpriteRenderer::NULL } }
    fn used(&self) -> usize { if self.r.style.twin && self.from() == 1 { 1 } else { 0 } }

    fn send(&self, what: u8, a: u8, b: u8) { rpc::send(OP, |w| { w.Write_Byte(what); w.Write_Byte(self.id); w.Write_Byte(a); w.Write_Byte(b); }); }
    fn blocked(&self) -> Option<String> { self.r.style.blocked.and_then(|f| guard(f).ok().flatten()) }
    pub fn ask(&self, side: u8) { let Some(me) = now::me() else { return }; if now::am_host() { self.asked(me, side); } else { self.send(ASK, side, 0); } }
    /// Host.
    fn asked(&self, who: PlayerControl, side: u8) {
        if side > 1 || !common::net::alive(who) || self.running() || now::meeting_or_exile() || who.inVent() { return; }
        let id = who.PlayerId();
        if between::riding(id) || figure::posed(id) || (who.GetTruePosition() - self.r.ends[side as usize]).magnitude() > NEAR || self.blocked().is_some() { return; }
        let here = self.r.style.twin || self.at.get() == side;
        let (who, from) = if here { (Some(id), side) } else { (None, 1 - side) };
        self.go(who, from);
        self.send(GO, who.unwrap_or(EMPTY), from);
    }
    fn go(&self, who: Option<u8>, from: u8) {
        if self.running() { self.arrive(); }
        self.ride.set(Some(Ride { since: engine::time(), who, from }));
        self.jumped.set(false);
        self.r.sound.play(air::volume(self.r.ends[from as usize], 0.45, 0.05, 18.0));
        info!("[Atlas/Ferry] {} {} from {}", self.r.name, who.map_or("called".into(), |w| format!("carries {w}")), side(from));
        self.offer();
        TICK.wake();
    }
    fn arrive(&self) { let to = 1 - self.from(); self.at.set(to); self.end(End::There); self.rest(); info!("[Atlas/Ferry] {} arrived at {}", self.r.name, side(to)); }
    fn end(&self, how: End) {
        let Some(ride) = self.ride.take() else { return };
        if let Some(p) = ride.who.and_then(now::player) {
            figure::pose(p, Vector2::ZERO, 1.0, 0.0);
            figure::solid(p, true);
            figure::stop(p);
            if let Some(m) = p.MyPhysics().live() { m.ResetAnimState(); }
        }
        if self.mine.replace(false) { if let Some(me) = now::me() {
            if how != End::Gone { me.NetTransform().RpcSnapTo(body(self.r.ends[1 - ride.from as usize])); }
            if !now::dead(me) && !now::meeting() { me.set_moveable(true); }
        } }
        self.gap.set(None);
        self.gap_left.set(-100.0);
        if how == End::CutShort { self.at.set(1 - ride.from); self.rest(); }
    }
    /// Shows it where it waits.
    fn rest(&self) {
        if self.r.style.twin { self.show(0, 0.0); self.show(1, 1.0); } else { self.show(0, self.at.get() as f32); }
        self.offer();
    }
    fn show(&self, car: usize, k: f32) -> Point {
        let p = self.track.at(k);
        let r = self.cars[car].get();
        if r.alive() {
            let (t, z) = (r.transform(), place::depth(p.at.y + 0.6));
            if self.r.style.upright { t.set_position(p.at.xy0().with_z(z)); } else { t.SetPositionAndRotation(p.at.xy0().with_z(z), Quaternion::euler_z(p.along.y.atan2(p.along.x).to_degrees())); }
            let seen = !(self.r.style.gap.is_some_and(|g| g.0 == p.leg) && p.t > 0.0 && p.t < 1.0);
            if r.enabled() != seen { r.set_enabled(seen); }
        }
        p
    }
    /// What stands on the button at the two landings.
    fn offer(&self) {
        let (runs, twin, why) = (self.running(), self.r.style.twin, self.blocked());
        for (i, s) in self.spots.iter().enumerate() {
            s.on(!runs || (twin && !self.mine.get()));
            s.ready(!runs && why.is_none());
            s.label(match &why { _ if runs => "WAIT", Some(w) => w, _ if twin || self.at.get() == i as u8 => self.r.style.label, _ => "CALL" });
        }
    }
    fn tick(&self) {
        let Some(ride) = self.ride.get() else { return };
        if frame::meeting() { info!("[Atlas/Ferry] {}: ride cut short", self.r.name); return self.end(End::CutShort); }
        let (on, way) = (engine::time() - ride.since, self.track.long / if ride.who.is_some() { self.r.speed } else { self.r.call_speed });
        if on > way + if ride.who.is_some() { 2.0 * STEP } else { 0.0 } { return self.arrive(); }
        let k = if ride.who.is_some() { ((on - STEP) / way).clamp(0.0, 1.0) } else { on / way };
        let used = self.used();
        let p = self.show(used, if ride.from == 0 { k } else { 1.0 - k });
        if self.r.style.twin { self.show(1 - used, if ride.from == 0 { 1.0 - k } else { k }); }
        let gap = self.r.style.gap.filter(|g| g.0 == p.leg && k > 0.0 && k < 1.0).map(|_| if ride.from == 0 { p.t } else { 1.0 - p.t });
        if self.gap.replace(gap).is_some() && gap.is_none() { self.gap_left.set(engine::time()); }
        // the two sides of the part of the path it is on, in the direction of the ride
        let (enter, leave) = { let (a, b) = (self.track.path[p.leg], self.track.path[p.leg + 1]); if ride.from == 0 { (a, b) } else { (b, a) } };
        if let Some(who) = ride.who.and_then(now::player) {
            if now::data(who).is_none_or(|d| d.IsDead()) {
                figure::pose(who, Vector2::ZERO, 1.0, 0.0);
                figure::solid(who, true);
                if self.mine.get() { self.mine.set(false); if !now::meeting() { who.set_moveable(true); } info!("[Atlas/Ferry] {}: the rider died on the way", self.r.name); }
            } else { self.carry(who, on, way, k, p.at, gap, enter, leave, ride.from as usize); }
        }
        if self.r.style.twin { self.offer(); }
    }
    #[allow(clippy::too_many_arguments)]
    fn carry(&self, who: PlayerControl, on: f32, way: f32, k: f32, car: Vector2, gap: Option<f32>, enter: Vector2, leave: Vector2, from: usize) {
        figure::solid(who, false);
        figure::pose(who, Vector2::ZERO, self.r.rider, 0.0);
        let (seat, side) = (self.r.style.seat, self.r.ends);
        if now::me().is_some_and(|m| m.same(who)) {
            self.mine.set(true);
            who.set_moveable(false);
            let seat = seat + match gap { None => car, Some(g) if g < 0.5 => enter, _ => leave };
            let feet = if on < STEP { Vector2::lerp(side[from], seat, smooth(on / STEP)) } else if k < 1.0 { seat } else { Vector2::lerp(seat, side[1 - from], smooth(((on - STEP - way) / STEP).clamp(0.0, 1.0))) };
            figure::put(who, body(feet));
        } else if let Some(g) = gap {
            // the way he sends jumps too, but late: he is put on the other side when it is time
            if g >= 0.7 && !self.jumped.replace(true) { who.NetTransform().SnapTo(body(leave + seat)); }
        } else if on > STEP && k < 1.0 && engine::time() - self.gap_left.get() > 0.8 {
            // under him, wherever the net shows him
            let (r, feet) = (self.car(), who.GetTruePosition() - seat);
            if r.alive() { r.transform().set_position(feet.xy0().with_z(place::depth(feet.y + 0.6))); }
        }
    }
}
fn side(i: u8) -> &'static str { if i == 0 { "A" } else { "B" } }
/// From feet to the place of a player.
fn body(feet: Vector2) -> Vector2 { feet + v2(0.0, place::feet()) }
every_frame! { TICK @8; while { F.live() && !S.borrow().is_empty() } {
    let all = S.borrow().clone();
    for f in &all {
        if f.running() { stay(); f.tick(); }
        else if f.r.style.blocked.is_some() { stay(); if frame::me().is_some_and(|m| f.r.ends.iter().any(|e| (*e - m.at).sqr_magnitude() < f.r.style.radius * f.r.style.radius)) { f.offer(); } }
    }
} }

il2::on_test! {
    // `do tormods ferry canoe 0`: walks to that side and presses the button
    "ferry" => |a| {
        let Some(f) = a.first().and_then(|n| find(n)) else { return format!("ferries {:?}", S.borrow().iter().map(|f| f.r.name).collect::<Vec<_>>()) };
        if let (Some(side), Some(me)) = (a.get(1).and_then(|n| n.parse::<u8>().ok()).filter(|n| *n < 2), now::me()) { me.NetTransform().RpcSnapTo(body(f.r.ends[side as usize])); f.ask(side); }
        format!("{} {} at {}, rider {:?}, {:.1} s", f.r.name, if f.running() { "runs" } else { "waits" }, side(f.at.get()), f.rider(), f.elapsed())
    };
}
#[cfg(test)]
#[test]
fn the_way() {
    let t = Track::new(vec![v2(0.0, 0.0), v2(4.0, 0.0), v2(100.0, 0.0), v2(100.0, 4.0)], Some((1, 1.0)), 2.0);
    assert_eq!((t.long, t.at(0.0).at, t.at(1.0).at), (10.0, v2(0.0, 0.0), v2(100.0, 4.0)));
    let half = t.at(0.5);
    assert_eq!((half.leg, half.t), (1, 0.5));
    assert_eq!((t.at(0.2).at, t.at(0.8).along, t.at(9.0).at), (v2(2.0, 0.0), v2(0.0, 4.0), v2(100.0, 4.0)));
    let plain = Track::new(vec![v2(0.0, 0.0), v2(3.0, 4.0)], None, 2.0);
    assert_eq!((plain.long, plain.at(0.5).at), (5.0, v2(1.5, 2.0)));
}
