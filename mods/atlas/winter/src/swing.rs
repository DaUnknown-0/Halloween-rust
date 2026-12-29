//! The cabin swings in the wind: pull against it and keep it in the green for three seconds.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const ROPE: f32 = 2.3;
const CALM: f32 = 0.3;
const HOLDS: f32 = 3.0;
const BAND: f32 = 3.2;
const WIDE: f32 = 1.9;
const HOOK: Vector2 = v2(0.0, 1.62);
const HAND: f32 = 2.4;
/// How far the cabin is from the middle and how fast it goes.
#[derive(Default, Clone, Copy)]
struct Pendulum { x: f32, v: f32 }
impl Pendulum {
    fn calm(self) -> bool { self.x.abs() <= CALM }
    /// `hand`: where the mouse pulls it to. `rests`: nothing moves it any more.
    fn tick(&mut self, dt: f32, hand: Option<f32>, rests: bool) {
        let mut a = if rests { -6.0 * self.x - 3.0 * self.v } else { -1.4 * self.x - 0.15 * self.v };
        if let Some(h) = hand.filter(|_| !rests) { a += 7.0 * (h.clamp(-HAND, HAND) - self.x) - 2.2 * self.v; }
        self.v += a * dt;
        self.x = (self.x + self.v * dt).clamp(-WIDE, WIDE);
        if self.x.abs() >= WIDE { self.v *= -0.4; }
    }
    fn angle(self) -> f32 { (self.x / ROPE).clamp(-0.95, 0.95).asin().to_degrees() }
    /// Where a good player pulls.
    #[cfg(any(feature = "play", test))]
    fn against(self) -> f32 { (-0.7 * self.x - 0.35 * self.v).clamp(-HAND, HAND) }
}
#[derive(Default)]
pub struct Swing { p: Pendulum, cabin: Thing, rod: Gc<LineRenderer>, band: Gc<LineRenderer>, glows: Color, wind: Vec<Gc<LineRenderer>>, meter: Meter, say: Say, held: f32, clock: f32, gust_in: f32, gust: Option<f32>, blows: f32 }
impl Mechanic for Swing {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        k.sprite(root, "task_swing_sky.png", v2(0.0, -0.1), 1);
        rail(k, HOOK + v2(-3.2, -0.12), HOOK + v2(3.2, 0.12), Color::rgb(0.32, 0.33, 0.38), 0.07, 3);
        let a = (CALM / ROPE).asin().to_degrees();
        track(k, HOOK, BAND, -90.0 - a * 1.6, -90.0 + a * 1.6, Color::new(0.16, 0.2, 0.26, 0.9), 0.2, 3);
        self.band = Gc::new(arc(k, HOOK, BAND, -90.0 - a, a * 2.0, Color::WHITE, 0.13, 5));
        self.rod = Gc::new(stroke(k, &[HOOK, HOOK], Color::rgb(0.2, 0.2, 0.24), 0.07, 5));
        self.cabin = pivot(k, root, "task_swing_cabin.png", HOOK, v2(0.0, -ROPE), 6);
        cap(k, HOOK, 0.24, Color::rgb(0.55, 0.58, 0.64), 7);
        self.wind = (0..3).map(|_| { let l = k.line(root, Color::CLEAR, 0.05, 8, 2); l.set_enabled(false); Gc::new(l) }).collect();
        self.meter = Meter::new(k, v2(0.0, -1.84), v2(2.2, 0.13), false, 8, false);
        self.p.x = atlas_mechanics::tools::sign() * roll(1.0, 1.3);
        self.gust_in = roll(1.2, 1.8);
        self.say = head(k, "HOLD THE MOUSE TO STEADY THE CABIN");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let done = self.done();
        self.clock += i.dt;
        let dt = i.dt.min(0.05);
        self.gust_in -= dt;
        if !done && self.gust_in <= 0.0 {
            // mostly against the way it goes
            let against = if self.p.v >= 0.0 { -1.0 } else { 1.0 };
            self.blows = if Random::value() < 0.65 { against } else { atlas_mechanics::tools::sign() };
            self.p.v += self.blows * roll(0.7, 1.15);
            (self.gust_in, self.gust) = (roll(1.1, 1.8), Some(0.0));
            SPARK.play(0.2);
        }
        self.p.tick(dt, i.down.then_some(i.at.x), done);
        let calm = self.p.calm();
        if !done {
            self.held = if calm { self.held + dt } else { 0.0 };
            if self.done() { POP.play(0.6); }
            self.say.told(k, if self.done() { "THE CABIN IS STEADY" } else if calm { "KEEP IT STEADY" } else if i.down { "LEAN AGAINST THE SWING" } else { "HOLD THE MOUSE TO STEADY THE CABIN" });
        }
        let a = self.p.angle();
        self.cabin.aim(a);
        kit::point(self.rod.get(), 1, HOOK + to(a - 90.0) * (ROPE - 0.6), 5);
        let c = if calm { Color::new(0.45, 1.0, 0.55, 0.75 + 0.25 * (self.clock * 8.0).sin()) } else { Color::new(0.4, 0.8, 0.5, 0.5) };
        if core::mem::replace(&mut self.glows, c) != c { tint(self.band.get(), c); }
        self.meter.set(self.held / HOLDS, Color::rgb(0.45, 1.0, 0.55));
        let Some(t) = &mut self.gust else { return };
        *t += i.dt / 0.7;
        let t = *t;
        for (n, l) in self.wind.iter().enumerate() {
            l.set_enabled(t < 1.0);
            let at = v2(lerp(-2.4, 3.0, t + n as f32 * 0.08).min(3.0) * self.blows, 0.9 - n as f32 * 0.75);
            kit::point(l.get(), 0, at - v2(0.8 * self.blows, 0.0), 8);
            kit::point(l.get(), 1, at, 8);
            tint(l.get(), Color::WHITE.alpha(0.7 * (t.min(1.0) * core::f32::consts::PI).sin()));
        }
        if t >= 1.0 { self.gust = None; }
    }
    fn progress(&self) -> f32 { (self.held / HOLDS).min(1.0) }
    fn done(&self) -> bool { self.held >= HOLDS }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) { (v2(self.p.against(), -0.6), self.clock > 0.2) }
}
#[test]
fn a_hand_calms_it() {
    let run = |hand: bool| { let mut p = Pendulum { x: 1.3, v: 0.0 }; (1..=600).filter(|n| { if *n % 90 == 0 { p.v += if p.v >= 0.0 { -1.1 } else { 1.1 }; } p.tick(1.0 / 60.0, hand.then_some(p.against()), false); p.calm() }).count() };
    assert!(run(true) > 400 && run(false) < 300, "{} {}", run(true), run(false));
    let mut p = Pendulum { x: 1.8, v: 3.0 };
    for _ in 0..300 { p.tick(1.0 / 60.0, None, true); assert!(p.x.abs() <= WIDE); }
    assert!(p.x.abs() < 0.05);
}
