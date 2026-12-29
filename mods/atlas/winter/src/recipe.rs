//! Three bottles into the pot as the card says, stir, come back after a minute and find the colour of the sample.
use crate::{parts::*, shapes::{sign, *}};
use atlas_base::{kit::Rotary, prelude::*};
use atlas_mechanics::tools::*;
use games::Input;
use NormalPlayerTask_TimerState as Timer;

const WAIT: f32 = 60.0;
const POURS: f32 = 0.26;
/// So much more or less is still right.
const NEAR: f32 = 0.05;
const STIR: f32 = 720.0;
const POT: Vector2 = v2(0.15, -0.45);
const BOTTOM: f32 = -1.42;
const HIGH: f32 = 1.75;
const WIDE: f32 = 1.15;
const POUR_AT: Vector2 = v2(1.0, 1.25);
const TILT: f32 = 118.0;
const SHELF: [Vector2; 3] = [v2(1.85, -0.75), v2(2.5, -0.75), v2(3.12, -0.75)];
const BOTTLES: [Color; 3] = [Color::rgb(0.52, 0.06, 0.12), Color::rgb(0.98, 0.55, 0.12), Color::rgb(0.55, 0.32, 0.16)];
const SAMPLES: [Color; 3] = [Color::rgb(0.62, 0.09, 0.14), Color::rgb(0.78, 0.3, 0.1), Color::rgb(0.42, 0.1, 0.3)];
const LIGHT: Color = Color::rgb(1.0, 0.86, 0.35);
fn row(i: usize) -> Vector2 { v2(-2.45, 0.75 - i as f32 * 0.72) }
fn swatch(i: usize) -> Vector2 { v2(1.95, 0.75 - i as f32 * 0.95) }

