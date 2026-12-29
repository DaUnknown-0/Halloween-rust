//! Firewood: the axe swings over the log, click while it is above the mark. Beside it, it sticks and has to be yanked out.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::{roll, towards};
use games::Input;

const LOGS: usize = 3;
const HIT: f32 = 0.28;
const WIDE: f32 = 0.42;
const SWING: f32 = 1.9;
const REST: Vector2 = v2(-0.4, 0.75);
const STUMP: Vector2 = v2(-0.4, -1.45);
const LOG_Y: f32 = -0.425;
const LOG_TOP: f32 = 0.1;
const WORDS: &str = "CLICK TO SPLIT ON THE MARK";
#[derive(Default, Clone, Copy, PartialEq)]
enum Axe { #[default] Swings, Strikes { hits: bool }, Stuck, Back, Waits }
/// Where the axe is at this point of its swing.
fn swing(phase: f32) -> Vector2 { let s = phase.sin(); REST + v2(SWING * s, 0.1 * s * s) }
/// How deep it falls: onto the log, onto the stump, or into the snow.
fn depth(x: f32, log: f32) -> f32 { if (x - log).abs() <= WIDE { LOG_TOP } else if (x - STUMP.x).abs() <= 0.7 { -0.93 } else { -1.9 } }
#[derive(Default)]
pub struct Chop { axe: Thing, log: Thing, halves: [Thing; 2], mark: Thing, count: Counter, chips: Puffs, head: Head, is: Axe, since: f32, phase: f32, at: Vector2, from: Vector2, low: f32, x: f32, split: usize, apart: Option<f32>, grab: Option<(f32, f32)>, shakes: f32, clock: f32, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Chop {
    fn speed(&self) -> f32 { 2.4 * (1.0 + 0.2 * self.split as f32) }
    fn go(&mut self, is: Axe) { (self.is, self.since, self.from) = (is, 0.0, self.at); }
    fn new_log(&mut self) { self.x = STUMP.x + roll(-0.35, 0.35); self.log.on(true); }
    fn swings(&mut self, dt: f32) { self.phase += dt * self.speed(); self.at = swing(self.phase); self.axe.aim(self.phase.cos() * -14.0); }
}
impl Mechanic for Chop {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, MUSEUM, "task_chop_scene.png", WORDS);
        k.sprite(root, "task_chop_pile.png", v2(2.35, -0.95), 1);
        k.sprite(root, "task_chop_stump.png", STUMP, 2);
        self.log = thing(k, "task_chop_log.png", v2(0.0, LOG_Y), 3);
        self.mark = Thing::new(pill(k, root, Vector2::ZERO, v2(HIT * 2.0, 0.1), Color::new(0.4, 1.0, 0.45, 0.9), 4, 0.05));
        self.halves = [1.0, -1.0].map(|side| { let mut h = thing(k, "task_chop_half.png", Vector2::ZERO, 3).hidden(); h.stretch(side, 1.0); h });
        self.at = REST;
        self.axe = held(k, root, "task_chop_axe.png", REST, 6, v2(0.5, 0.0));
        self.chips = puffs(k, 14, Color::rgb(0.9, 0.75, 0.5), 7, Vector2::ZERO, [0.3, 0.45, 0.12, 0.0]);
        self.count = Counter::new(k, v2(-2.05, 1.55), LOGS, "task_chop_log.png", 0.34, 0.0);
        self.new_log();
        self.log.put(v2(self.x, LOG_Y));
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let done = self.done();
        self.clock += i.dt;
        self.since += i.dt;
        less(&mut self.shakes, i.dt * 3.0);
        self.chips.tick(i.dt);
        self.head.tick(k, i.dt, if done { "FIREWOOD READY" } else if self.is == Axe::Stuck { "STUCK! YANK IT UP" } else { WORDS });
        if let Some(t) = &mut self.apart {
            *t += i.dt;
            let s = (*t / 0.5).min(1.0);
            let y = LOG_Y + (s * core::f32::consts::PI).sin() * 0.35 - s * 0.35;
            let gone = *t > 0.75 && !done;
            for (h, side) in self.halves.iter_mut().zip([-1.0, 1.0]) { h.on(!gone); h.put(v2(self.x + side * (0.2 + s * 0.9), y)); h.aim(side * -70.0 * s); }
            if gone { self.apart = None; }
        }
        match self.is {
            Axe::Swings if done => { self.at.y = towards(self.at.y, REST.y + 0.3, i.dt); self.axe.aim(0.0); }
            Axe::Swings => {
                self.swings(i.dt);
                if i.pressed { self.low = depth(self.at.x, self.x); self.go(Axe::Strikes { hits: (self.at.x - self.x).abs() <= HIT }); }
            }
            Axe::Strikes { hits } => {
                let s = (self.since / 0.08).min(1.0);
                self.at.y = lerp(self.from.y, self.low, s);
                self.axe.aim(lerp(self.axe.angle(), 0.0, s));
                if s >= 1.0 {
                    THUD.play(0.6);
                    self.shakes = 0.6;
                    if hits {
                        self.split += 1;
                        self.count.one();
                        burst(&mut self.chips, v2(self.x, LOG_TOP), 80.0, 0.12);
                        self.log.on(false);
                        self.apart = Some(0.0);
                        POP.play(0.4);
                    } else { self.errors += 1; }
                    self.go(if hits { Axe::Back } else { Axe::Stuck });
                }
            }
            Axe::Stuck => {
                let grip = v2(self.at.x, self.low + 0.9);
                if i.pressed && i.at.distance(grip) < 0.9 { self.grab = Some((i.at.y, 0.0)); }
                if !i.down { self.grab = None; }
                if let Some((y, t)) = &mut self.grab {
                    *t += i.dt;
                    let (pull, t) = (i.at.y - *y, *t);
                    self.at.y = self.low + (pull * 0.12).clamp(0.0, 0.12) + (self.clock * 60.0).sin() * 0.015;
                    if pull > 0.8 && t < 0.5 {
                        self.grab = None;
                        burst(&mut self.chips, v2(self.at.x, self.low), 40.0, 0.1);
                        CLICK.play(0.5);
                        self.head.fresh();
                        self.go(Axe::Back);
                    } else if t >= 0.5 { self.shakes = 0.4; self.head.note(k, "FASTER! ONE HARD YANK", 0.6); }
                } else { self.at.y = towards(self.at.y, self.low, i.dt * 2.0); }
            }
            Axe::Back => {
                self.at = Vector2::lerp(self.from, swing(self.phase), smooth(self.since / 0.3));
                if self.since >= 0.3 && (done || self.log.seen()) { self.go(Axe::Swings); } else if self.since > 0.65 { self.new_log(); self.go(Axe::Waits); }
            }
            Axe::Waits => {
                self.swings(i.dt);
                let s = (self.since / 0.25).min(1.0);
                self.log.put(v2(self.x, lerp(1.5, LOG_Y, s * s)));
                if s >= 1.0 { THUD.play(0.3); self.go(Axe::Swings); }
            }
        }
        self.mark.on(self.log.seen() && self.is != Axe::Waits && !done);
        self.mark.put(v2(self.x, LOG_TOP + 0.02));
        self.axe.put(self.at + shake(self.shakes, self.clock, 0.05));
    }
    fn progress(&self) -> f32 { self.split as f32 / LOGS as f32 }
    fn done(&self) -> bool { self.split >= LOGS }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.is == Axe::Stuck {
            let g = v2(self.at.x, self.low + 0.9);
            if self.script.is_empty() { self.script.part(g, g, 0.15, false).part(g, g, 0.06, true).part(g, g + v2(0.0, 1.3), 0.15, true).part(g + v2(0.0, 1.3), g + v2(0.0, 1.3), 0.15, false); }
            return self.script.next(dt);
        }
        self.script = kit::Script::default();
        (self.at + v2(0.0, 0.5), self.is == Axe::Swings && self.since > 0.1 && (swing(self.phase + self.speed() * dt).x - self.x).abs() < 0.09)
    }
}
#[test]
fn where_the_axe_lands() {
    assert_eq!([0.0, 0.42, -0.5, 1.5].map(|x| depth(x, 0.0)), [LOG_TOP, LOG_TOP, -0.93, -1.9]);
    // every place a log can stand at is passed twice in a swing, slowly enough to click
    for x in [-0.75, -0.05] { let on = (0..628).filter(|n| (swing(*n as f32 / 100.0).x - x).abs() <= HIT).count() as f32 / 100.0 / (2.4 * 1.4) / 2.0; assert!(on > 0.08, "{on}"); }
}
