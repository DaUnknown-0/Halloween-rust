//! The drive of the ski lift: every gear belongs on the axle of its size, then press start.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const N: usize = 3;
const R: [f32; N] = [0.78, 0.55, 0.36];
const BUTTON: Vector2 = v2(2.62, -1.35);
const PULLEY: Vector2 = v2(2.7, 1.05);
const AXLES: [Vector2; N] = [v2(-0.6, -0.6), v2(0.56, 0.02), v2(1.42, -0.26)];
/// The last one has no room for the big gear.
const HOMES: [Vector2; N] = [v2(-2.45, 1.08), v2(-2.25, -0.32), v2(-2.55, -1.45)];
const CABLE: f32 = 1.62;
const RUNS: f32 = 1.1;
#[derive(Default, Clone, Copy, PartialEq)]
enum Is { #[default] Home, Held, Jams(f32), Flies(f32), Seated }
#[derive(Default)]
struct Gear { of: Thing, home: Vector2, is: Is, from: Vector2, ring: Gc<LineRenderer> }
#[derive(Default)]
pub struct GearTrain { l: Vec<Gear>, chairs: Vec<Thing>, pulley: Thing, button: Thing, glow: Paint, say: Say, off: Vector2, run: Option<f32>, turn: f32, push: f32, clock: f32, errors: u32, #[cfg(feature = "play")] script: kit::Script }
/// Which free axle a gear dropped here falls on.
fn axle(at: Vector2, taken: [bool; N]) -> Option<usize> { (0..N).filter(|n| !taken[*n]).map(|n| (n, at.distance(AXLES[n]))).filter(|a| a.1 < 0.55).min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0) }
impl GearTrain {
    fn seated(&self) -> usize { self.l.iter().filter(|g| g.is == Is::Seated).count() }
    fn drop_it(&mut self, k: &Kit, n: usize) {
        let taken = core::array::from_fn(|i| self.l[i].is == Is::Seated);
        let g = &mut self.l[n];
        g.of.grow(1.0);
        let on = axle(g.of.at(), taken);
        if let Some(a) = on { g.of.put(AXLES[a]); }
        (g.is, g.from) = (match on { Some(a) if a == n => Is::Seated, Some(_) => Is::Jams(0.4), None => Is::Flies(0.0) }, g.of.at());
        if on == Some(n) {
            g.ring.gameObject().SetActive(false);
            POP.play(0.55);
            let all = self.seated() == N;
            self.say.told(k, if all { "PRESS START" } else { "PUT EACH GEAR ON ITS AXLE" });
        } else if on.is_some() { self.errors += 1; SPARK.play(0.45); self.say.told(k, "WRONG SIZE: IT JAMS"); }
    }
}
impl Mechanic for GearTrain {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        k.sprite(root, "task_geartrain_plate.png", v2(0.45, -0.3), 1);
        rail(k, v2(-3.2, CABLE), PULLEY + v2(0.0, 0.42), Color::rgb(0.42, 0.44, 0.5), 0.07, 2);
        for i in 0..5 {
            let c = k.group(root, "chair", v2(-2.9 + i as f32 * 1.25, CABLE));
            pill(k, c, v2(0.0, -0.1), v2(0.06, 0.24), Color::rgb(0.3, 0.31, 0.35), 3, 0.03);
            crate::shapes::sign(k, c, Vector2::ZERO, Sign::Dot, 0.13, Color::rgb(0.55, 0.57, 0.62), 4);
            grow(k.sprite(c, "task_geartrain_cabin.png", v2(0.0, -0.38), 3).transform(), 0.28);
            self.chairs.push(Thing::of(c));
        }
        rail(k, AXLES[2], PULLEY, Color::rgb(0.24, 0.24, 0.27), 0.11, 2);
        self.pulley = thing(k, "task_geartrain_pulley.png", PULLEY, 3);
        let mut homes = HOMES;
        shuffle(&mut homes, &mut pick);
        if homes[0] == HOMES[2] { homes.swap(0, 1); }
        for n in 0..N {
            let ring = Gc::new(arc(k, AXLES[n], R[n] * 0.92, 0.0, 360.0, Color::WHITE.alpha(0.35), 0.05, 2));
            let hub = 0.2 + R[n] * 0.22;
            pill(k, root, AXLES[n], v2(hub, hub), Color::rgb(0.2, 0.2, 0.23), 3, hub * 0.5);
            cap(k, AXLES[n], 0.14, Color::rgb(0.7, 0.72, 0.75), 4);
            let mut of = thing(k, &format!("task_geartrain_gear{n}.png"), homes[n], 6 + n as i32);
            of.aim(roll(0.0, 360.0));
            self.l.push(Gear { of, home: homes[n], ring, ..Gear::default() });
        }
        self.glow = Paint::new(disc(k, root, BUTTON, 1.0, Color::rgb(1.0, 0.4, 0.3).alpha(0.0), 4));
        self.button = thing(k, "task_geartrain_button.png", BUTTON, 5);
        self.say = head(k, "PUT EACH GEAR ON ITS AXLE");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        less(&mut self.push, i.dt * 4.0);
        self.button.grow(1.0 - 0.12 * self.push);
        let ready = self.seated() == N;
        self.glow.set(if self.run.is_some() { Color::new(1.0, 0.9, 0.3, 0.25) } else { Color::new(1.0, 0.4, 0.3, if ready { 0.35 + 0.3 * (self.clock * 6.0).sin() } else { 0.0 }) });
        if let Some(t) = &mut self.run {
            let before = *t;
            *t += i.dt;
            let speed = (*t / 0.4).min(1.0);
            self.turn += 110.0 * speed * i.dt;
            let small = self.turn * R[0] / R[2];
            for (g, a) in self.l.iter_mut().zip([self.turn, 15.0 - self.turn * R[0] / R[1], small]) { g.of.aim(a); }
            self.pulley.aim(small * 0.4);
            for c in &mut self.chairs { let x = c.at().x - speed * 1.1 * i.dt; let x = if x < -3.1 { x + 6.25 } else { x }; c.put(v2(x, c.at().y)); c.on(x < PULLEY.x - 0.2); }
            if before < RUNS && *t >= RUNS { self.say.told(k, "THE LIFT IS RUNNING"); }
            return;
        }
        let (mut busy, mut held) = (false, None);
        for (n, g) in self.l.iter_mut().enumerate() {
            match &mut g.is {
                Is::Jams(left) => { *left -= i.dt; g.of.aim(g.of.angle() + (self.clock * 60.0).sin() * 2.5); if *left <= 0.0 { g.is = Is::Flies(0.0); } }
                Is::Flies(t) => { *t += i.dt / 0.3; let s = smooth(*t); g.of.put(Vector2::lerp(g.from, g.home, s) + v2(0.0, (s * core::f32::consts::PI).sin() * 0.4)); if *t >= 1.0 { g.is = Is::Home; } }
                Is::Held => { held = Some(n); continue; }
                _ => continue,
            }
            busy = true;
        }
        if busy { return; }
        if i.pressed && held.is_none() {
            if i.at.distance(BUTTON) < 0.45 {
                self.push = 1.0;
                if ready { self.run = Some(0.0); CLICK.play(0.6); } else { SPARK.play(0.35); }
                return self.say.told(k, if ready { "STARTING..." } else { "FIT ALL THREE GEARS FIRST" });
            }
            held = (0..N).rev().find(|n| self.l[*n].is == Is::Home && i.at.distance(self.l[*n].of.at()) <= R[*n] * 0.95);
            if let Some(n) = held { let g = &mut self.l[n]; g.is = Is::Held; g.of.grow(1.06); self.off = g.of.at() - i.at; }
        }
        let Some(n) = held else { return };
        self.l[n].of.put(i.at + self.off);
        if !i.down { self.drop_it(k, n); }
    }
    fn progress(&self) -> f32 { self.seated() as f32 / N as f32 * 0.75 + 0.25 * self.run.map_or(0.0, |t| (t / RUNS).min(1.0)) }
    fn done(&self) -> bool { self.run.is_some_and(|t| t >= RUNS) }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() && self.run.is_none() {
            match self.l.iter().position(|g| g.is != Is::Seated) { Some(n) => self.script.drag(self.l[n].home, AXLES[n], 0.35).wait(AXLES[n], 0.1), None => self.script.tap(BUTTON) };
        }
        self.script.next(dt)
    }
}
#[test]
fn gears_fit_and_mesh() {
    assert_eq!(axle(AXLES[1] + v2(0.1, 0.1), [false; N]), Some(1));
    assert_ne!(axle(AXLES[1], [false, true, false]), Some(1));
    assert_eq!(axle(HOMES[0], [false; N]), None);
    // the teeth overlap a little, the wheels do not lie on each other
    for n in 0..2 { let gap = AXLES[n].distance(AXLES[n + 1]) - R[n] - R[n + 1]; assert!((-0.1..0.1).contains(&gap), "{gap}"); }
}
