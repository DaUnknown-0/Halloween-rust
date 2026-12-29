//! Strike a match fast over the box, then light the four candles, shortest wick first. One match lasts for two.
use crate::{parts::*, shapes::{sign, *}};
use atlas_base::prelude::*;
use games::Input;

const COUNT: usize = 4;
const STRIKES: f32 = 5.0;
const BURNS: f32 = 5.5;
const LIGHTS: f32 = 0.35;
const REACH: f32 = 0.32;
const BOX: Vector2 = v2(-2.35, -1.2);
const STRIP: Vector2 = v2(-2.35, -0.92);
const HALF: Vector2 = v2(0.6, 0.13);
const X: [f32; COUNT] = [-0.6, 0.3, 1.2, 2.1];
const BASE: f32 = -1.0;
const TALL: f32 = 1.25;
const WICKS: [f32; COUNT] = [0.09, 0.17, 0.25, 0.33];
const PIECE: Vector2 = v2(0.5, 0.1);
#[derive(Default)]
struct Candle { of: Thing, flame: Thing, ember: Thing, top: Vector2, rank: usize, lit: bool, hiss: f32, touch: f32, told: bool }
#[derive(Default, Clone, Copy, PartialEq)]
enum Match { #[default] InBox, Fresh, Burning, Spent }
#[derive(Default)]
pub struct Matches { l: Vec<Candle>, stick: Thing, flame: Thing, sparks: Puffs, smoke: Puffs, head: Head, is: Match, at: Vector2, last: Vector2, strip: bool, burnt: f32, by_this: usize, lit: usize, clock: f32, errors: u32, #[cfg(feature = "play")] since: f32 }
impl Matches {
    fn out(&mut self, k: &Kit, words: &'static str) {
        self.is = Match::Spent;
        self.flame.on(false);
        self.stick.paint(Color::rgb(0.3, 0.27, 0.25));
        burst(&mut self.smoke, self.at, 30.0, 0.1);
        self.head.note(k, words, 1.3);
    }
}
impl Mechanic for Matches {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, WALD, "task_matchlight_scene.png", "STRIKE A MATCH");
        for (x, rank) in X.into_iter().zip(shuffled(COUNT)) {
            let of = held(k, root, "task_matchlight_candle.png", v2(x, BASE), 3, v2(0.5, 0.0));
            let (y, long, top) = (BASE + TALL - 0.1, WICKS[rank] + 0.1, v2(x, BASE + TALL + WICKS[rank]));
            stroke(k, &[v2(x, y), v2(x - 0.018, y + long * 0.35), v2(x - 0.012, y + long * 0.7), v2(x + 0.006, y + long)], Color::rgb(0.14, 0.11, 0.09), 0.035, 4).set_endWidth(0.025);
            let ember = Thing::new(sign(k, root, top, Sign::Dot, 0.075, Color::rgb(1.0, 0.42, 0.12), 7)).hidden();
            let flame = held(k, root, "task_matchlight_flame.png", top - v2(0.0, 0.04), 6, PIECE).hidden();
            self.l.push(Candle { of, flame, ember, top, rank, ..Candle::default() });
        }
        k.sprite(root, "task_matchlight_wreath.png", v2(0.75, -1.15), 5);
        shadow(k, root, BOX + v2(0.06, -0.38), 1.45, 0.2, 2, 0.35);
        k.sprite(root, "task_matchlight_box.png", BOX, 3);
        self.stick = held(k, root, "task_matchlight_match.png", BOX, 8, v2(0.95, 0.5));
        self.flame = held(k, self.stick.o(), "task_matchlight_flame.png", Vector2::ZERO, 9, PIECE).hidden();
        self.stick.on(false);
        self.sparks = puffs(k, 10, Color::rgb(1.0, 0.8, 0.35), 10, BOX, [0.08, 0.25, 0.07, 0.0]);
        self.smoke = puffs(k, 8, Color::new(0.6, 0.6, 0.62, 0.5), 10, BOX, [0.05, 0.6, 0.18, 0.0]);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        let t = self.clock;
        self.sparks.tick(i.dt);
        self.smoke.tick(i.dt);
        self.head.tick(k, i.dt, if self.done() { "ALL FOUR ARE BURNING" } else { match self.is { Match::Burning => "SHORTEST WICK FIRST", Match::Spent => "TAKE A NEW MATCH", _ => "STRIKE A MATCH" } });
        for (n, c) in self.l.iter_mut().enumerate() {
            less(&mut c.hiss, i.dt * 2.0);
            c.of.put(v2(X[n], BASE) + shake(c.hiss, t, 0.05));
            if !c.lit { continue; }
            let n = n as f32;
            c.flame.stretch(0.9 + 0.1 * (t * 13.0 + n).sin(), 0.9 + 0.15 * (t * 17.0 + n * 2.0).sin());
            c.ember.paint(Color::rgb(1.0, 0.42 + 0.15 * (t * 9.0 + n).sin(), 0.12));
        }
        self.sparks.rate = 0.0;
        if self.done() { return self.stick.on(false); }
        if i.pressed && self.is == Match::InBox && kit::within(i.at, BOX, v2(0.75, 0.45)) {
            (self.is, self.burnt, self.by_this) = (Match::Fresh, 0.0, 0);
            self.stick.paint(Color::WHITE);
            self.stick.on(true);
        }
        if !i.down { self.is = Match::InBox; self.strip = false; self.flame.on(false); self.stick.on(false); }
        let speed = if i.dt > 0.0 { i.at.distance(self.last) / i.dt } else { 0.0 };
        self.last = i.at;
        if self.is == Match::InBox { return; }
        self.at = i.at;
        self.stick.put(i.at);
        let strip = kit::within(i.at, STRIP, HALF);
        if self.is == Match::Fresh && strip && self.strip {
            (self.sparks.from, self.sparks.rate) = (i.at, 25.0);
            if speed >= STRIKES { self.is = Match::Burning; self.flame.on(true); self.head.fresh(); }
        }
        self.strip = strip;
        self.stick.aim(if self.is == Match::Burning { 25.0 } else { 0.0 });
        if self.is != Match::Burning { return; }
        self.burnt += i.dt;
        let left = 1.0 - self.burnt / BURNS;
        self.flame.stretch(0.6 + 0.4 * left, 0.6 + 0.4 * left + 0.1 * (t * 20.0).sin());
        self.stick.paint(Color::lerp(Color::rgb(0.35, 0.3, 0.28), Color::WHITE, left));
        if left <= 0.0 { return self.out(k, "THE MATCH WENT OUT"); }
        let mut wrong = None;
        for c in self.l.iter_mut().filter(|c| !c.lit) {
            if self.at.distance(c.top) > REACH { (c.touch, c.told) = (0.0, false); continue; }
            c.touch += i.dt;
            if c.touch < LIGHTS || c.told { continue; }
            if c.rank != self.lit { (c.told, c.hiss) = (true, 1.0); wrong = Some(c.top); continue; }
            c.lit = true;
            c.flame.on(true);
            c.ember.on(true);
            self.lit += 1;
            self.by_this += 1;
            break;
        }
        if let Some(top) = wrong { self.errors += 1; burst(&mut self.smoke, top, 30.0, 0.1); self.head.note(k, "WRONG ORDER", 1.2); }
        if self.done() { self.head.fresh(); } else if self.by_this >= 2 { self.out(k, "TAKE A NEW MATCH"); }
    }
    fn progress(&self) -> f32 { self.lit as f32 / COUNT as f32 }
    fn done(&self) -> bool { self.lit >= COUNT }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.since += dt;
        let side = v2(HALF.x * 0.9, 0.0);
        match self.is {
            Match::InBox => { let down = self.since > 0.4; if down { self.since = 0.0; } (BOX, down) }
            Match::Fresh if self.since < 0.5 => (Vector2::lerp(STRIP - side, STRIP + side, (self.since - 0.15) / 0.15), true),
            Match::Burning => { self.since = 0.0; let c = self.l.iter().find(|c| c.rank == self.lit).unwrap(); (self.at.move_towards(c.top + v2(0.0, 0.05), dt * 9.0), true) }
            _ => { self.since = 0.0; (BOX, false) }
        }
    }
}
#[test]
fn one_wick_at_a_time() {
    assert!(X.windows(2).all(|p| p[1] - p[0] > REACH * 2.0));
    assert!(WICKS.windows(2).all(|p| p[1] - p[0] > 0.07), "one can see which is shorter");
    assert!(HALF.x * 1.8 / 0.15 > STRIKES);
}
