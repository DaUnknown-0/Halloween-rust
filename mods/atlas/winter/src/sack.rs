//! The waste paper of the presents: five pieces into the sack and a cord around it, then the sack flies into the chute.
use crate::shapes::{sign, *};
use atlas_base::{kit::Rotary, prelude::*};
use atlas_mechanics::tools::*;
use games::Input;

const PIECES: usize = 5;
const TURNS: f32 = 720.0;
const SACK: Vector2 = v2(1.55, -0.45);
const MOUTH: Vector2 = v2(1.55, 0.55);
struct Piece { of: Gc<SpriteRenderer>, home: Vector2, at: Vector2, fly: Option<(f32, Vector2, Vector2)> }
#[derive(Default)]
pub struct Fill { pieces: Vec<Piece>, open: Gc<SpriteRenderer>, closed: Gc<SpriteRenderer>, cord: Curve, inside: usize, drag: Option<(usize, Vector2)>, turn: Rotary, turned: f32, shut: f32, says: Say, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Fill {
    fn fullness(&self) { let k = self.inside as f32 / PIECES as f32; stretch(self.open.transform(), lerp(0.86, 1.06, k), lerp(0.92, 1.04, k)); }
    fn tie(&self, k: f32) {
        self.cord.draw(11, |s| { let d = to(s * 360.0); MOUTH + v2(d.x * lerp(0.95, 0.22, k), d.y * lerp(0.28, 0.1, k) - 0.15) });
        stretch(self.open.transform(), lerp(1.06, 0.9, k), 1.04);
    }
}
impl Mechanic for Fill {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        self.open = Gc::new(k.sprite(root, "task_sack_open.png", SACK, 10));
        self.fullness();
        self.closed = Gc::new(k.sprite(root, "task_sack_closed.png", SACK - v2(0.0, 0.2), 10));
        hide(self.closed.get());
        let mut spots: Vec<Vector2> = (0..6).map(|i| v2(-2.55 + (i % 3) as f32 * 1.1, 0.95 - (i / 3) as f32 * 1.75)).collect();
        shuffle(&mut spots, &mut pick);
        let mut kinds: Vec<usize> = (0..PIECES).collect();
        shuffle(&mut kinds, &mut pick);
        self.pieces = kinds.into_iter().zip(spots).enumerate().map(|(i, (kind, spot))| {
            let home = spot + v2(roll(-0.2, 0.2), roll(-0.2, 0.2));
            let r = k.sprite(root, &format!("task_sack_item{kind}.png"), home, 12 + i as i32);
            aim(r.transform(), roll(-25.0, 25.0));
            Piece { of: Gc::new(r), home, at: home, fly: None }
        }).collect();
        self.turn = Rotary::new(MOUTH, 0.25, 1.6);
        self.cord = Curve::new(k.line(root, Color::rgb(0.92, 0.82, 0.45), 0.07, 11, 33), 33);
        self.cord.of.set_enabled(false);
        self.says = head(k, "PUT THE PAPER IN THE SACK");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        for p in &mut self.pieces {
            let Some((t, from, goal)) = &mut p.fly else { continue };
            if *t >= 1.0 { continue; }
            *t = (*t + i.dt / 0.3).min(1.0);
            let s = smooth(*t);
            put(p.of.transform(), Vector2::lerp(*from, *goal, s) + v2(0.0, (s * core::f32::consts::PI).sin() * 0.35));
            grow(p.of.transform(), lerp(1.0, 0.55, s));
        }
        if self.done {
            if self.shut < 0.3 {
                self.shut += i.dt;
                let s = 1.0 + ((self.shut / 0.3).min(1.0) * core::f32::consts::PI).sin() * 0.12;
                stretch(self.closed.transform(), s, 2.0 - s);
            }
            return;
        }
        if self.inside < PIECES {
            if i.pressed && self.drag.is_none() {
                let near = self.pieces.iter().enumerate().filter(|p| p.1.fly.is_none()).map(|(n, p)| (n, i.at.distance(p.at))).min_by(|a, b| a.1.total_cmp(&b.1));
                self.drag = near.filter(|n| n.1 < 0.6).map(|(n, _)| (n, self.pieces[n].at - i.at));
                if let Some((n, _)) = self.drag { grow(self.pieces[n].of.transform(), 1.1); }
            }
            let Some((n, off)) = self.drag else { return };
            let p = &mut self.pieces[n];
            p.at = i.at + off;
            put(p.of.transform(), p.at);
            if i.down { return; }
            self.drag = None;
            if !kit::within(i.at, SACK, v2(1.15, 1.35)) {
                p.at = p.home;
                put(p.of.transform(), p.home);
                return grow(p.of.transform(), 1.0);
            }
            p.fly = Some((0.0, p.at, MOUTH + v2(roll(-0.45, 0.45), self.inside as f32 * 0.06 - 0.05)));
            layer(p.of.get(), 9);
            self.inside += 1;
            self.fullness();
            THUD.play(0.35);
            if self.inside == PIECES { self.tie(0.0); self.cord.of.set_enabled(true); self.says.told(k, "TIE THE CORD: CIRCLE THE TOP"); }
            return;
        }
        self.turn.tick(i);
        if self.turn.delta == 0.0 { return; }
        self.turned += self.turn.delta.abs();
        self.tie((self.turned / TURNS).min(1.0));
        if self.turned < TURNS { return; }
        self.done = true;
        hide(self.open.get());
        self.cord.of.set_enabled(false);
        for p in &self.pieces { hide(p.of.get()); }
        show(self.closed.get());
        POP.play(0.6);
        self.says.told(k, "SACK TIED");
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else { self.inside as f32 / PIECES as f32 * 0.6 + (self.turned / TURNS).min(1.0) * 0.4 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            for p in self.pieces.iter().filter(|p| p.fly.is_none()) { self.script.drag(p.home, SACK + v2(0.0, 0.2), 0.35); }
            self.script.wait(MOUTH, 0.4).arc(MOUTH - v2(0.0, 0.15), 0.8, 0.0, -TURNS - 60.0, 1.6);
        }
        self.script.next(dt)
    }
}

