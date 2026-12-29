//! Open the stove, push two logs in, shut it.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::towards;
use games::Input;

const OPEN: f32 = 0.8;
const DOOR: f32 = 1.45;
const STOVE: Vector2 = v2(-0.7, -0.5);
const MOUTH: Vector2 = v2(-0.63, -0.82);
const HINGE: f32 = MOUTH.x + DOOR / 2.0;
const HOMES: [Vector2; 2] = [v2(1.95, -1.05), v2(2.55, -0.95)];
const PLACES: [Vector2; 2] = [v2(-0.65, -1.12), v2(-0.6, -0.86)];
/// How wide the door looks when it is so far open, and how far it is open with its handle there.
fn wide(open: f32) -> f32 { 1.0 - 0.86 * open }
fn handle(open: f32) -> Vector2 { v2(HINGE - DOOR * wide(open) + 0.15, MOUTH.y) }
fn opened(x: f32) -> f32 { ((1.0 - (HINGE + 0.15 - x) / DOOR) / 0.86).clamp(0.0, 1.0) }
fn flicker(t: f32) -> f32 { 0.5 + 0.25 * (t * 3.1).sin() + 0.25 * (t * 7.3).sin() }
#[derive(Default, Clone, Copy, PartialEq)]
enum Hand { #[default] Empty, Door, Log(usize) }
#[derive(Default, PartialEq, Clone, Copy)]
enum Step { #[default] Open, Fill, Shut, Done }
#[derive(Default)]
struct Log { of: Thing, at: Vector2, inside: bool }
#[derive(Default)]
pub struct Stoke { door: Thing, fire: Thing, embers: Thing, logs: Vec<Log>, sparks: Puffs, smoke: Puffs, head: Head, hand: Hand, step: Step, open: f32, clock: f32, flare: f32, #[cfg(feature = "play")] script: kit::Script }
impl Stoke { fn inside(&self) -> usize { self.logs.iter().filter(|l| l.inside).count() } }
impl Mechanic for Stoke {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, MUSEUM, "task_stoke_scene.png", "OPEN THE STOVE DOOR");
        shadow(k, root, STOVE + v2(0.05, -1.38), 2.6, 0.3, 1, 0.35);
        k.sprite(root, "task_stoke_basket.png", v2(2.25, -1.45), 1);
        k.sprite(root, "task_stoke_stove.png", STOVE, 2);
        self.embers = thing(k, "task_stoke_embers.png", v2(-0.69, -1.1), 4);
        self.fire = held(k, root, "task_stoke_fire.png", MOUTH - v2(0.0, 0.45), 5, v2(0.5, 0.0));
        self.logs = HOMES.iter().map(|at| Log { of: thing(k, "task_stoke_log.png", *at, 6), at: *at, inside: false }).collect();
        self.door = held(k, root, "task_stoke_door.png", v2(HINGE, MOUTH.y), 8, v2(1.0, 0.5));
        self.sparks = puffs(k, 14, Color::rgb(1.0, 0.75, 0.3), 9, MOUTH + v2(0.0, 0.1), [0.5, 0.9, 0.1, 0.0]);
        self.smoke = puffs(k, 10, Color::new(0.8, 0.8, 0.85, 0.5), 1, STOVE + v2(0.6, 1.35), [0.12, 0.6, 0.35, 1.2]);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.sparks.tick(i.dt);
        self.smoke.tick(i.dt);
        self.head.tick(k, i.dt, match self.step { Step::Open => "OPEN THE STOVE DOOR", Step::Fill => "PUSH TWO LOGS IN", Step::Shut => "SHUT THE DOOR", Step::Done => "THE STOVE ROARS" });
        if !self.done() {
            if i.pressed {
                let log = self.logs.iter().position(|l| !l.inside && i.at.distance(l.at) < 0.55);
                self.hand = if i.at.distance(handle(self.open)) < 0.55 { Hand::Door } else { log.map_or(Hand::Empty, Hand::Log) };
            }
            let was = if i.down { Hand::Empty } else { core::mem::take(&mut self.hand) };
            self.open = if self.hand == Hand::Door { opened(i.at.x) } else { towards(self.open, if self.open >= 0.5 { 1.0 } else { 0.0 }, i.dt * 3.0) };
            if self.step == Step::Open && self.open >= OPEN { self.step = Step::Fill; CLICK.play(0.45); }
            if let Hand::Log(n) = was {
                if kit::within(self.logs[n].at, MOUTH, v2(0.775, 0.65)) {
                    if self.open >= OPEN {
                        self.logs[n].inside = true;
                        THUD.play(0.45);
                        burst(&mut self.sparks, MOUTH + v2(0.0, 0.1), 60.0, 0.1);
                        if self.inside() == 2 { self.step = Step::Shut; }
                    } else { self.head.note(k, "OPEN THE DOOR FIRST", 1.0); }
                }
            }
            if self.step == Step::Shut && self.open <= 0.02 {
                (self.step, self.open, self.hand) = (Step::Done, 0.0, Hand::Empty);
                self.smoke.rate = 4.0;
                burst(&mut self.sparks, STOVE + v2(0.6, 1.35), 80.0, 0.12);
                THUD.play(0.55);
                self.head.fresh();
            }
        }
        for (n, l) in self.logs.iter_mut().enumerate() {
            let (goal, rate) = if l.inside { (PLACES[n], 12.0) } else if self.hand == Hand::Log(n) { (i.at, 20.0) } else { (HOMES[n], 8.0) };
            l.at = Vector2::lerp(l.at, goal, i.dt * rate);
            l.of.put(l.at);
            l.of.aim(if !l.inside { 0.0 } else if n == 0 { 4.0 } else { -6.0 });
        }
        self.door.stretch(wide(self.open), 1.0);
        self.fire.grow(if self.done() { 1.0 } else { 0.35 + self.inside() as f32 * 0.18 } * lerp(0.95, 1.05, flicker(self.clock)));
        self.embers.paint(Color::WHITE.alpha(0.6 + 0.4 * flicker(self.clock * 1.3 + 9.0)));
        if self.done() {
            self.flare += i.dt;
            let hot = (self.flare / 0.25).min(1.0) * (1.4 - self.flare).clamp(0.0, 1.0);
            self.door.paint(Color::lerp(Color::WHITE, Color::rgb(1.0, 0.62, 0.35), 0.3 + 0.7 * hot));
        }
    }
    fn progress(&self) -> f32 { match self.step { Step::Open => self.open * 0.2, Step::Fill => 0.25 + self.inside() as f32 * 0.25, _ => 0.75 + (1.0 - self.open) * 0.2 } }
    fn done(&self) -> bool { self.step == Step::Done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let (shut, open) = (handle(0.0), handle(1.0));
            match self.step {
                Step::Open => self.script.wait(shut, 0.3).drag(shut, open + v2(0.4, 0.0), 0.4).wait(open, 0.2),
                Step::Fill => { let n = self.inside(); self.script.drag(HOMES[n], PLACES[n], 0.4).wait(PLACES[n], 0.2) }
                _ => self.script.drag(open, shut - v2(0.4, 0.0), 0.4).wait(shut, 0.2),
            };
        }
        self.script.next(dt)
    }
}
#[test]
fn the_handle_follows_the_hand() {
    for open in [0.0, 0.3, 0.8, 1.0] { assert!((opened(handle(open).x) - open).abs() < 1e-3); }
    assert!((0..500).all(|n| (0.0..=1.0).contains(&flicker(n as f32 * 0.1))));
}