/// What is in the pot: `amount` of every bottle in the order of the card.
#[derive(Default)]
struct Pot { order: Vec<usize>, amount: [f32; 3], poured: usize, start: f32, level: f32 }
impl Pot {
    fn goal(&self) -> f32 { self.start + self.amount.get(self.poured).copied().unwrap_or(0.0) }
    fn part(&self) -> f32 { self.amount.get(self.poured).map_or(0.0, |a| ((self.level - self.start) / a).clamp(0.0, 1.0)) }
    /// True when it was too much and everything of this bottle is out again.
    fn pour(&mut self, dt: f32) -> bool { self.level += POURS * dt; let much = self.level > self.goal() + NEAR; if much { self.level = self.start; } much }
    fn stop(&mut self) -> bool { let right = (self.level - self.goal()).abs() <= NEAR; if right { self.level = self.goal(); self.start = self.level; self.poured += 1; } right }
    /// From where to where each bottle reaches, by bottle.
    fn layers(&self) -> [(f32, f32); 3] {
        let (mut l, mut at) = ([(0.0, 0.0); 3], 0.0);
        for (i, b) in self.order.iter().enumerate() {
            let n = if i < self.poured { self.amount[i] } else if i == self.poured { (self.level - self.start).max(0.0) } else { 0.0 };
            l[*b] = (at, at + n);
            at += n;
        }
        l
    }
}
#[derive(Default, Clone, Copy, PartialEq)]
enum Stage { #[default] Mix, Steep, Taste }
#[derive(Default)]
pub struct Recipe {
    stage: Stage, head: Head, steam: Puffs, clock: f32, red: f32, errors: u32, done: bool, leave: bool,
    pot: Pot, bottles: Vec<Thing>, layers: Vec<Fill>, ticks: Vec<Thing>, guides: Vec<Thing>, ladle: Thing, stream: Stream, active: Option<usize>, wrong: Option<usize>, tilt: f32, stir: f32, turn: Rotary,
    swatches: Vec<(Thing, Paint, Color)>, crossed: [bool; 3], answer: usize, spoon: Thing, sample: Thing, since: f32,
    #[cfg(feature = "play")] script: kit::Script,
}
/// The pot on its board with something in it.
fn pot(k: &Kit, at: Vector2, colors: &[Color]) -> Vec<Fill> {
    let root = k.root.get();
    k.sprite(root, "task_recipe_trivet.png", at + v2(0.0, -1.16), 2);
    k.sprite(root, "task_recipe_pot.png", at, 3);
    let l = colors.iter().map(|c| Fill::new(k, root, "task_recipe_fill.png", at + v2(0.0, -1.1), 4, (13, 188), *c)).collect();
    if k.has("task_recipe_gloss.png") { k.sprite(root, "task_recipe_gloss.png", at, 5); }
    l
}
impl Recipe {
    fn build_mix(&mut self, k: &Kit) {
        let root = k.root.get();
        self.layers = pot(k, POT, &BOTTLES);
        let line = pill(k, root, v2(POT.x, BOTTOM), v2(WIDE + 0.3, 0.07), CREAM, 7, 0.035);
        let arrow = sign(k, root, v2(POT.x - WIDE / 2.0 - 0.32, BOTTOM), Sign::Arrow, 0.36, Color::WHITE, 7);
        self.stream = Stream::new(k, BOTTLES[0], 0.1, 5, 6);
        self.steam = puffs(k, 10, Color::new(1.0, 1.0, 1.0, 0.5), 7, v2(POT.x, BOTTOM + HIGH + 0.15), [0.6, 0.7, 0.35, 0.0]);
        self.pot = Pot { order: shuffled(3), amount: core::array::from_fn(|_| roll(0.2, 0.3)), ..Pot::default() };
        k.sprite(root, "task_recipe_card.png", v2(-2.45, 0.25), 2);
        let light = plate_of(k, root, row(0), v2(1.3, 0.6), LIGHT.alpha(0.45), 3, Form::soft(0.2));
        let hand = sign(k, root, row(0) + v2(1.0, 0.0), Sign::Arrow, 0.42, LIGHT, 7);
        self.guides = [line, arrow, light, hand].map(Thing::new).into();
        self.guides[3].aim(180.0);
        for (i, b) in self.pot.order.iter().enumerate() {
            thing(k, &format!("task_recipe_ing{b}.png"), row(i) + v2(-0.36, 0.0), 4).grow(0.42);
            plate_of(k, root, row(i) + v2(-0.06, -0.02), v2(self.pot.amount[i] * 2.1, 0.2), BOTTLES[*b], 4, Form::round(0.1).lying());
            self.ticks.push(Thing::new(sign(k, root, row(i) + v2(-0.2, -0.14), Sign::Tick, 0.34, GREEN, 6)).hidden());
        }
        self.bottles = (0..3).map(|i| held(k, root, &format!("task_recipe_ing{i}.png"), SHELF[i], 8, v2(0.5, 0.15))).collect();
        self.ladle = held(k, root, "task_recipe_ladle.png", POT, 9, v2(0.5, 0.1)).hidden();
        self.turn = Rotary::new(POT + v2(0.0, -0.25), 0.15, 1.9);
        if self.stage == Stage::Mix { return self.guide(); }
        self.layers[0].range(0.0, 0.78);
        self.layers[0].paint(SAMPLES[0]);
        for t in &mut self.ticks { t.on(true); }
        for t in self.guides.iter_mut().chain(&mut self.bottles) { t.on(false); }
        self.steam.rate = 5.0;
    }
    /// The line, the arrow beside it and the light on the card show the next bottle.
    fn guide(&mut self) {
        let Some(b) = self.pot.order.get(self.pot.poured) else { for t in &mut self.guides { t.on(false); } return };
        let y = BOTTOM + self.pot.goal() * HIGH;
        self.guides[0].put(v2(POT.x, y));
        self.guides[1].put(v2(POT.x - WIDE / 2.0 - 0.32, y));
        self.guides[1].paint(BOTTLES[*b]);
        self.guides[2].put(row(self.pot.poured));
    }
    fn build_taste(&mut self, k: &Kit) {
        let root = k.root.get();
        let at = v2(-1.3, -0.55);
        let colour = pick(3);
        self.layers = pot(k, at, &[SAMPLES[colour]]);
        self.layers[0].range(0.0, 0.78);
        self.steam = puffs(k, 10, Color::new(1.0, 1.0, 1.0, 0.5), 7, at + v2(0.0, 1.3), [0.6, 0.7, 0.35, 5.0]);
        self.spoon = thing(k, "task_recipe_spoon.png", v2(-0.55, 1.05), 8);
        self.sample = Thing::new(sign(k, root, v2(-1.17, 1.06), Sign::Dot, 0.34, SAMPLES[colour], 9));
        for (i, c) in shuffled(3).into_iter().enumerate() {
            let g = k.group(root, "swatch", swatch(i));
            shadow(k, g, v2(0.05, -0.07), 1.02, 0.86, 2, 0.3);
            pill(k, g, Vector2::ZERO, v2(1.0, 0.84), Color::rgb(0.97, 0.95, 0.9), 3, 0.1);
            let chip = pill(k, g, v2(0.0, 0.08), v2(0.8, 0.48), SAMPLES[c], 4, 0.07);
            plate_of(k, g, v2(-0.12, -0.27), v2(0.5, 0.09), Color::rgb(0.78, 0.75, 0.7), 4, Form::soft(0.045));
            self.swatches.push((Thing::of(g), Paint::new(chip), SAMPLES[c]));
            if c == colour { self.answer = i; }
        }
    }
    fn oops(&mut self, k: &Kit, words: &'static str, time: f32) { self.errors += 1; self.red = 1.0; self.head.note(k, words, time); }

    fn tick_pour(&mut self, k: &Kit, i: Input) {
        let hit = if i.pressed && self.active.is_none() { (0..3).find(|b| kit::within(i.at, SHELF[*b] + v2(0.0, 0.35), v2(0.3, 0.6))) } else { None };
        if let Some(b) = hit {
            if b == self.pot.order[self.pot.poured] { self.active = Some(b); } else { self.wrong = Some(b); self.oops(k, "NOT THAT ONE YET", 1.2); }
        }
        if !i.down && self.active.take().is_some() && self.pot.stop() {
            self.ticks[self.pot.poured - 1].on(true);
            self.guide();
            if self.pot.poured == 3 { self.ladle.on(true); self.steam.rate = 3.0; }
        }
        let pours = self.active.filter(|_| self.tilt > 0.85);
        self.tilt = towards(self.tilt, if self.active.is_some() { 1.0 } else { 0.0 }, i.dt * 4.0);
        self.stream.on(pours.is_some());
        if let Some(b) = pours {
            self.stream.paint(BOTTLES[b]);
            if self.pot.pour(i.dt) { self.wrong = None; self.active = None; self.stream.on(false); self.oops(k, "TOO MUCH! AGAIN", 1.3); }
        }
        for (f, (a, b)) in self.layers.iter_mut().zip(self.pot.layers()) { f.range(a, b); }
    }
    fn tick_stir(&mut self, k: &Kit, i: Input) {
        self.turn.tick(i);
        self.stir += self.turn.delta.abs();
        let mixed = (self.stir / STIR).min(1.0);
        let d = if self.turn.held { (i.at - self.turn.middle).normalized() } else { v2(self.clock.cos(), self.clock.sin() * 0.3) };
        self.ladle.put(self.turn.middle + v2(d.x * 0.55, d.y * 0.18 - 0.1));
        self.ladle.aim(d.x * -12.0);
        for (f, c) in self.layers.iter_mut().zip(BOTTLES) { f.paint(Color::lerp(c, SAMPLES[0], mixed)); }
        self.steam.rate = 3.0 + 5.0 * mixed;
        if mixed < 1.0 { return; }
        self.head.note(k, "LET IT STEEP", 9.0);
        if let Some(t) = k.task.get().live() { t.set_TimerStarted(Timer::Started); t.set_TaskTimer(WAIT); }
        self.ladle.on(false);
        self.leave = true;
    }
    fn tick_mix(&mut self, k: &Kit, i: Input) {
        if self.leave { return; }
        if self.pot.poured < 3 { self.tick_pour(k, i); } else { self.stream.on(false); self.tick_stir(k, i); }
        self.head.tick(k, i.dt, if self.pot.poured < 3 { "POUR AS THE CARD SAYS" } else { "NOW STIR" });
        self.guides[3].put(row(self.pot.poured.min(2)) + v2(1.0 + 0.06 * (self.clock * 6.0).sin(), 0.0));
        for (n, b) in self.bottles.iter_mut().enumerate() {
            let own = self.active == Some(n);
            let mut p = Vector2::lerp(b.at(), if own { POUR_AT } else { SHELF[n] }, i.dt * 14.0);
            if !own && self.wrong == Some(n) { p = p + shake(self.red, self.clock, 0.08); }
            b.put(p);
            b.aim(if own { TILT * self.tilt } else { 0.0 });
        }
        if let Some(b) = self.active.filter(|_| self.tilt > 0.85) {
            let mouth = self.bottles[b].at() + to(TILT * self.tilt + 90.0) * 0.8;
            self.stream.fall(mouth, v2(mouth.x + 0.04, BOTTOM + self.pot.level * HIGH), 0.08, 0.015, self.clock);
        }
    }
    fn tick_taste(&mut self, k: &Kit, i: Input) {
        let sway = v2(0.0, (self.clock * 2.0).sin() * 0.02);
        self.sample.put(v2(-1.17, 1.06) + sway);
        self.spoon.put(v2(-0.55, 1.05) + sway);
        self.head.tick(k, i.dt, if self.done { "PERFECT BATCH" } else { "MATCH THE SAMPLE" });
        for (n, s) in self.swatches.iter_mut().enumerate() { s.0.put(swatch(n) + if self.wrong == Some(n) { shake(self.red, self.clock, 0.08) } else { Vector2::ZERO }); }
        if self.done {
            self.since += i.dt;
            return self.swatches[self.answer].0.grow(1.0 + 0.1 * (self.since.min(0.5) * core::f32::consts::TAU).sin());
        }
        if !i.pressed { return; }
        let Some(n) = (0..3).find(|n| !self.crossed[*n] && kit::within(i.at, swatch(*n), v2(0.48, 0.42))) else { return };
        if n == self.answer { self.done = true; return self.head.note(k, "PERFECT BATCH", 0.0); }
        self.wrong = Some(n);
        self.crossed[n] = true;
        let c = self.swatches[n].2;
        self.swatches[n].1.set(c.alpha(0.3));
        self.oops(k, "NOT QUITE", f32::INFINITY);
    }
}
impl Mechanic for Recipe {
    fn build(&mut self, k: &Kit) {
        self.stage = match k.task.live().map(|t| t.TimerStarted()) { Some(Timer::Started) => Stage::Steep, Some(Timer::Finished) => Stage::Taste, _ => Stage::Mix };
        self.head = Head::new(k, WALD, "task_recipe_scene.png", match self.stage { Stage::Mix => "POUR AS THE CARD SAYS", Stage::Steep => "", Stage::Taste => "MATCH THE SAMPLE" });
        if self.stage == Stage::Taste { self.build_taste(k) } else { self.build_mix(k) }
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        less(&mut self.red, i.dt * 2.5);
        self.steam.tick(i.dt);
        match self.stage {
            Stage::Mix => self.tick_mix(k, i),
            Stage::Taste => self.tick_taste(k, i),
            Stage::Steep if self.leave => {}
            Stage::Steep => {
                let task = k.task.get().live();
                if task.is_some_and(|t| t.TimerStarted() == Timer::Finished) { self.leave = true; return self.head.note(k, "READY TO TASTE", 9.0); }
                let left = task.map_or(0.0, |t| t.TaskTimer()).max(0.0).ceil() as i64;
                self.head.number(left, || format!("{}  {left}s", k.t("STEEPING")));
            }
        }
    }
    fn progress(&self) -> f32 {
        if self.done { return 1.0; }
        if self.stage != Stage::Mix { return 0.5; }
        0.5 * ((self.pot.poured as f32 + self.pot.part()) / 3.0 * 0.75 + (self.stir / STIR).min(1.0) * 0.25)
    }
    fn done(&self) -> bool { self.done }
    fn leave(&self) -> bool { self.leave }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            match self.stage {
                Stage::Taste => { let p = swatch(self.answer); self.script.wait(p, 0.5).tap(p); }
                Stage::Steep => {}
                Stage::Mix if self.pot.poured < 3 => {
                    // the bottle needs a moment until it pours
                    if let Some(b) = self.active { let p = SHELF[b] + v2(0.0, 0.35); return (p, self.pot.level < self.pot.goal() - 0.012); }
                    if self.tilt == 0.0 { let p = SHELF[self.pot.order[self.pot.poured]] + v2(0.0, 0.35); self.script.wait(p, 0.3).part(p, p, 0.05, true); }
                }
                Stage::Mix => { self.script.arc(self.turn.middle, 0.9, 0.0, 800.0, 1.9); }
            }
        }
        self.script.next(dt)
    }
}
#[test]
fn as_the_card_says() {
    let mut p = Pot { order: vec![2, 0, 1], amount: [0.2, 0.3, 0.25], ..Pot::default() };
    assert!(!p.pour(0.5) && !p.stop(), "0.13 of 0.2 is not enough");
    assert_eq!(p.poured, 0);
    assert!(!p.pour(0.2) && p.stop());
    assert_eq!((p.poured, p.level, p.goal()), (1, 0.2, 0.5));
    assert!(!p.pour(1.0) && p.pour(0.5), "too much");
    assert_eq!(p.level, 0.2, "and out again");
    p.pour(1.0);
    assert_eq!(p.layers()[2], (0.0, 0.2));
    assert_eq!(p.layers()[0].0, 0.2);
    assert_eq!(p.layers()[1].0, p.layers()[1].1);
}
