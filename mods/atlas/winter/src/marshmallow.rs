//! A marshmallow on a stick: both sides golden. Too low it catches fire and has to be blown out.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::grow;
use games::Input;

const HIGH: f32 = 1.45;
const LOW: f32 = -0.85;
const FIRE: Vector2 = v2(-0.6, -1.45);
const GOLD: f32 = 0.72;
const DARK: f32 = 1.3;
const WORDS: &str = "TOAST BOTH SIDES GOLDEN";
const RAW: Color = Color::rgb(0.97, 0.95, 0.9);
const GOLDEN: Color = Color::rgb(0.9, 0.62, 0.28);
fn shade(v: f32) -> Color {
    if v < GOLD { Color::lerp(RAW, GOLDEN, v / GOLD) } else if v < DARK { Color::lerp(GOLDEN, Color::rgb(0.32, 0.2, 0.12), (v - GOLD) / (DARK - GOLD)) } else { Color::rgb(0.1, 0.08, 0.07) }
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum News { Burns, Out, Burnt, Dark, Golden, Fresh }
/// Without a picture: how brown the sides are and what the fire does.
struct Sugar { side: [f32; 2], down: usize, y: f32, low: f32, fire: f32, gone: f32, golden: bool, clicks: [f32; 3], clock: f32 }
impl Default for Sugar { fn default() -> Self { Sugar { side: [0.0; 2], down: 0, y: 0.8, low: 0.0, fire: 0.0, gone: 0.0, golden: false, clicks: [-10.0; 3], clock: 0.0 } } }
impl Sugar {
    fn spoil(&mut self, n: News) -> Option<News> { *self = Sugar { side: [DARK; 2], gone: 1.0, y: self.y, down: self.down, clock: self.clock, ..Sugar::default() }; Some(n) }
    /// A click turns it round, or blows.
    fn click(&mut self) -> Option<News> {
        if self.fire <= 0.0 { self.down = 1 - self.down; return None; }
        self.clicks.rotate_left(1);
        self.clicks[2] = self.clock;
        if self.clock - self.clicks[0] > 0.9 { return None; }
        (self.fire, self.low) = (0.0, 0.0);
        Some(News::Out)
    }
    fn tick(&mut self, dt: f32, want: f32) -> Option<News> {
        self.clock += dt;
        if self.golden { self.y = atlas_mechanics::tools::towards(self.y, HIGH, dt * 2.0); return None; }
        if self.gone > 0.0 {
            self.gone -= dt;
            if self.gone > 0.0 { return None; }
            *self = Sugar { y: HIGH, clock: self.clock, down: self.down, ..Sugar::default() };
            return Some(News::Fresh);
        }
        self.y = atlas_mechanics::tools::towards(self.y, want.clamp(LOW, HIGH), dt * 7.0);
        let mut news = None;
        if self.fire > 0.0 {
            self.fire += dt;
            self.side[self.down] += 0.5 * dt;
            self.side[1 - self.down] += 0.25 * dt;
            if self.fire >= 2.0 { return self.spoil(News::Burnt); }
        } else {
            let near = (HIGH - self.y) / (HIGH - LOW);
            self.side[self.down] += (0.03 + near * near * 0.75) * dt;
            self.low = if self.y < -0.45 { self.low + dt } else { (self.low - dt).max(0.0) };
            if self.low >= 0.45 { self.fire = 0.001; self.clicks = [-10.0; 3]; news = Some(News::Burns); }
        }
        if self.side.iter().any(|s| *s >= DARK) { return self.spoil(News::Dark); }
        if self.fire <= 0.0 && self.side.iter().all(|s| *s >= GOLD) { self.golden = true; return Some(News::Golden); }
        news
    }
}
#[derive(Default)]
pub struct Marshmallow { s: Sugar, fire: Thing, all: Thing, halves: [Thing; 2], flame: Thing, sides: Vec<([Thing; 2], Thing)>, head: Head, smoke: Puffs, embers: Puffs, flip: f32, since: f32, errors: u32, #[cfg(feature = "play")] pause: f32 }
impl Mechanic for Marshmallow {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let sugar = |parent, at, order| [("task_stickroast_top.png", 0.0), ("task_stickroast_bottom.png", 1.0)].map(|(f, y)| { let mut t = held(k, parent, f, at, order, v2(0.5, y)); t.paint(RAW); t });
        self.head = Head::new(k, WALD, "task_stickroast_scene.png", WORDS);
        self.fire = thing(k, "task_stickroast_fire.png", FIRE, 2);
        self.embers = puffs(k, 10, Color::new(1.0, 0.75, 0.3, 0.95), 3, FIRE + v2(0.0, 0.4), [0.6, 1.1, 0.08, 7.0]);
        self.smoke = puffs(k, 8, Color::new(0.25, 0.23, 0.22, 0.6), 9, Vector2::ZERO, [0.1, 0.9, 0.3, 0.0]);
        self.all = Thing::of(k.group(root, "marshmallow", v2(FIRE.x, self.s.y)));
        held(k, self.all.o(), "task_stickroast_stick.png", v2(-0.15, 0.0), 5, v2(0.02, 0.5));
        self.halves = sugar(self.all.o(), Vector2::ZERO, 6);
        self.flame = held(k, self.all.o(), "task_stickroast_flame.png", v2(0.0, 0.25), 7, v2(0.5, 0.1)).hidden();
        let board = v2(-2.65, 0.3);
        shadow(k, root, board + v2(0.07, -0.12), 1.0, 2.0, 2, 0.3);
        pill(k, root, board, v2(1.0, 2.0), Color::rgb(0.42, 0.28, 0.17), 3, 0.16);
        plate_of(k, root, board, v2(0.78, 1.78), Color::rgb(0.3, 0.2, 0.13), 4, Form::soft(0.12));
        for i in 0..2 {
            let at = board + v2(0.0, 0.45 - i as f32 * 0.9);
            let g = k.group(root, "side", at);
            grow(g.transform(), 0.8);
            self.sides.push((sugar(g, v2(0.0, 0.02), 5), Thing::new(sign(k, root, at + v2(0.3, -0.3), Sign::Tick, 0.32, Color::rgb(0.45, 0.95, 0.45), 6)).hidden()));
        }
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.embers.tick(i.dt);
        self.smoke.tick(i.dt);
        less(&mut self.flip, i.dt * 6.0);
        self.head.tick(k, i.dt, if self.s.golden { "PERFECTLY GOLDEN" } else if self.s.fire > 0.0 { "ON FIRE! CLICK FAST TO BLOW" } else { WORDS });
        let t = self.s.clock;
        self.fire.stretch(1.0 + 0.03 * (t * 8.0).sin(), 1.0 + 0.06 * (t * 11.0).sin());
        let mut news = if i.pressed && self.s.gone <= 0.0 && !self.s.golden { if self.s.fire <= 0.0 { self.flip = 1.0; } self.s.click() } else { None };
        news = news.or(self.s.tick(i.dt, i.at.y));
        match news {
            Some(News::Out) => self.head.note(k, "PHEW", 0.8),
            Some(News::Burnt) => { self.errors += 1; self.head.note(k, "BURNT! A NEW ONE", 1.6); }
            Some(News::Dark) => { self.errors += 1; self.head.note(k, "TOO DARK! A NEW ONE", 1.6); }
            _ => {}
        }
        let burns = self.s.fire > 0.0;
        self.flame.on(burns);
        self.flame.stretch(0.9 + 0.15 * (t * 17.0).sin(), 0.9 + 0.2 * (t * 23.0).sin());
        (self.smoke.from, self.smoke.rate) = (v2(FIRE.x, self.s.y + 0.4), if burns { 6.0 } else { 0.0 });
        self.all.put(v2(FIRE.x, self.s.y));
        let (mut x, mut y) = (1.0, 1.0 - (self.flip * core::f32::consts::PI).sin() * 0.85);
        if self.s.golden { self.since += i.dt; (x, y) = (1.0 + 0.06 * (1.0 - self.since * 2.0).max(0.0), 1.0); }
        for (n, h) in self.halves.iter_mut().enumerate() { h.stretch(x, y); h.paint(shade(self.s.side[if n == 0 { 1 - self.s.down } else { self.s.down }])); }
        for ((halves, tick), v) in self.sides.iter_mut().zip(self.s.side) { for h in halves { h.paint(shade(v)); } tick.on((GOLD..=1.1).contains(&v)); }
    }
    fn progress(&self) -> f32 { if self.s.golden { 1.0 } else { self.s.side.iter().map(|s| s.min(GOLD)).sum::<f32>() / (2.0 * GOLD) * 0.95 } }
    fn done(&self) -> bool { self.s.golden }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.pause -= dt;
        if self.s.fire > 0.0 { return (v2(FIRE.x, HIGH), self.s.clock % 0.16 < 0.08); }
        let turn = self.pause <= 0.0 && self.s.side[self.s.down] >= 0.86 && self.s.side[1 - self.s.down] < GOLD;
        if turn { self.pause = 0.25; }
        (v2(FIRE.x, 0.05), turn)
    }
}
#[test]
fn golden_dark_and_on_fire() {
    let run = |s: &mut Sugar, y: f32| (0..6000).find_map(|n| s.tick(0.01, y).map(|e| (e, n / 100)));
    let mut s = Sugar { y: 0.05, ..Sugar::default() };
    while s.side[0] < 0.86 { assert_eq!(s.tick(0.01, 0.05), None); }
    assert_eq!(s.click(), None);
    assert_eq!(run(&mut s, 0.05).unwrap().0, News::Golden);
    let mut s = Sugar { y: 0.05, ..Sugar::default() };
    assert_eq!(run(&mut s, 0.05).unwrap().0, News::Dark, "never turned");
    assert_eq!(run(&mut s, HIGH), Some((News::Fresh, 1)));
    let mut s = Sugar::default();
    assert_eq!(run(&mut s, LOW).unwrap().0, News::Burns);
    assert_eq!((s.click(), s.click()), (None, None));
    assert_eq!(s.click(), Some(News::Out), "three fast ones");
    let mut s = Sugar { y: -0.46, ..Sugar::default() };
    assert_eq!(run(&mut s, -0.46).unwrap().0, News::Burns);
    assert_eq!(run(&mut s, HIGH).unwrap().0, News::Burnt);
}
