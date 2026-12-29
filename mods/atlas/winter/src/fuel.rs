//! Fuel for the generator: pump the can full, then hold it so that the jet meets the funnel of the shaking machine.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const FUEL: Color = Color::rgb(0.95, 0.68, 0.15);
const STROKES: usize = 6;
const TOP: f32 = 1.55;
const DEEP: f32 = 0.42;
/// How far the frozen handle can be moved.
const STUCK: f32 = 0.16;
const PUMP: Vector2 = v2(-1.35, -0.25);
const CAN: Vector2 = v2(-1.04, -1.25);
const SPOUT: Vector2 = v2(-0.75, -0.22);
const GAUGE: Vector2 = v2(2.85, -0.35);
const TALL: f32 = 2.3;
const COLUMN: Form = Form::round(0.12).standing();
#[derive(Default, Clone, Copy, PartialEq)]
enum Ice { #[default] Whole, Cracked, Gone }
#[derive(Default)]
pub struct Pump { handle: Thing, ice: Thing, can: Thing, fill: Thing, gush: Stream, head: Head, shards: Puffs, spray: Puffs, frozen: Ice, y: f32, shown: f32, flows: f32, rattle: f32, clock: f32, since: f32, held: bool, armed: bool, strokes: usize, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for Pump {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, WALD, "task_handpump_scene.png", "PUMP TO FILL THE CAN");
        (self.y, self.armed) = (TOP, true);
        self.handle = held(k, root, "task_handpump_handle.png", v2(PUMP.x, TOP), 2, v2(0.5, 0.88));
        k.sprite(root, "task_handpump_pump.png", PUMP, 3);
        self.ice = thing(k, "task_handpump_ice.png", PUMP + v2(0.0, 0.72), 4);
        self.gush = Stream::new(k, FUEL, 0.12, 2, 5);
        self.can = thing(k, "task_handpump_can.png", CAN, 5);
        pill(k, root, GAUGE, v2(0.66, TALL + 0.36), Color::rgb(0.78, 0.62, 0.32), 2, 0.2);
        pill(k, root, GAUGE, v2(0.4, TALL + 0.06), Color::rgb(0.14, 0.16, 0.19), 3, 0.16);
        self.fill = Thing::new(plate_of(k, root, GAUGE + v2(0.0, -TALL / 2.0 + 0.01), v2(0.3, 0.02), FUEL, 4, COLUMN)).hidden();
        for i in 1..STROKES { plate_of(k, root, GAUGE + v2(0.27, TALL * (i as f32 / STROKES as f32 - 0.5)), v2(0.14, 0.045), Color::rgb(0.3, 0.22, 0.12), 4, Form::soft(0.02)); }
        pill(k, root, GAUGE + v2(0.0, TALL / 2.0 - 0.02), v2(0.74, 0.08), Color::rgb(0.45, 0.92, 0.5), 5, 0.04);
        plate_of(k, root, GAUGE - v2(0.1, 0.0), v2(0.05, TALL - 0.3), Color::new(1.0, 1.0, 1.0, 0.25), 6, Form::soft(0.025));
        self.shards = puffs(k, 12, Color::new(0.85, 0.95, 1.0, 0.95), 6, PUMP + v2(0.0, 0.72), [0.4, 0.5, 0.14, 0.0]);
        self.spray = puffs(k, 6, Color::new(1.0, 1.0, 1.0, 0.35), 6, CAN + v2(0.2, 0.85), [0.2, 0.5, 0.3, 0.0]);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        less(&mut self.rattle, i.dt * 3.0);
        less(&mut self.flows, i.dt * 2.2);
        self.shards.tick(i.dt);
        self.spray.rate = if self.flows > 0.0 { 6.0 } else { 0.0 };
        self.spray.tick(i.dt);
        let level = self.strokes as f32 / STROKES as f32;
        if self.shown != level { self.shown = towards(self.shown, level, i.dt * 1.2); self.fill.on(true); resize(self.fill.r(), v2(0.3, (self.shown * TALL - 0.02).max(0.02)), COLUMN); }
        self.gush.on(self.flows > 0.0);
        if self.flows > 0.0 { self.gush.width(0.06 + self.flows * 0.08); self.gush.fall(SPOUT, SPOUT + v2(0.06, -0.34), 0.05, 0.01, self.clock); }
        if self.done() {
            self.since += i.dt;
            self.can.put(CAN + v2(0.0, (self.clock * 9.0).sin().abs() * 0.05 * (1.2 - self.since).clamp(0.0, 1.0)));
            self.y = towards(self.y, TOP, i.dt * 4.0);
        } else {
            if i.pressed && i.at.distance(v2(PUMP.x, self.y)) < 0.6 {
                self.held = true;
                if self.frozen == Ice::Cracked { self.frozen = Ice::Gone; self.ice.on(false); burst(&mut self.shards, PUMP + v2(0.0, 0.72), 90.0, 0.12); }
            }
            if !i.down && core::mem::take(&mut self.held) && self.frozen == Ice::Whole && self.y < TOP - 0.02 { self.frozen = Ice::Cracked; }
            let low = if self.frozen == Ice::Gone { DEEP } else { TOP - STUCK };
            self.y = if self.held { towards(self.y, i.at.y.clamp(low, TOP), i.dt * 14.0) } else { towards(self.y, TOP, i.dt * 5.0) };
            if self.held && self.frozen != Ice::Gone && i.at.y < low - 0.2 { self.rattle = 1.0; }
            if self.y >= TOP - 0.12 { self.armed = true; }
            if self.armed && self.frozen == Ice::Gone && self.y <= DEEP + 0.08 { self.armed = false; self.strokes += 1; self.flows = 1.0; }
        }
        self.head.tick(k, i.dt, if self.done() { "CAN IS FULL" } else if self.frozen == Ice::Cracked { "FROZEN! PULL AGAIN" } else { "PUMP TO FILL THE CAN" });
        let s = shake(self.rattle, self.clock, 0.06).x;
        self.handle.put(v2(PUMP.x + s, self.y));
        self.ice.put(PUMP + v2(s * 0.5, 0.72));
    }
    fn progress(&self) -> f32 { if self.done() { 1.0 } else { self.shown } }
    fn done(&self) -> bool { self.strokes >= STROKES }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        let p = v2(PUMP.x, TOP);
        if self.script.is_empty() { self.script.drag(p, v2(PUMP.x, DEEP - 0.4), 0.22).wait(p, 0.28); }
        self.script.next(dt)
    }
}

