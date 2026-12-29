//! Shoot snow onto the four bare patches of the slope.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const N: usize = 4;
const DOTS: usize = 14;
const NEAR: f32 = 0.5;
const FLIES: f32 = 0.45;
const RELOADS: f32 = 0.45;
const LONG: f32 = 1.0;
const AXLE: Vector2 = v2(-2.5, -1.3);
const LOW: Vector2 = v2(-1.5, -1.35);
const HIGH: Vector2 = v2(2.55, 1.15);
/// The way of a ball, over the place it goes to.
#[derive(Default, Clone, Copy, PartialEq)]
struct Shot { from: Vector2, to: Vector2, high: f32, lean: f32 }
impl Shot {
    fn new(mouse: Vector2) -> Shot {
        let goal = v2(mouse.x.clamp(LOW.x - 0.3, HIGH.x + 0.2), mouse.y.clamp(LOW.y - 0.2, HIGH.y + 0.4));
        let high = 0.5 + 0.15 * AXLE.distance(goal);
        let lean = angle(goal - AXLE + v2(0.0, 4.0 * high)).clamp(15.0, 85.0);
        Shot { from: AXLE + to(lean) * LONG, to: goal, high, lean }
    }
    fn at(self, t: f32) -> Vector2 { Vector2::lerp(self.from, self.to, t) + v2(0.0, self.high * 4.0 * t * (1.0 - t)) }
}
/// Four places far enough from each other and from the cannon.
fn places(roll: &mut dyn FnMut(f32, f32) -> f32) -> Vec<Vector2> {
    let mut l: Vec<Vector2> = Vec::new();
    for _ in 0..400 {
        let p = v2(roll(LOW.x, HIGH.x), roll(LOW.y, HIGH.y));
        if l.len() < N && p.distance(AXLE) > 1.6 && l.iter().all(|q| p.distance(*q) >= 1.25) { l.push(p); }
    }
    while l.len() < N { l.push(v2(-1.0 + l.len() as f32 * 1.2, 0.4 * (l.len() % 2) as f32)); }
    l
}
#[derive(Default)]
struct Patch { at: Vector2, bare: Thing, snow: Thing, white: Option<f32> }
#[derive(Default)]
pub struct SnowCannon { l: Vec<Patch>, barrel: Thing, ball: Thing, dots: Vec<(Thing, Vector2)>, bits: Sparks, say: Say, aim: Shot, shot: Shot, flies: Option<f32>, reload: f32, kick: f32, #[cfg(feature = "play")] script: kit::Script }
impl SnowCannon {
    fn land(&mut self, k: &Kit) {
        self.ball.on(false);
        let at = self.shot.to;
        let hit = self.l.iter_mut().filter(|p| p.white.is_none() && p.at.distance(at) < NEAR).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
        let (n, fast) = if hit.is_some() { (12, 2.2) } else { (7, 1.4) };
        self.bits.burst(k, at, n, Color::WHITE, fast, 9, 0.08, 3.0);
        let Some(p) = hit else { SPARK.play(0.25); return self.say.told(k, "MISSED: AIM AT A BARE PATCH") };
        p.white = Some(0.0);
        p.snow.on(true);
        POP.play(0.5);
        self.say.told(k, if self.done() { "THE PISTE IS WHITE AGAIN" } else { "GOOD SHOT" });
        if self.done() { for d in &mut self.dots { d.0.on(false); } }
    }
}
impl Mechanic for SnowCannon {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        k.sprite(root, "task_snowcannon_slope.png", v2(0.0, -0.1), 1);
        self.l = places(&mut roll).into_iter().map(|at| Patch { at, bare: thing(k, "task_snowcannon_patch.png", at, 2), snow: thing(k, "task_snowcannon_snow.png", at + v2(0.0, 0.03), 3).hidden(), white: None }).collect();
        self.dots = (0..DOTS).map(|_| (Thing::new(disc(k, root, AXLE, 0.1, Color::WHITE.alpha(0.85), 9)), AXLE)).collect();
        k.sprite(root, "task_snowcannon_base.png", v2(-2.55, -1.58), 6);
        self.barrel = pivot(k, root, "task_snowcannon_barrel.png", AXLE, v2(LONG * 0.5, 0.0), 7);
        self.ball = Thing::new(disc(k, root, AXLE, 0.3, Color::WHITE, 10)).hidden();
        self.say = head(k, "AIM AT THE BARE PATCHES AND CLICK");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.bits.tick(i.dt);
        less(&mut self.reload, i.dt);
        for p in &mut self.l {
            let Some(t) = p.white.as_mut().filter(|t| **t < 1.0) else { continue };
            *t = (*t + i.dt / 0.3).min(1.0);
            p.snow.grow(if *t < 0.5 { lerp(0.3, 1.15, *t * 2.0) } else { lerp(1.15, 1.0, *t * 2.0 - 1.0) });
            p.bare.paint(Color::WHITE.alpha(1.0 - *t));
        }
        if let Some(t) = &mut self.flies {
            *t = (*t + i.dt / FLIES).min(1.0);
            self.ball.put(self.shot.at(*t));
            self.ball.grow(0.3 * (1.0 + 0.3 * (*t * core::f32::consts::PI).sin()));
            if *t >= 1.0 { self.flies = None; self.land(k); }
        }
        self.kick = if self.kick < 1e-3 { 0.0 } else { self.kick * (1.0 - i.dt * 10.0).max(0.0) };
        self.barrel.stretch(1.0 - 0.12 * self.kick, 1.0 + 0.1 * self.kick);
        if self.done() { return; }
        let seen = Color::WHITE.alpha(if self.reload > 0.0 { 0.3 } else { 0.85 });
        let aim = Shot::new(i.at);
        let moved = core::mem::replace(&mut self.aim, aim) != aim;
        self.barrel.aim(aim.lean);
        for (n, d) in self.dots.iter_mut().enumerate() { d.0.paint(seen); if moved { d.0.put(aim.at((n + 1) as f32 / (DOTS + 1) as f32)); } }
        if i.pressed && self.flies.is_none() && self.reload <= 0.0 {
            (self.shot, self.flies, self.reload, self.kick) = (aim, Some(0.0), RELOADS, 1.0);
            self.ball.put(aim.from);
            self.ball.on(true);
            THUD.play(0.45);
            self.bits.burst(k, aim.from, 5, Color::WHITE, 1.4, 9, 0.06, 2.0);
        }
    }
    fn progress(&self) -> f32 { self.l.iter().filter(|p| p.white.is_some()).count() as f32 / N as f32 }
    fn done(&self) -> bool { !self.l.is_empty() && self.l.iter().all(|p| p.white.is_some()) }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { if let Some(p) = self.l.iter().find(|p| p.white.is_none()) { self.script.part(self.aim.to, p.at, 0.3, false).tap(p.at).wait(p.at, FLIES + 0.15); } }
        self.script.next(dt)
    }
}
#[test]
fn a_ball_lands_where_one_aims() {
    for m in [LOW, HIGH, v2(0.5, 0.0), v2(9.0, 9.0)] { let s = Shot::new(m); assert!(s.at(1.0).distance(s.to) < 1e-4 && s.at(0.0) == s.from); }
    assert!(Shot::new(HIGH).to == HIGH);
}
#[test]
fn patches_are_apart() {
    let mut d = dice(5);
    for _ in 0..200 {
        let l = places(&mut |a, b| a + (b - a) * d(1000) as f32 / 1000.0);
        assert_eq!(l.len(), N);
        for (i, p) in l.iter().enumerate() { assert!(l[..i].iter().all(|q| p.distance(*q) > 2.0 * NEAR), "{l:?}"); }
    }
}
