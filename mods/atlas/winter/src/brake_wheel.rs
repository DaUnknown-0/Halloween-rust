//! The gondola runs away: crank the wheel and keep the needle in the green. It needs somebody at the other brake as well.
use crate::{parts::*, shapes::*};
use atlas_base::{kit::Rotary, prelude::*};
use atlas_mechanics::tools::*;
use games::Input;

const GREENS: (f32, f32) = (0.55, 0.82);
const RED: f32 = 0.93;
const TURN: f32 = 0.34;
const LEAK: f32 = 0.15;
/// So long one still holds after the needle left the green.
const GRACE: f32 = 0.3;
const FACE: f32 = 0.6;
const WHEEL: Vector2 = v2(-1.2, -0.25);
const GAUGE: Vector2 = v2(1.85, 0.55);
const VALVE: Vector2 = v2(0.75, 0.75);
const ALONE: f32 = 2.5;
fn needle(p: f32) -> f32 { 225.0 - 270.0 * p }
/// The place at the brake. Whoever closes the window leaves it. Without an emergency nobody hears of it.
#[derive(Default)]
struct Seat { console: u8, live: bool, taken: bool }
impl Seat { fn take(&mut self, on: bool) { if core::mem::replace(&mut self.taken, on) != on && self.live { sabotage::update(SystemTypes::Reactor, if on { ADD_USER } else { REMOVE_USER } | self.console & CONSOLE_MASK); } } }
impl Drop for Seat { fn drop(&mut self) { self.take(false); } }
#[derive(Default)]
struct Pressure { p: f32, grace: f32 }
impl Pressure {
    /// `turned` in degrees. Does the brake hold?
    fn tick(&mut self, dt: f32, turned: f32) -> bool {
        self.p = (self.p + turned.abs() / 360.0 * TURN - LEAK * dt).clamp(0.0, 1.0);
        self.grace = if (GREENS.0..=GREENS.1).contains(&self.p) { GRACE } else { self.grace - dt };
        self.grace > 0.0
    }
}
#[derive(Default)]
pub struct BrakeWheel { p: Pressure, seat: Seat, wheel: Thing, needle: Thing, steam: Paint, lamp: Lamp, rotary: Rotary, says: Say, state: Say, bits: Sparks, clock: f32, hiss: f32, held: f32, done: bool, #[cfg(feature = "play")] turns: f32 }
fn reactor() -> Option<ReactorSystemType> { sabotage::system::<ReactorSystemType>(SystemTypes::Reactor) }
impl Mechanic for BrakeWheel {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.seat = Seat { console: k.console.unwrap_or(0) as u8, live: reactor().is_some_and(|r| r.IsActive()), taken: false };
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        backdrop(k, "task_brakewheel_scene.png");
        shadow(k, root, WHEEL + v2(0.1, -0.14), 2.5, 2.5, 2, 0.35);
        shadow(k, root, GAUGE + v2(0.08, -0.1), 1.75, 1.75, 2, 0.35);
        self.wheel = thing(k, "task_brakewheel_wheel.png", WHEEL, 3);
        self.rotary = Rotary::new(WHEEL, 0.25, 1.6);
        k.sprite(root, "task_brakewheel_gauge.png", GAUGE, 3);
        let part = |r, (from, to), c, w, order| { arc(k, GAUGE, r, needle(from), needle(to) - needle(from), c, w, order); };
        part(FACE, (0.0, 1.0), Color::new(0.25, 0.22, 0.2, 0.7), 0.03, 4);
        part(FACE - 0.05, GREENS, Color::rgb(0.3, 0.78, 0.35), 0.14, 5);
        part(FACE - 0.05, (RED, 1.0), Color::rgb(0.88, 0.22, 0.18), 0.14, 5);
        for n in 0..=10 {
            let (d, big) = (to(needle(n as f32 / 10.0)), n % 5 == 0);
            stroke(k, &[GAUGE + d * (FACE + 0.03), GAUGE + d * (FACE - if big { 0.18 } else { 0.11 })], Color::rgb(0.2, 0.18, 0.16), if big { 0.04 } else { 0.022 }, 6);
        }
        let g = k.group(root, "needle", GAUGE);
        kit::set_order(g.transform(), 7);
        plate_of(k, g, v2(0.0, -0.08), v2(0.09, 0.6), Color::rgb(0.78, 0.16, 0.12), 7, Form::round(0.045).standing());
        self.needle = Thing::of(g);
        cap(k, GAUGE, 0.22, Color::rgb(0.35, 0.32, 0.3), 8);
        self.steam = Paint::new(disc(k, root, GAUGE + VALVE, 0.5, Color::WHITE.alpha(0.0), 9));
        self.lamp = Lamp::new(k, GAUGE + v2(-0.95, 0.75), 0.3, LAMP_OFF, 6);
        let t = k.text(root, v2(GAUGE.x, -0.75), "", 1.7, Color::WHITE, 8);
        t.set_enableWordWrapping(true);
        t.rectTransform().set_sizeDelta(v2(2.0, 1.0));
        self.state = Say::new(t);
        self.says = head(k, "CRANK THE WHEEL: NEEDLE IN THE GREEN");
        self.p.p = 0.12;
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt);
        less(&mut self.hiss, i.dt);
        let r = reactor();
        if !self.done && self.seat.live && !r.is_some_and(|r| r.IsActive()) { self.done = true; self.says.told(k, "THE GONDOLA HAS STOPPED"); }
        if !self.done {
            self.rotary.tick(i);
            if self.rotary.delta != 0.0 { self.wheel.aim((self.wheel.angle() + self.rotary.delta).rem_euclid(360.0)); }
            let holds = self.p.tick(i.dt, self.rotary.delta);
            if self.p.p >= RED {
                self.hiss = 0.4;
                if Random::value() < i.dt * 20.0 { self.bits.burst(k, GAUGE + VALVE, 2, Color::WHITE, 1.2, 9, 0.06, -1.0); }
            }
            self.seat.take(holds);
            self.held = if holds { self.held + i.dt } else { 0.0 };
            if !self.seat.live && self.held > ALONE { self.done = true; }
            let both = !self.seat.live || r.is_some_and(|r| r.UserCount() >= 2);
            if !holds { self.state.words(""); } else { self.state.told(k, if both { "HOLDING..." } else { "WAITING FOR PARTNER" }); }
            self.says.told(k, if self.done { "BRAKE HOLDS" } else if self.p.p > GREENS.1 { "TOO MUCH PRESSURE" } else if holds { "KEEP THE BRAKE ON" } else { "CRANK THE WHEEL: NEEDLE IN THE GREEN" });
        } else { self.seat.take(false); }
        self.needle.aim(needle(self.p.p) - 90.0 + if self.hiss > 0.0 { (self.clock * 60.0).sin() * 3.0 } else { 0.0 });
        self.lamp.set(if self.held > 0.0 || self.done { if blink(self.clock * 3.0, 0.6) { LAMP_GO } else { Color::rgb(0.3, 0.7, 0.35) } } else if self.p.p > GREENS.1 { LAMP_BAD } else { LAMP_OFF });
        self.steam.set(Color::WHITE.alpha(if self.hiss > 0.0 { 0.5 } else { 0.0 }));
    }
    fn progress(&self) -> f32 { if self.held > 0.0 { 0.5 + (self.held / ALONE).min(1.0) * 0.3 } else { (self.p.p / GREENS.0).min(1.0) * 0.45 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.p.p < (GREENS.0 + GREENS.1) / 2.0 { self.turns -= 400.0 * dt; }
        (WHEEL + to(self.turns) * 0.95, self.clock > 0.15)
    }
}
#[test]
fn one_has_to_keep_turning() {
    let run = |p: &mut Pressure, speed: f32, time: f32| { let mut on = false; for _ in 0..(time * 60.0) as i32 { on = p.tick(1.0 / 60.0, speed / 60.0); } on };
    let mut p = Pressure { p: 0.12, grace: 0.0 };
    assert!(run(&mut p, -720.0, 1.0), "{}", p.p);
    assert!(run(&mut p, 360.0 * LEAK / TURN, 5.0), "as much as leaks out");
    assert!(!run(&mut p, 0.0, 3.0));
    assert!(!run(&mut p, 1500.0, 2.0) && p.p > RED, "too much");
}
