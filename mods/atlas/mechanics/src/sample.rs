//! Put five samples into the machine, come back after a minute and pick the one that is different.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;
use NormalPlayerTask_TimerState as Timer;

const WAIT: f32 = 60.0;
const START: Vector2 = v2(2.5, -1.78);
const WATER: [Color; 4] = [Color::rgb(0.95, 0.9, 0.4), Color::rgb(0.75, 0.9, 0.35), Color::rgb(0.45, 0.85, 0.4), Color::rgb(0.3, 0.7, 0.45)];
const PIGMENT: [Color; 4] = [Color::rgb(0.85, 0.2, 0.2), Color::rgb(0.95, 0.7, 0.2), Color::rgb(0.3, 0.6, 0.9), Color::rgb(0.3, 0.75, 0.4)];
fn spot(i: usize) -> Vector2 { v2(-2.4 + i as f32 * 1.2, -0.35) }
#[derive(Default, Clone, Copy, PartialEq)]
enum Stage { #[default] Insert, Wait, Pick }
#[derive(Default)]
pub struct Sample { water: bool, stage: Stage, l: Vec<(Gc<SpriteRenderer>, Color)>, odd: usize, says: Say, red: f32, clock: f32, errors: u32, done: bool, leave: bool, #[cfg(feature = "play")] script: kit::Script }
impl Sample { pub fn new(water: bool) -> Self { Sample { water, ..Default::default() } } }
impl Mechanic for Sample {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, if self.water { "task_wald_panel.png" } else { "task_steel_panel.png" }, Vector2::ZERO, 0);
        self.stage = match k.task.live().map(|t| t.TimerStarted()) { Some(Timer::Started) => Stage::Wait, Some(Timer::Finished) => Stage::Pick, _ => Stage::Insert };
        self.odd = pick(5);
        let colors = if self.water { WATER } else { PIGMENT };
        let ready = self.stage == Stage::Pick;
        if ready {
            for (i, c) in colors.iter().enumerate() { k.rect(root, v2(-1.2 + i as f32 * 0.8, 1.35), v2(0.7, 0.35), *c, 2); }
            k.text(root, v2(-2.6, 1.35), "REF", 2.0, Color::WHITE, 3);
        }
        for i in 0..5 {
            let r = k.sprite(root, if self.water { "task_strip.png" } else { "task_vial.png" }, spot(i), 2);
            grow(r.transform(), 0.85);
            let mut color = Color::WHITE;
            if !ready { color = Color::rgb(0.85, 0.85, 0.9); } else if self.water {
                let c = colors[pick(4)];
                k.rect(root, spot(i) + v2(0.0, 0.55), v2(0.3, 0.3), if i == self.odd { Color::rgb(c.r * 0.7, c.g * 0.85, (c.b + 0.4).min(1.0)) } else { c }, 3);
            } else {
                let mut l = colors;
                if i == self.odd { l.swap(1, 2); }
                for (n, c) in l.iter().enumerate() { k.rect(root, spot(i) + v2(-0.3 + n as f32 * 0.2, -1.25), v2(0.18, 0.3), *c, 3); }
                color = Color::lerp(Color::WHITE, l[0], 0.3);
            }
            r.set_color(color);
            self.l.push((Gc::new(r), color));
        }
        if self.stage == Stage::Insert {
            k.sprite(root, "task_button.png", START, 2);
            k.text(root, START - v2(1.0, 0.0), "START", 2.0, Color::WHITE, 3);
        }
        self.says = Say::new(k.text(root, v2(0.0, 2.1), match self.stage { Stage::Insert => "INSERT SAMPLES", Stage::Wait => "", Stage::Pick => "PICK THE ANOMALY" }, 2.5, Color::WHITE, 4));
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        if self.red > 0.0 {
            self.red = (self.red - i.dt * 2.0).max(0.0);
            for (r, c) in &self.l { r.set_color(Color::lerp(*c, Color::rgb(1.0, 0.5, 0.5), self.red)); }
        }
        let task = k.task.get().live();
        if self.leave || self.done { return; }
        if self.stage == Stage::Wait {
            if task.is_some_and(|t| t.TimerStarted() == Timer::Finished) { self.says.words("ANALYSIS DONE"); self.leave = true; return; }
            let left = task.map_or(0.0, |t| t.TaskTimer()).max(0.0).ceil() as i64;
            self.says.number(left, || format!("ANALYSING  {left}s"));
            for (n, (r, _)) in self.l.iter().enumerate() { aim(r.transform(), (self.clock * 8.0 + n as f32).sin() * 4.0); }
            return;
        }
        if !i.pressed { return; }
        if self.stage == Stage::Insert {
            if i.at.distance(START) >= 0.55 { return; }
            if let Some(t) = task { t.set_TimerStarted(Timer::Started); t.set_TaskTimer(WAIT); }
            self.leave = true;
            return;
        }
        let Some(n) = (0..5).find(|n| kit::within(i.at, spot(*n), v2(0.45, 1.0))) else { return };
        if n == self.odd { self.done = true; return; }
        self.red = 1.0;
        self.errors += 1;
        self.says.words("WRONG - RESTART");
        if let Some(t) = task { t.set_TimerStarted(Timer::NotStarted); }
        self.leave = true;
    }
    fn progress(&self) -> f32 { match self.stage { Stage::Insert => 0.0, Stage::Wait => 0.5, Stage::Pick => 1.0 } }
    fn done(&self) -> bool { self.done }
    fn leave(&self) -> bool { self.leave }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { let p = if self.stage == Stage::Pick { spot(self.odd) } else { START }; self.script.wait(p, 0.5).tap(p); }
        self.script.next(dt)
    }
}
