//! Six chestnuts over the fire: jerk the pan before a side burns, pick the ones that have burst.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const NEED: usize = 5;
/// So long may a chestnut lie on one side, and so long in the pan after it burst.
const SIDE: f32 = 3.6;
const WAITS: f32 = 2.6;
const HOPS: f32 = 0.45;
const PAN: Vector2 = v2(-0.75, -0.15);
const GRIP: Vector2 = v2(1.0, 0.2);
const BOWL: Vector2 = v2(2.55, -1.45);
const FIRE: Vector2 = v2(-0.75, -1.35);
const PLACES: [Vector2; 6] = [v2(-0.6, 0.2), v2(0.0, 0.26), v2(0.6, 0.2), v2(-0.6, -0.3), v2(0.0, -0.25), v2(0.6, -0.3)];
const WORDS: &str = "JERK THE PAN, PICK THE OPEN ONES";
const CHAR: Color = Color::rgb(0.1, 0.08, 0.06);
#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Is { #[default] Raw, Open, Burnt }
#[derive(Default)]
struct Nut { of: Thing, scorch: Thing, is: Is, cook: f32, rate: f32, side: f32, since: f32, hop: f32, from: f32 }
impl Nut {
    fn fresh(cook: f32) -> Nut { Nut { cook, rate: roll(0.17, 0.26), side: roll(0.0, 1.2), ..Nut::default() } }
    /// Goes on over the fire. What it became, if anything new.
    fn roast(&mut self, dt: f32) -> Option<Is> {
        self.since += dt;
        let next = match self.is {
            Is::Raw => {
                self.cook += self.rate * dt;
                self.side += dt;
                if self.side >= SIDE { Is::Burnt } else if self.cook >= 1.0 { Is::Open } else { return None }
            }
            Is::Open if self.since >= WAITS => Is::Burnt,
            Is::Burnt if self.since >= 0.8 => Is::Raw,
            _ => return None,
        };
        (self.is, self.since) = (next, 0.0);
        Some(next)
    }
}
/// A jerk: so far in so short a time.
#[derive(Default)]
struct Jerk { from: Option<Vector2>, time: f32 }
impl Jerk {
    fn tick(&mut self, at: Vector2, dt: f32) -> bool {
        let Some(from) = self.from else { return false };
        self.time += dt;
        let fast = self.time <= 0.22;
        if at.distance(from) >= 0.55 && fast { self.from = None; return true; }
        if at.distance(from) >= 0.55 || !fast { (self.from, self.time) = (Some(at), 0.0); }
        false
    }
}
#[derive(Default)]
pub struct Chestnuts { pan: Thing, fire: Thing, nuts: Vec<Nut>, bowl: Vec<Thing>, looks: Vec<Gc<Sprite>>, head: Head, smoke: Puffs, sparks: Puffs, jerk: Jerk, kick: f32, clock: f32, out: usize, errors: u32, #[cfg(feature = "play")] script: kit::Script, #[cfg(feature = "play")] toss_at: f32 }
impl Chestnuts {
    fn look(&self, n: &mut Nut) {
        n.of.r().set_sprite(self.looks[n.is as usize].get());
        n.of.paint(Color::WHITE);
        n.scorch.paint(CHAR.alpha(0.0));
    }
    /// Another one in the same place.
    fn renew(&self, n: &mut Nut) { let (of, scorch) = core::mem::take(n).into_parts(); *n = Nut { of, scorch, hop: 1.0, ..Nut::fresh(0.0) }; self.look(n); n.from = roll(0.0, 360.0); }
}
impl Nut { fn into_parts(self) -> (Thing, Thing) { (self.of, self.scorch) } }
impl Mechanic for Chestnuts {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, WALD, "task_chestnuts_scene.png", WORDS);
        self.fire = thing(k, "task_chestnuts_fire.png", FIRE, 2);
        self.smoke = puffs(k, 10, Color::new(0.25, 0.22, 0.2, 0.55), 9, Vector2::ZERO, [0.15, 0.8, 0.3, 0.0]);
        self.sparks = puffs(k, 10, Color::new(1.0, 0.75, 0.3, 0.95), 3, FIRE + v2(0.0, 0.3), [0.9, 0.7, 0.08, 6.0]);
        self.pan = Thing::of(k.group(root, "pan", PAN));
        k.sprite(self.pan.o(), "task_chestnuts_pan.png", v2(0.65, 0.0), 4);
        k.sprite(root, "task_chestnuts_bowl.png", BOWL, 4);
        self.looks = ["raw", "open", "burnt"].map(|n| Gc::new(k.picture(&format!("task_chestnuts_{n}.png")))).into();
        self.nuts = PLACES.iter().map(|p| {
            let mut of = Thing::new(k.sprite(self.pan.o(), "task_chestnuts_raw.png", *p, 6));
            of.aim(roll(0.0, 360.0));
            let scorch = Thing::new(disc(k, of.o(), v2(0.0, -0.1), 0.4, CHAR.alpha(0.0), 7));
            Nut { of, scorch, ..Nut::fresh(roll(0.05, 0.45)) }
        }).collect();
        self.bowl = (0..NEED).map(|i| { let mut n = thing(k, "task_chestnuts_open.png", BOWL + v2(-0.4 + i as f32 * 0.2, 0.12 + (i % 2) as f32 * 0.08), 5); n.grow(0.55); n.hidden() }).collect();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let done = self.done();
        self.clock += i.dt;
        self.sparks.tick(i.dt);
        self.smoke.tick(i.dt);
        less(&mut self.kick, i.dt * 3.5);
        self.head.tick(k, i.dt, if done { "ROASTED TO PERFECTION" } else { WORDS });
        self.fire.stretch(1.0 + 0.03 * (self.clock * 9.0).sin(), 1.0 + 0.05 * (self.clock * 13.0).sin());
        let kick = (self.kick * core::f32::consts::PI).sin() * 0.25;
        self.pan.put(PAN + v2(kick, kick * 0.3));
        self.pan.aim(kick * 12.0);
        if i.pressed && !done && i.at.distance(GRIP + v2(kick, 0.0)) < 0.7 { self.jerk = Jerk { from: Some(i.at), time: 0.0 }; }
        if !i.down { self.jerk.from = None; }
        if self.jerk.tick(i.at, i.dt) {
            self.kick = 1.0;
            for n in self.nuts.iter_mut().filter(|n| n.is != Is::Burnt) { (n.hop, n.side, n.from) = (1.0, 0.0, n.of.angle()); }
        }
        self.smoke.rate = 0.0;
        let mut nuts = core::mem::take(&mut self.nuts);
        for (n, place) in nuts.iter_mut().zip(PLACES) {
            if n.hop > 0.0 {
                less(&mut n.hop, i.dt / HOPS);
                n.of.put(place + v2(0.0, ((1.0 - n.hop) * core::f32::consts::PI).sin() * 0.55));
                n.of.aim(n.from + (1.0 - n.hop) * 180.0);
            }
            if done { continue; }
            match n.roast(i.dt) {
                Some(Is::Open) => { (n.hop, n.from) = (0.6, n.of.angle() - 72.0); self.look(n); }
                Some(Is::Burnt) => { let words = if n.side >= SIDE { "SCORCHED! TOSS MORE OFTEN" } else { "BURNT! PICK THEM SOONER" }; self.errors += 1; self.look(n); self.head.note(k, words, 1.5); }
                Some(Is::Raw) => self.renew(n),
                None => {}
            }
            match n.is {
                Is::Raw => {
                    let s = part(n.side, SIDE * 0.5, SIDE);
                    n.scorch.paint(CHAR.alpha(s * 0.85));
                    n.of.paint(Color::lerp(Color::WHITE, Color::rgb(1.0, 0.85, 0.7), n.cook));
                    if s > 0.4 { (self.smoke.from, self.smoke.rate) = (PAN + place + v2(0.0, 0.2), 4.0); }
                }
                Is::Open => {
                    n.of.paint(Color::lerp(Color::WHITE, Color::rgb(0.45, 0.35, 0.3), part(n.since, WAITS * 0.5, WAITS)));
                    if i.pressed && self.out < NEED && i.at.distance(self.pan.at() + place) < 0.38 { self.renew(n); self.bowl[self.out].on(true); self.out += 1; }
                }
                Is::Burnt => {}
            }
        }
        self.nuts = nuts;
    }
    fn progress(&self) -> f32 { self.out as f32 / NEED as f32 }
    fn done(&self) -> bool { self.out >= NEED }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            if self.clock > self.toss_at { self.toss_at = self.clock + 1.6; self.script.wait(GRIP, 0.05).part(GRIP, GRIP, 0.03, true).part(GRIP, GRIP + v2(0.9, 0.0), 0.1, true).wait(GRIP, 0.05); }
            else if let Some(p) = self.nuts.iter().zip(PLACES).find(|(n, _)| n.is == Is::Open && n.since > 0.15 && n.hop <= 0.0) { self.script.tap(self.pan.at() + p.1); }
        }
        self.script.next(dt)
    }
}
#[test]
fn roasting() {
    let raw = |side| Nut { rate: 0.2, cook: 0.5, side, ..Nut::default() };
    let until = |n: &mut Nut, end: Is, time: f32| { let mut t = 0.0; loop { t += 0.01; if let Some(is) = n.roast(0.01) { assert!(is == end && (t - time).abs() < 0.03, "{t} {time}"); return; } } };
    until(&mut raw(0.0), Is::Open, 2.5);
    let mut n = raw(2.6);
    until(&mut n, Is::Burnt, 1.0);
    until(&mut n, Is::Raw, 0.8);
    let mut open = raw(0.0);
    until(&mut open, Is::Open, 2.5);
    until(&mut open, Is::Burnt, WAITS);
}
#[test]
fn only_a_fast_one_is_a_jerk() {
    let go = |speed: f32| { let mut j = Jerk { from: Some(Vector2::ZERO), time: 0.0 }; (1..60).any(|n| j.tick(v2(n as f32 * speed / 60.0, 0.0), 1.0 / 60.0)) };
    assert!(go(4.0) && !go(1.5));
}