const RATE: f32 = 0.3;
const LEAST: f32 = 28.0;
const MOST: f32 = 95.0;
const HAND: Vector2 = v2(-2.15, 0.15);
const MACHINE: Vector2 = v2(1.45, -1.05);
const RIM: f32 = 0.22;
/// How long the jet may miss the funnel before it counts.
const GRACE: f32 = 0.45;
const TANK: Form = Form::round(0.06).lying();
fn lands(tilt: f32) -> f32 { -1.1 + (tilt - LEAST) / (MOST - LEAST) * 4.0 }
/// How the machine jumps, before the tank is full.
fn jumps(t: f32) -> Vector2 { v2(0.55 * (t * 1.25).sin() + 0.16 * (t * 3.9 + 1.0).sin(), 0.03 * (t * 41.0).sin()) }
/// Where the mouse has to be for this tilt, and back.
#[cfg(any(test, feature = "play"))]
fn mouse_for(tilt: f32) -> f32 { HAND.x + (tilt - LEAST + 8.0) / (MOST - LEAST + 16.0) * 4.6 }
fn tilt_for(x: f32) -> f32 { (LEAST - 8.0 + (x - HAND.x) / 4.6 * (MOST - LEAST + 16.0)).clamp(0.0, MOST) }
#[derive(Default)]
pub struct Funnel { can: Thing, machine: Thing, funnel: Thing, puddle: [Thing; 2], tank: Thing, jet: Stream, splash: Puffs, head: Head, tilt: f32, level: f32, spilled: f32, missed: f32, told: bool, red: f32, clock: f32, errors: u32 }
impl Mechanic for Funnel {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, WALD, "task_funnel_scene.png", "HOLD AND TILT INTO THE FUNNEL");
        self.puddle = [(v2(0.3, -1.88), 0.18, Color::new(0.7, 0.46, 0.08, 0.85)), (v2(0.22, -1.86), 0.06, Color::new(1.0, 0.85, 0.45, 0.7))].map(|(p, h, c)| Thing::new(plate_of(k, root, p, v2(0.02, h), c, 2, Form::soft(h * 0.5))).hidden());
        self.machine = thing(k, "task_funnel_generator.png", MACHINE, 2);
        self.funnel = thing(k, "task_funnel_funnel.png", MACHINE + v2(0.0, 1.0), 3);
        pill(k, self.machine.o(), v2(-0.2, -0.2), v2(1.04, 0.24), Color::rgb(0.16, 0.17, 0.19), 4, 0.12);
        self.tank = Thing::new(plate_of(k, self.machine.o(), v2(-0.65, -0.2), v2(0.02, 0.12), FUEL, 5, TANK)).hidden();
        self.can = held(k, root, "task_funnel_can.png", HAND, 6, v2(0.3, 0.2));
        self.jet = Stream::new(k, FUEL, 0.11, 4, 8);
        self.splash = puffs(k, 8, FUEL.alpha(0.9), 7, Vector2::ZERO, [0.12, 0.35, 0.12, 0.0]);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let done = self.done();
        self.clock += i.dt;
        less(&mut self.red, i.dt * 2.5);
        self.splash.tick(i.dt);
        self.head.tick(k, i.dt, if done { "TANK IS FULL" } else { "HOLD AND TILT INTO THE FUNNEL" });
        let j = if done { v2((self.clock * 50.0).sin() * 0.015, 0.0) } else { jumps(self.clock) };
        self.machine.put(MACHINE + j);
        self.funnel.put(MACHINE + v2(0.0, 1.0) + j);
        self.puddle[0].paint(Color::new(0.7, 0.46 * (1.0 - self.red * 0.4), 0.08, 0.85));
        self.tilt = towards(self.tilt, if done || !i.down { 0.0 } else { tilt_for(i.at.x) }, i.dt * 220.0);
        self.can.aim(-self.tilt);
        let pours = !done && self.tilt >= LEAST;
        self.jet.on(pours);
        self.splash.rate = 0.0;
        if !pours { (self.missed, self.told) = (0.0, false); return; }
        let x = lands(self.tilt);
        let hits = (x - MACHINE.x - j.x).abs() <= 0.3;
        let turn = (-self.tilt).to_radians();
        let from = HAND + v2(0.58 * turn.cos() - 1.07 * turn.sin(), 0.58 * turn.sin() + 1.07 * turn.cos());
        let end = if hits { v2(x, RIM + j.y) } else { v2(x + (x - from.x) * 0.25, -1.95) };
        let lift = 0.42 * (1.0 + 0.04 * (self.clock * 23.0).sin());
        self.jet.draw(|k| Vector2::lerp(from, end, k) + v2(0.0, lift * 4.0 * k * (1.0 - k)));
        self.splash.from = end;
        self.splash.rate = if hits { 22.0 } else { 14.0 };
        if hits {
            (self.missed, self.told) = (0.0, false);
            self.level = (self.level + RATE * i.dt).min(1.0);
            self.tank.on(true);
            resize(self.tank.r(), v2((self.level * 0.9).max(0.02), 0.12), TANK);
            if self.done() { self.jet.on(false); self.splash.rate = 0.0; }
            return;
        }
        self.missed += i.dt;
        self.spilled = (self.spilled + i.dt * 0.25).min(1.0);
        for (p, (w, h)) in self.puddle.iter_mut().zip([(2.4, 0.18), (1.2, 0.06)]) { p.on(true); resize(p.r(), v2((self.spilled * w).max(0.02), h), Form::soft(h * 0.5)); }
        if self.missed > GRACE && !core::mem::replace(&mut self.told, true) { self.errors += 1; self.red = 1.0; self.head.note(k, "MISSED THE FUNNEL", 1.2); }
    }
    fn progress(&self) -> f32 { self.level }
    fn done(&self) -> bool { self.level >= 1.0 }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) {
        let x = MACHINE.x + jumps(self.clock + 0.08).x;
        (v2(mouse_for(LEAST + (x + 1.1) / 4.0 * (MOST - LEAST)), 0.0), self.clock > 0.4)
    }
}
#[test]
fn the_jet_reaches_the_funnel() {
    for t in [30.0, 50.0, 90.0] { assert!((tilt_for(mouse_for(t)) - t).abs() < 1e-3); }
    let reach = lands(LEAST)..=lands(MOST);
    for t in 0..600 { assert!(reach.contains(&(MACHINE.x + jumps(t as f32 * 0.1).x))); }
}
