//! Keep something in the green for three seconds: three drifting needles that one pushes back, or a wheel that follows a slider late.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const BAND: f32 = 0.14;
const NEED: f32 = 3.0;
const LIT: Color = Color::rgb(0.6, 1.0, 0.6);
/// How long everything has been right, and the seconds that are left.
#[derive(Default)]
struct Stay { held: f32, says: Say }
impl Stay {
    fn new(k: &Kit, at: Vector2) -> Stay { Stay { held: 0.0, says: Say::new(k.text(k.root.get(), at, "", 2.4, LIT, 3)) } }
    fn tick(&mut self, dt: f32, right: bool, loss: f32) {
        self.held = if right { self.held + dt } else { (self.held - dt * loss).max(0.0) };
        if self.held > 0.05 { let left = (NEED - self.held).ceil() as i64; self.says.number(left, || left.to_string()); } else { self.says.words(""); }
    }
    fn full(&self) -> bool { self.held >= NEED }
}
fn needle(k: &Kit, at: Vector2, size: f32, order: i32) -> Gc<Transform> {
    let t = k.sprite_at(k.root.get(), "task_needle.png", 100.0, at, order, v2(8.0 / 120.0, 0.5)).transform();
    grow(t, size);
    Gc::new(t)
}
#[derive(Default)]
struct Drift { value: f32, way: f32, needle: Gc<Transform>, button: Vector2 }
#[derive(Default)]
pub struct Climate { l: Vec<Drift>, stay: Stay, #[cfg(feature = "play")] pause: f32 }
fn inside(v: f32) -> bool { (v - 0.5).abs() < BAND }
/// A push towards the middle, a little beyond it at most.
fn push(v: f32) -> f32 { let d = 0.5 - v; if d > 0.0 { v + (d + 0.05).min(0.2) } else { v - (0.05 - d).min(0.2) } }
impl Mechanic for Climate {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_steel_panel.png", Vector2::ZERO, 0);
        for (i, label) in ["TEMP", "HUMIDITY", "LIGHT"].into_iter().enumerate() {
            let at = v2(-2.2 + i as f32 * 2.2, 0.55);
            let button = v2(at.x, -1.45);
            grow(k.sprite(root, "task_gauge_band.png", at, 1).transform(), 0.68);
            grow(k.sprite(root, "task_button.png", button, 1).transform(), 0.8);
            k.text(root, v2(at.x, -0.72), label, 1.9, Color::WHITE, 3);
            let value = if sign() < 0.0 { roll(0.08, 0.3) } else { roll(0.7, 0.92) };
            self.l.push(Drift { value, way: if value < 0.5 { -1.0 } else { 1.0 }, needle: needle(k, at, 0.68, 2), button });
        }
        self.stay = Stay::new(k, v2(0.0, 2.05));
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        let done = self.done();
        for d in &mut self.l {
            if !done { d.value = (d.value + d.way * if inside(d.value) { 0.035 } else { 0.07 } * i.dt).clamp(0.0, 1.0); }
            if Random::value() < i.dt * 0.15 { d.way = -d.way; }
            if i.pressed && !done && i.at.distance(d.button) < 0.45 { d.value = push(d.value); d.way = -d.way; }
            aim(d.needle.get(), 210.0 - d.value * 240.0);
        }
        if !done { self.stay.tick(i.dt, self.l.iter().all(|d| inside(d.value)), 0.5); }
    }
    fn progress(&self) -> f32 { self.stay.held / NEED }
    fn done(&self) -> bool { self.stay.full() }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.pause -= dt;
        let worst = self.l.iter().max_by(|a, b| (a.value - 0.5).abs().total_cmp(&(b.value - 0.5).abs())).filter(|d| self.pause <= 0.0 && (d.value - 0.5).abs() > 0.07);
        let Some(d) = worst else { return (v2(0.0, 2.0), false) };
        self.pause = 0.2;
        (d.button, true)
    }
}
#[test]
fn pushing() { assert!((push(0.1) - 0.3).abs() < 1e-6 && (push(0.45) - 0.55).abs() < 1e-6 && (push(0.9) - 0.7).abs() < 1e-6 && (push(0.52) - 0.45).abs() < 1e-6); }

const TRACK: Vector2 = v2(-2.7, -0.1);
const LONG: f32 = 3.8;
fn knob(s: f32) -> Vector2 { TRACK + v2(0.0, (s - 0.5) * LONG) }
#[derive(Default)]
pub struct Align { look: [&'static str; 3], knob: Gc<Transform>, needle: Gc<Transform>, wheel: Gc<Transform>, stay: Stay, set: f32, now: f32, goal: f32, angle: f32, drag: bool, #[cfg(feature = "play")] script: kit::Script }
impl Align { pub fn new(panel: &'static str, wheel: &'static str, label: &'static str) -> Self { Align { look: [panel, wheel, label], ..Default::default() } } }
impl Mechanic for Align {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let gauge = v2(2.35, 0.95);
        k.sprite(root, self.look[0], Vector2::ZERO, 0);
        k.sprite(root, "task_slider_track.png", TRACK, 1);
        self.knob = Gc::new(k.sprite(root, "task_slider_knob.png", knob(0.0), 3).transform());
        self.wheel = Gc::new(k.sprite(root, self.look[1], v2(0.15, -0.2), 1).transform());
        grow(self.wheel.get(), 0.95);
        grow(k.sprite(root, "task_gauge_band.png", gauge, 2).transform(), 0.62);
        self.needle = needle(k, gauge, 0.62, 3);
        k.text(root, v2(2.35, -0.25), self.look[2], 2.0, Color::WHITE, 3);
        self.stay = Stay::new(k, v2(2.35, -0.75));
        self.goal = roll(0.35, 0.8);
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.drag |= i.pressed && i.at.distance(knob(self.set)) < 0.5;
        self.drag &= i.down;
        if self.drag && !self.done() { self.set = part(i.at.y, knob(0.0).y, knob(1.0).y); put(self.knob.get(), knob(self.set)); }
        self.now += (self.set - self.now) * (1.3 * i.dt).min(1.0);
        self.angle = (self.angle - self.now * 900.0 * i.dt) % 360.0;
        aim(self.wheel.get(), self.angle);
        aim(self.needle.get(), 90.0 - ((self.now - self.goal) * 240.0).clamp(-120.0, 120.0));
        if !self.done() { self.stay.tick(i.dt, (self.now - self.goal).abs() < BAND, 0.7); }
    }
    fn progress(&self) -> f32 { self.stay.held / NEED }
    fn done(&self) -> bool { self.stay.full() }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { self.script.drag(knob(self.set), knob(self.goal), 0.5).wait(knob(self.goal), NEED + 2.5); }
        self.script.next(dt)
    }
}
