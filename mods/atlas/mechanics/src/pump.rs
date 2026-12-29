//! Forest Station: pumping water in time with the lamp. Too fast shakes the needle, too slow gives half as much.
use crate::tools::{aim, Paint};
use atlas_base::prelude::*;
use games::Input;

const STAGES: usize = 3;
const GAIN: f32 = 1.0 / 6.0;
const BEAT: f32 = 0.7;
const UP: f32 = 22.0;
const DOWN: f32 = -28.0;
const PIVOT: Vector2 = v2(-1.4, 1.42);

/// Without a picture: when he pressed the lever down and what it brought.
#[derive(Default)]
struct Water { p: f32, stage: usize, since: f32, first: bool, errors: u32 }
enum Stroke { Weak, Bad, Good, Full }
impl Water {
    fn stroke(&mut self) -> Stroke {
        let pause = core::mem::take(&mut self.since);
        let s = if core::mem::take(&mut self.first) || pause > 1.05 { self.p += GAIN * 0.5; Stroke::Weak }
            else if pause < 0.42 { self.p = (self.p - 0.18).max(0.0); self.errors += 1; Stroke::Bad }
            else { self.p += GAIN; Stroke::Good };
        if self.p < 1.0 { return s; }
        (self.p, self.first) = (0.0, true);
        self.stage += 1;
        Stroke::Full
    }
    fn tick(&mut self, dt: f32) { self.since += dt; if self.since > 1.3 { self.p = (self.p - 0.1 * dt).max(0.0); } }
}
#[derive(Default)]
pub struct Pump { handle: Gc<Transform>, needle: Gc<Transform>, gauge: Paint, water: Paint, beat: Paint, lamps: Vec<Gc<SpriteRenderer>>, w: Water, angle: f32, shown: f32, red: f32, wet: f32, clock: f32, held: bool, armed: bool }
impl Pump { pub fn new() -> Self { Pump { w: Water { since: 99.0, first: true, ..Water::default() }, angle: UP, armed: true, ..Pump::default() } } }
fn tip(angle: f32) -> Vector2 { let a = angle.to_radians(); PIVOT + v2(a.cos(), a.sin()) * 2.66 }
fn towards(from: f32, to: f32, by: f32) -> f32 { from + (to - from).clamp(-by, by) }
impl Pump {
    fn show(&mut self) {
        aim(self.handle.get(), self.angle);
        aim(self.needle.get(), 210.0 - self.shown * 240.0 + (self.clock * 70.0).sin() * 6.0 * self.red);
        self.gauge.set(Color::lerp(Color::WHITE, Color::rgb(1.0, 0.55, 0.5), self.red));
        self.water.set(Color::WHITE.alpha(self.wet.clamp(0.0, 1.0)));
        self.beat.set(Color::new(1.0, 0.75, 0.3, if self.w.since % BEAT / BEAT < 0.18 { 1.0 } else { 0.25 }));
    }
}
impl Mechanic for Pump {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let gauge = v2(2.3, 1.1);
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_pump_body.png", v2(-1.4, -0.1), 2);
        self.water = Paint::new(k.sprite_at(root, "task_water.png", 100.0, v2(-0.24, 0.05), 1, v2(10.0 / 140.0, 1.0 - 12.0 / 180.0)));
        self.handle = Gc::new(k.sprite_at(root, "task_pump_handle.png", 100.0, PIVOT, 3, v2(24.0 / 320.0, 0.5)).transform());
        let face = k.sprite(root, "task_gauge.png", gauge, 2);
        self.gauge = Paint::new(face);
        self.needle = Gc::new(k.sprite_at(root, "task_needle.png", 100.0, gauge, 3, v2(8.0 / 120.0, 0.5)).transform());
        face.transform().set_localScale(Vector3::ONE * 0.82);
        self.needle.set_localScale(Vector3::ONE * 0.82);
        self.lamps = (0..STAGES).map(|i| Gc::new(k.sprite(root, "task_lamp_off.png", v2(1.0 + i as f32 * 0.8, -1.65), 2))).collect();
        let beat = k.sprite(root, "task_lamp_on.png", v2(0.2, -1.65), 2);
        self.beat = Paint::new(beat);
        beat.transform().set_localScale(Vector3::ONE * 0.7);
        self.show();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.w.tick(i.dt);
        self.clock += i.dt;
        if i.pressed { let t = tip(self.angle); self.held = kit::to_segment(i.at, Vector2::lerp(PIVOT, t, 0.35), t) < 0.45; }
        self.held &= i.down;
        let d = i.at - PIVOT;
        self.angle = if self.held { towards(self.angle, d.y.atan2(d.x.max(0.3)).to_degrees().clamp(DOWN, UP), 600.0 * i.dt) } else { towards(self.angle, UP, 160.0 * i.dt) };
        if self.angle >= UP - 6.0 { self.armed = true; }
        // the last lamp is lit: nothing left to pump
        if self.armed && self.angle <= DOWN + 3.0 && !self.done() {
            self.armed = false;
            match self.w.stroke() {
                Stroke::Weak => self.wet = 0.35,
                Stroke::Bad => self.red = 1.0,
                Stroke::Good => self.wet = 0.8,
                Stroke::Full => { (self.wet, self.shown) = (1.4, 0.0); self.lamps[self.w.stage - 1].set_sprite(k.picture("task_lamp_on.png")); }
            }
        }
        self.red = (self.red - i.dt * 2.5).max(0.0);
        self.wet = (self.wet - i.dt * 2.2).max(0.0);
        self.shown = towards(self.shown, self.w.p, i.dt * 1.6);
        self.show();
    }
    fn progress(&self) -> f32 { (self.w.stage as f32 + self.w.p) / STAGES as f32 }
    fn done(&self) -> bool { self.w.stage >= STAGES }
    fn errors(&self) -> u32 { self.w.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) {
        let ph = self.clock % BEAT;
        if ph >= 0.3 { return (tip(UP), false); }
        let t = tip(UP + (DOWN - 8.0 - UP) * (ph / 0.25).min(1.0));
        (t - (t - PIVOT).normalized() * 0.2, ph > 0.02)
    }
}
#[test]
fn in_time() {
    let mut w = Water { p: 0.0, stage: 0, since: 99.0, first: true, errors: 0 };
    let mut go = |pause: f32| { w.tick(pause); w.stroke(); (w.p, w.stage, w.errors) };
    assert_eq!(go(5.0).0, GAIN * 0.5, "the first one is half as good");
    for _ in 0..5 { go(0.7); }
    assert_eq!(go(0.7), (0.0, 1, 0));
    go(0.7);
    assert_eq!(go(0.2), (0.0, 1, 1), "too fast");
    assert!((go(1.2).0 - GAIN * 0.5).abs() < 1e-5, "too slow");
}
