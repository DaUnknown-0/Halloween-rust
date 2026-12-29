//! Avalanche: crank the siren up and keep it loud, then pull the lever with the flag.
use crate::{parts::*, shapes::*};
use atlas_base::{kit::Rotary, prelude::*};
use atlas_mechanics::tools::*;
use games::Input;

const FULL: f32 = 600.0;
const LOUD: f32 = 0.8;
const HOLDS: f32 = 2.0;
const LONG: f32 = 1.55;
const DOWN: f32 = 70.0;
const HUB: Vector2 = v2(-1.7, 0.3);
const HORN: Vector2 = v2(-0.3, 0.5);
const BAR: Vector2 = v2(0.55, -0.15);
const TALL: f32 = 3.1;
const LEVER: Vector2 = v2(2.75, -1.45);
fn at_lever(m: Vector2, lean: f32) -> bool { m.distance(lever_tip(LEVER, LONG * 0.9, lean)) < 0.55 || m.distance(lever_tip(LEVER, LONG * 0.5, lean)) < 0.35 }
/// How loud it is, from how fast one cranks.
#[derive(Default)]
struct Sound { speed: f32, level: f32, held: f32 }
impl Sound {
    fn tick(&mut self, dt: f32, speed: f32) {
        self.speed = lerp(self.speed, speed, (dt * 10.0).clamp(0.0, 1.0));
        let want = (self.speed / FULL).min(1.0);
        self.level = towards(self.level, want, dt * if want > self.level { 1.1 } else { 0.45 });
    }
    fn ready(&self) -> bool { self.held >= HOLDS }
}
#[derive(Default)]
pub struct Siren { s: Sound, crank: Thing, lever: Thing, grip: Paint, rotary: Rotary, bar: Meter, lamp: Lamp, waves: Vec<(Gc<LineRenderer>, f32)>, say: Say, live: bool, console: i32, drag: bool, lean: f32, rattle: f32, clock: f32, done: bool, #[cfg(feature = "play")] turns: f32, #[cfg(feature = "play")] script: kit::Script }
fn system() -> Option<LifeSuppSystemType> { sabotage::system::<LifeSuppSystemType>(SystemTypes::LifeSupp) }
impl Mechanic for Siren {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.console = k.console.unwrap_or(0);
        self.live = system().is_some_and(|s| s.IsActive());
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        backdrop(k, "task_siren_scene.png");
        k.sprite(root, "task_siren_body.png", v2(-1.55, 0.45), 2);
        self.waves = (0..3).map(|n| (Gc::new(arc(k, HORN, 0.25 + n as f32 * 0.2, -45.0, 90.0, Color::CLEAR, 0.06, 3)), 0.0)).collect();
        self.crank = pivot(k, root, "task_siren_crank.png", HUB, v2(0.475, 0.0), 5);
        cap(k, HUB, 0.26, Color::rgb(0.5, 0.52, 0.58), 6);
        self.rotary = Rotary::new(HUB, 0.2, 1.7);
        self.bar = Meter::new(k, BAR, v2(0.42, TALL), true, 3, true);
        self.bar.zone(k, LOUD, 1.0, Color::new(1.0, 0.55, 0.2, 0.45));
        self.bar.mark(k, LOUD, Color::WHITE, 6);
        self.lamp = Lamp::new(k, BAR + v2(0.0, TALL / 2.0 + 0.3), 0.3, LAMP_OFF, 6);
        track(k, LEVER, LONG * 0.85, 90.0, 98.0 + DOWN, Color::rgb(0.4, 0.42, 0.48), 0.14, 3);
        pill(k, root, lever_tip(LEVER, LONG * 0.85, DOWN), v2(0.2, 0.2), Color::rgb(0.45, 0.95, 0.5), 4, 0.1);
        let g = k.group(root, "lever", LEVER);
        self.grip = Paint::new(k.sprite(g, "task_siren_lever.png", v2(0.0, LONG * 0.52 - 0.12), 7));
        self.lever = Thing::of(g);
        cap(k, LEVER, 0.3, Color::rgb(0.5, 0.52, 0.58), 8);
        self.say = head(k, "CRANK THE SIREN AS FAST AS YOU CAN");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        less(&mut self.rattle, i.dt * 3.0);
        if !self.done && self.live && system().is_none_or(|s| !s.IsActive() || s.GetConsoleComplete(self.console)) { self.done = true; self.say.told(k, "WARNING SENT"); }
        if self.done {
            self.lean = towards(self.lean, DOWN, i.dt * 300.0);
            self.s.level = towards(self.s.level, 0.0, i.dt * 0.5);
        } else {
            let lever = at_lever(i.at, self.lean);
            self.rotary.tick(Input { pressed: i.pressed && !self.drag && !lever, down: i.down && !self.drag, ..i });
            if self.rotary.delta != 0.0 { self.crank.aim((self.crank.angle() + self.rotary.delta).rem_euclid(360.0)); }
            self.s.tick(i.dt, if i.dt > 0.0 { self.rotary.delta.abs() / i.dt } else { 0.0 });
            if !self.s.ready() {
                let loud = self.s.level >= LOUD;
                if loud { self.s.held += i.dt; } else { less(&mut self.s.held, i.dt * 2.0); }
                if self.s.ready() { POP.play(0.55); }
                if self.s.ready() || self.rattle <= 0.0 { self.say.told(k, if self.s.ready() { "NOW PULL THE FLAG LEVER" } else if loud { "KEEP IT UP..." } else { "CRANK THE SIREN AS FAST AS YOU CAN" }); }
            }
            if i.pressed && lever { if self.s.ready() { self.drag = true; } else { self.rattle = 1.0; CLICK.play(0.4); self.say.told(k, "THE SIREN FIRST"); } }
            self.drag &= i.down;
            self.lean = if self.drag { lever_angle(LEVER, i.at).clamp(0.0, DOWN) } else { towards(self.lean, 0.0, i.dt * 300.0) };
            if self.drag && self.lean >= DOWN - 3.0 {
                self.done = true;
                THUD.play(0.55);
                if self.live { sabotage::update(SystemTypes::LifeSupp, ADD_USER | self.console as u8 & CONSOLE_MASK); }
                self.say.told(k, "WARNING SENT");
            }
        }
        let (loud, go) = (self.s.level >= LOUD, self.done || self.s.ready());
        self.bar.set(self.s.level, if go { LAMP_GO } else if loud { Color::rgb(1.0, 0.6, 0.25) } else { Color::rgb(1.0, 0.85, 0.35) });
        self.lamp.set(if go { LAMP_GO } else if loud && blink(self.clock * 4.0, 0.5) { LAMP_NEXT } else { LAMP_OFF });
        for (n, (l, was)) in self.waves.iter_mut().enumerate() {
            let n = n as f32;
            let a = (self.s.level * 1.3 - n * 0.25).clamp(0.0, 1.0) * (0.55 + 0.45 * (self.clock * 14.0 - n * 1.3).sin());
            if core::mem::replace(was, a) != a { tint(l.get(), Color::WHITE.alpha(a)); }
        }
        self.lever.aim(self.lean + (self.clock * 70.0).sin() * 4.0 * self.rattle);
        self.grip.set(if go { Color::WHITE } else { Color::rgb(0.7, 0.7, 0.72) });
    }
    fn progress(&self) -> f32 { if self.s.ready() { 0.8 + 0.2 * self.lean / DOWN } else { self.s.level * 0.4 + self.s.held / HOLDS * 0.4 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if !self.s.ready() { self.turns += 1030.0 * dt; return (HUB + to(self.turns) * 0.85, self.clock > 0.1); }
        if self.script.is_empty() { let tip = lever_tip(LEVER, LONG * 0.9, 0.0); self.script.part(tip, tip, 0.1, false).arc(LEVER, LONG * 0.9, 90.0, DOWN + 6.0, 0.4); }
        self.script.next(dt)
    }
}
#[test]
fn only_fast_is_loud() {
    let run = |speed| { let mut s = Sound::default(); for _ in 0..180 { s.tick(1.0 / 60.0, speed); } s.level };
    assert!(run(1000.0) == 1.0 && run(500.0) > LOUD && run(300.0) < LOUD);
    assert!(at_lever(lever_tip(LEVER, LONG * 0.9, 30.0), 30.0) && !at_lever(HUB, 0.0));
}
