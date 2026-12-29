//! Three piles of snow on the grate, two scoops each: take one and throw it aside fast, or it slides off.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const N: usize = 3;
const SCOOPS: i32 = 2;
const REACH: f32 = 0.6;
const AWAY: f32 = 1.0;
const FAST: f32 = 5.5;
const GRATE: Vector2 = v2(0.0, -0.4);
const SPOTS: [Vector2; N] = [v2(-1.4, -0.2), v2(0.0, -0.6), v2(1.4, -0.15)];
const PILE: &str = "task_shovel_pile.png";
#[derive(Default)]
struct Pile { of: Thing, at: Vector2, left: i32 }
impl Pile { fn show(&mut self, size: f32) { let k = self.left as f32 / SCOOPS as f32; self.of.on(self.left > 0); self.of.stretch(size * lerp(0.5, 1.0, k), size * lerp(0.45, 1.0, k)); } }
#[derive(Default)]
pub struct Shovel { l: Vec<Pile>, shovel: Thing, load: Thing, bits: Sparks, say: Say, from: Option<usize>, grab: Vector2, last: Option<Vector2>, speed: Vector2, end: f32, steams: f32, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Shovel {
    fn left(&self) -> i32 { self.l.iter().map(|p| p.left).sum() }
    fn chunk(&self, k: &Kit) -> Thing { let mut c = thing(k, PILE, self.shovel.at(), 12); c.grow(0.45); c }
}
impl Mechanic for Shovel {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        k.sprite(root, "task_shovel_grate.png", GRATE, 1);
        self.l = SPOTS.iter().enumerate().map(|(i, s)| { let at = *s + v2(roll(-0.2, 0.2), roll(-0.15, 0.15)); Pile { of: thing(k, PILE, at, 3 + i as i32), at, left: SCOOPS } }).collect();
        let g = k.group(root, "shovel", v2(2.4, 1.1));
        kit::set_order(g.transform(), 10);
        k.sprite(g, "task_shovel_shovel.png", v2(0.38, 0.36), 10);
        self.shovel = Thing::of(g);
        self.load = Thing::new(k.sprite(g, PILE, v2(0.05, 0.08), 11)).hidden();
        self.load.grow(0.45);
        self.say = head(k, "SCOOP THE SNOW AND FLICK IT AWAY FAST");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.bits.tick(i.dt);
        if self.done() {
            self.end += i.dt;
            self.steams -= i.dt;
            if self.end < 1.2 && self.steams <= 0.0 {
                self.steams = 0.12;
                let mut s = thing(k, "task_shovel_steam.png", GRATE + v2(roll(-1.8, 1.8), roll(-0.6, 0.5)), 12);
                s.grow(0.6);
                self.bits.add(s, v2(roll(-0.2, 0.2), 0.9), 0.9, 0.0, 0.0, 0.6);
            }
        }
        let last = self.last.replace(i.at).unwrap_or(i.at);
        if i.dt > 0.0 { self.speed = Vector2::lerp(self.speed, (i.at - last) / i.dt, 0.5); }
        self.shovel.put(i.at);
        self.shovel.aim(if self.from.is_some() { (-self.speed.x * 2.5).clamp(-30.0, 30.0) } else if i.down { -10.0 } else { 0.0 });
        if self.done() { return; }
        if i.pressed && self.from.is_none() {
            self.from = self.l.iter().position(|p| p.left > 0 && i.at.distance(p.at) <= REACH);
            let Some(n) = self.from else { return };
            self.grab = i.at;
            self.load.on(true);
            THUD.play(0.3);
            self.l[n].show(0.94);
        }
        let Some(n) = self.from else { return };
        if i.down && i.at.distance(self.grab) < AWAY { return; }
        self.from = None;
        self.load.on(false);
        let thrown = i.down && self.speed.magnitude() >= FAST;
        if thrown { self.l[n].left -= 1; }
        self.l[n].show(1.0);
        if thrown {
            self.bits.add(self.chunk(k), self.speed * 0.6 + v2(0.0, 2.2), 0.7, 7.0, if self.speed.x > 0.0 { -500.0 } else { 500.0 }, 0.0);
            self.bits.burst(k, i.at, 6, Color::WHITE, 1.8, 12, 0.07, 4.0);
            POP.play(0.45);
            if self.done() { THUD.play(0.4); }
            return self.say.told(k, if self.done() { "THE GRATE IS CLEAR" } else { "NICE THROW" });
        }
        self.bits.burst(k, i.at, 5, ICE, 1.0, 12, 0.07, 5.0);
        if i.down { self.errors += 1; SPARK.play(0.35); self.say.told(k, "TOO SLOW: THE SNOW SLID OFF"); }
    }
    fn progress(&self) -> f32 { 1.0 - self.left() as f32 / (N as i32 * SCOOPS) as f32 }
    fn done(&self) -> bool { !self.l.is_empty() && self.left() == 0 }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            if let Some(p) = self.l.iter().find(|p| p.left > 0) {
                let (p, far) = (p.at, p.at + v2(if p.at.x >= 0.0 { 2.2 } else { -2.2 }, 0.5));
                self.script.part(p + v2(0.0, 0.6), p, 0.15, false).part(p, p, 0.08, true).part(p, far, 0.16, true).part(far, p, 0.2, false);
            }
        }
        self.script.next(dt)
    }
}