const HOME: Vector2 = v2(-0.4, -0.55);
const CHUTE: Vector2 = v2(2.22, 0.05);
const METER: Vector2 = v2(0.92, -0.35);
const HIGH: f32 = 2.6;
const PULL: f32 = 2.2;
/// This much of the pull is enough.
const ENOUGH: f32 = 0.62;
const FLIES: f32 = 0.55;
const POWER: Form = Form::round(0.1).standing();
#[derive(Default)]
enum Now { #[default] Rests, Held, Back(f32, Vector2, f32), Flies(f32, Vector2) }
#[derive(Default)]
pub struct Throw { now: Now, power: f32, sack: Gc<Transform>, chute: Gc<Transform>, meter: Blush, fill: Gc<SpriteRenderer>, strong: Paint, bounce: f32, errors: u32, says: Say, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Throw {
    fn show(&mut self, power: f32) {
        self.power = power;
        resize(self.fill.get(), v2(0.24, (HIGH * power.clamp(0.0, 1.0) - 0.08).max(0.04)), POWER);
        self.strong.set(if power >= ENOUGH { Color::rgb(0.4, 0.9, 0.45) } else { Color::rgb(1.0, 0.7, 0.25) });
    }
}
/// How far the sack may be pulled: only to the left, not far up, not longer than the arm.
fn pull(d: Vector2) -> Vector2 { let d = v2(d.x.min(0.0), d.y.clamp(-0.9, 0.4)); let l = d.magnitude(); if l > PULL { d * (PULL / l) } else { d } }
impl Mechanic for Throw {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let wood = Color::rgb(0.45, 0.3, 0.18);
        let up = |part: f32| METER + v2(0.0, HIGH * (part - 0.5));
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        scene(k, "task_sack_scene.png");
        shadow(k, root, CHUTE + v2(0.05, -1.22), 1.9, 0.22, 2, 0.3);
        self.chute = Gc::new(k.sprite(root, "task_sack_chute.png", CHUTE, 3).transform());
        self.sack = Gc::new(k.sprite(root, "task_sack_closed.png", HOME, 8).transform());
        self.meter = Blush::new(pill(k, root, METER, v2(0.56, HIGH + 0.2), wood, 4, 0.2), wood, Color::rgb(0.85, 0.2, 0.15), 2.0);
        pill(k, root, METER, v2(0.34, HIGH), Color::rgb(0.12, 0.1, 0.1), 5, 0.12);
        plate_of(k, root, up((ENOUGH + 1.0) / 2.0), v2(0.26, HIGH * (1.0 - ENOUGH) - 0.04), Color::new(0.3, 0.65, 0.35, 0.55), 6, Form::soft(0.1));
        self.fill = Gc::new(plate_of(k, root, up(0.0) + v2(0.0, 0.04), v2(0.24, 0.04), Color::WHITE, 7, POWER));
        self.strong = Paint::new(self.fill.get());
        self.show(0.0);
        pill(k, root, up(ENOUGH), v2(0.44, 0.07), Color::WHITE, 8, 0.035);
        for side in [-1.0, 1.0] { aim(sign(k, root, up(ENOUGH) + v2(0.36 * side, 0.0), Sign::Arrow, 0.2, Color::WHITE, 8).transform(), if side > 0.0 { 180.0 } else { 0.0 }); }
        self.says = head(k, "PULL BACK AND LET GO");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.meter.tick(i.dt);
        if self.bounce > 0.0 {
            self.bounce = (self.bounce - i.dt * 3.0).max(0.0);
            let s = (self.bounce * 12.0).sin() * self.bounce;
            stretch(self.chute.get(), 1.0 + s * 0.06, 1.0 - s * 0.05);
        }
        match &mut self.now {
            Now::Flies(t, from) => {
                if self.done { return; }
                *t += i.dt;
                let s = (*t / FLIES).min(1.0);
                put(self.sack.get(), Vector2::lerp(*from, CHUTE + v2(0.0, 0.8), s) + v2(0.0, (s * core::f32::consts::PI).sin() * 1.2));
                aim(self.sack.get(), s * -200.0);
                grow(self.sack.get(), lerp(1.0, 0.45, s));
                if s < 1.0 { return; }
                self.done = true;
                self.sack.gameObject().SetActive(false);
                self.bounce = 1.0;
                THUD.play(0.6);
                self.says.told(k, "GONE!");
            }
            Now::Back(t, from, power) => {
                *t += i.dt;
                let s = smooth(*t / 0.35);
                let (at, power) = (Vector2::lerp(*from, HOME, s), lerp(*power, 0.0, s));
                put(self.sack.get(), at);
                if s >= 1.0 { self.now = Now::Rests; }
                self.show(power);
            }
            Now::Rests if i.pressed && kit::within(i.at, HOME, v2(0.8, 0.95)) => self.now = Now::Held,
            Now::Rests => {}
            Now::Held => {
                let d = pull(i.at - HOME);
                let power = d.magnitude() / PULL;
                put(self.sack.get(), HOME + d);
                aim(self.sack.get(), d.x * 6.0);
                self.show(power);
                if i.down { return; }
                if power >= ENOUGH { self.now = Now::Flies(0.0, HOME + d); return self.says.told(k, "HEAVE!"); }
                aim(self.sack.get(), 0.0);
                self.now = Now::Back(0.0, HOME + d, power);
                if power > 0.08 { self.meter.hit(); self.errors += 1; self.says.told(k, "TOO WEAK, PULL FURTHER"); }
            }
        }
    }
    fn progress(&self) -> f32 {
        match self.now { _ if self.done => 1.0, Now::Flies(t, _) => 0.6 + 0.4 * (t / FLIES).min(1.0), _ => self.power.min(ENOUGH) / ENOUGH * 0.55 }
    }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { self.script.drag(HOME, HOME + v2(-1.9, -0.6), 0.5).wait(HOME, FLIES + 1.0); }
        self.script.next(dt)
    }
}
#[test]
fn the_arm_is_only_so_long() {
    assert_eq!(pull(v2(1.0, 2.0)), v2(0.0, 0.4));
    assert!((pull(v2(-9.0, -0.5)).magnitude() - PULL).abs() < 1e-4);
    assert_eq!(pull(v2(-1.0, -0.5)), v2(-1.0, -0.5));
}
