//! Three plants want different amounts: fill the can at the tap and pour until the wet earth reaches the line.
use crate::{parts::*, shapes::{sign, *}};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const POURS: f32 = 0.42;
const FILLS: f32 = 0.7;
/// What the can loses for one pot of earth.
const USES: f32 = 0.6;
const NEAR: f32 = 0.07;
const TAP: Vector2 = v2(-2.55, 1.15);
const HOME: Vector2 = v2(-2.45, -0.75);
const POTS: [f32; 3] = [-0.75, 0.85, 2.45];
const LOW: f32 = -1.35;
const EARTH: f32 = -1.71;
const DEEP: f32 = 0.52;
const NEEDS: [f32; 3] = [0.32, 0.58, 0.84];
const WATER: Color = Color::new(0.45, 0.72, 1.0, 0.9);
const DONE: Color = Color::rgb(0.45, 0.95, 0.5);
const TANK: Form = Form { soft: true, ..Form::round(0.045).lying() };
#[derive(Default)]
struct Pot { plant: Thing, pot: Thing, earth: Fill, line: Vec<Paint>, need: f32, wet: f32, right: bool, bounce: f32, shakes: f32 }
/// The pot the spout of the can is over.
fn over(can: Vector2) -> Option<usize> { let s = can + v2(0.62, 0.12); (0..3).find(|i| (s.x - POTS[*i]).abs() < 0.55 && s.y > LOW + 0.2 && s.y < LOW + 2.6) }
fn below_tap(can: Vector2) -> bool { (can.x - TAP.x - 0.1).abs() < 0.6 && can.y < TAP.y - 0.4 }
#[derive(Default)]
pub struct Watering { pots: Vec<Pot>, can: Thing, water: Thing, tap: Stream, pour: Stream, spill: Puffs, drops: Puffs, head: Head, at: Vector2, tilt: f32, level: f32, full: bool, over: Option<usize>, since: f32, drag: Option<Vector2>, clock: f32, errors: u32, #[cfg(feature = "play")] step: u8, #[cfg(feature = "play")] pause: f32 }
impl Watering {
    fn release(&mut self) {
        let Some(p) = self.over.take().map(|i| &mut self.pots[i]) else { return };
        if p.right || (p.wet - p.need).abs() > NEAR { return; }
        (p.right, p.wet, p.bounce) = (true, p.need, 1.0);
        for l in &mut p.line { l.set(DONE); }
        if self.done() { self.at = HOME; }
    }
}
impl Mechanic for Watering {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, WALD, "task_measure_scene.png", "FILL THE CAN AT THE TAP");
        for (i, n) in shuffled(3).into_iter().enumerate() {
            let at = v2(POTS[i], LOW);
            let plant = held(k, root, &format!("task_measure_plant{i}.png"), at + v2(0.0, 0.45), 2, v2(0.5, 0.05));
            shadow(k, root, at + v2(0.04, -0.5), 1.1, 0.2, 2, 0.35);
            let pot = thing(k, "task_measure_pot.png", at, 4);
            if k.has("task_measure_window.png") { k.sprite(pot.o(), "task_measure_window.png", Vector2::ZERO, 5); }
            let earth = Fill::new(k, pot.o(), "task_measure_wet.png", v2(0.0, -0.5), 6, (14, 66), Color::WHITE);
            let y = EARTH + DEEP * (1.0 - NEEDS[n]);
            let half = lerp(0.24, 0.31, 1.0 - NEEDS[n]) + 0.17;
            let arrow = |side: f32| sign(k, root, v2(at.x + half * side, y), Sign::Arrow, 0.26, CREAM, 7);
            let line = [pill(k, root, v2(at.x, y), v2(half * 2.0 - 0.1, 0.06), CREAM, 7, 0.03), arrow(-1.0), arrow(1.0)];
            aim(line[2].transform(), 180.0);
            self.pots.push(Pot { plant, pot, earth, line: line.map(Paint::new).into(), need: NEEDS[n], ..Pot::default() });
        }
        k.sprite(root, "task_measure_tap.png", TAP, 3);
        self.tap = Stream::new(k, WATER, 0.1, 2, 4);
        self.at = HOME;
        self.can = thing(k, "task_measure_can.png", HOME, 9);
        pill(k, self.can.o(), v2(-0.16, -0.18), v2(0.6, 0.17), Color::rgb(0.16, 0.2, 0.26), 10, 0.085);
        self.water = Thing::new(plate_of(k, self.can.o(), v2(-0.43, -0.18), v2(0.54, 0.09), WATER, 11, TANK)).hidden();
        self.pour = Stream::new(k, WATER, 0.09, 3, 10);
        self.spill = puffs(k, 10, WATER, 8, Vector2::ZERO, [0.45, -0.3, 0.14, 0.0]);
        self.drops = puffs(k, 8, Color::new(0.75, 0.88, 1.0, 0.9), 8, Vector2::ZERO, [0.1, 0.12, 0.07, 0.0]);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let done = self.done();
        self.clock += i.dt;
        self.spill.tick(i.dt);
        self.drops.tick(i.dt);
        self.head.tick(k, i.dt, if done { "ALL WATERED" } else if self.full { "WATER TO THE LINE" } else { "FILL THE CAN AT THE TAP" });
        for (n, p) in self.pots.iter_mut().enumerate() {
            less(&mut p.bounce, i.dt * 2.0);
            less(&mut p.shakes, i.dt * 2.5);
            let s = 0.12 * (p.bounce * core::f32::consts::TAU).sin() * p.bounce;
            p.plant.stretch(1.0 + s, 1.0 + s * 1.5);
            p.pot.put(v2(POTS[n], LOW) + shake(p.shakes, self.clock, 0.06));
            p.earth.range(1.0 - p.wet.min(1.0), 1.0);
            p.earth.paint(Color::lerp(Color::WHITE, Color::rgb(0.55, 0.65, 1.0), p.shakes));
        }
        self.tap.on(false);
        self.pour.on(false);
        self.drops.rate = 0.0;
        self.can.put(self.at);
        if done { self.tilt = towards(self.tilt, 0.0, i.dt * 260.0); self.can.aim(self.tilt); return; }
        let before = self.level;
        let turns = self.drag.is_none() && i.down && i.at.distance(TAP) < 0.55;
        if turns {
            let from = TAP + v2(0.1, -0.3);
            self.tap.on(true);
            self.tap.fall(from, v2(from.x, (from.y - 0.1).min(self.at.y + 0.35)), 0.0, 0.012, self.clock);
            if below_tap(self.at) { self.level = (self.level + FILLS * i.dt).min(1.0); self.full |= self.level >= 1.0; }
        }
        if i.pressed && !turns && i.at.distance(self.at) < 0.6 { self.drag = Some(self.at - i.at); }
        if !i.down { if self.drag.take().is_some() { self.release(); } self.over = None; }
        if let Some(off) = self.drag { let p = i.at + off; self.at = v2(p.x.clamp(-2.9, 2.6), p.y.clamp(-1.3, 1.6)); }
        else if !below_tap(self.at) && over(self.at).is_none() { self.at = self.at.move_towards(HOME, i.dt * 6.0); }
        let pot = self.drag.and_then(|_| over(self.at)).filter(|p| !self.pots[*p].right);
        if pot != self.over { self.release(); self.since = 0.0; } else { self.since += i.dt; }
        self.over = pot;
        let pours = pot.filter(|_| self.level > 0.0 && self.since > 0.15);
        self.tilt = towards(self.tilt, if pours.is_some() { -38.0 } else { 0.0 }, i.dt * 260.0);
        self.can.put(self.at);
        self.can.aim(self.tilt);
        if let Some(n) = pours {
            let (s, c) = self.tilt.to_radians().sin_cos();
            let spout = self.at + v2(0.5 * c - 0.27 * s, 0.5 * s + 0.27 * c);
            let land = v2((spout.x + 0.2).clamp(POTS[n] - 0.28, POTS[n] + 0.28), LOW + 0.4);
            self.pour.on(true);
            self.pour.fall(spout, land, 0.22, 0.012, self.clock);
            (self.drops.from, self.drops.rate) = (land, 9.0);
            less(&mut self.level, i.dt * POURS * USES);
            let p = &mut self.pots[n];
            p.wet += POURS * i.dt;
            if p.wet > p.need + NEAR {
                (p.wet, p.shakes) = (0.0, 1.0);
                self.errors += 1;
                burst(&mut self.spill, v2(POTS[n], LOW + 0.4), 60.0, 0.15);
                self.head.note(k, "OVERFLOW! START AGAIN", 1.3);
                (self.drag, self.over) = (None, None);
            }
            if self.level <= 0.0 { self.full = false; self.head.note(k, "CAN IS EMPTY", 1.4); }
        }
        if self.level != before { self.water.on(self.level > 0.01); resize(self.water.r(), v2((self.level * 0.54).max(0.002), 0.09), TANK); }
    }
    fn progress(&self) -> f32 { self.pots.iter().map(|p| if p.right { 1.0 } else { (p.wet / p.need).min(1.0) * 0.9 }).sum::<f32>() / 3.0 }
    fn done(&self) -> bool { !self.pots.is_empty() && self.pots.iter().all(|p| p.right) }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        let hand = self.at - self.drag.unwrap_or_default();
        self.pause += dt;
        if self.pause < 0.3 { return (hand, false); }
        let Some(n) = self.pots.iter().position(|p| !p.right) else { return (hand, false) };
        let p = &self.pots[n];
        match self.step {
            0 => { if self.level >= 1.0 { (self.step, self.pause) = (1, 0.0); } return (TAP, true); }
            1 if self.level < (p.need - p.wet) * USES + 0.05 => self.step = 3,
            1 => self.step = 2,
            2 if self.over == Some(n) => {
                if p.wet < p.need - 0.02 { return (hand, true); }
                (self.step, self.pause) = (1, 0.0);
                return (hand, false);
            }
            2 => return (hand.move_towards(v2(POTS[n] - 0.62, LOW + 1.4), dt * 7.0), true),
            _ if self.drag.is_some() && below_tap(self.at) => { (self.step, self.pause) = (0, 0.0); return (hand, false); }
            _ => return (hand.move_towards(TAP + v2(0.1, -1.3), dt * 7.0), true),
        }
        (hand, false)
    }
}
#[test]
fn where_the_can_is() {
    assert_eq!((over(v2(POTS[1] - 0.62, 0.0)), over(HOME)), (Some(1), None));
    assert!(below_tap(HOME) && !below_tap(v2(0.0, 0.0)) && !below_tap(TAP));
    assert!((NEEDS.iter().sum::<f32>() * USES - 1.044).abs() < 1e-4, "one can is not quite enough");
}
