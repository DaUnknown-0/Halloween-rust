//! Three brakes hold the cable: pull the lever whose lamp blinks into the notch, one after the other.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const N: usize = 3;
const REST: f32 = 38.0;
const LOCK: f32 = -38.0;
const LOCKS: f32 = -34.0;
const LONG: f32 = 1.5;
const CABLE: f32 = 1.35;
fn axle(i: usize) -> Vector2 { v2((i as f32 - 1.0) * 2.15, -1.6) }
#[derive(Default)]
struct Brake { lever: Thing, shut: Thing, open: Thing, lamp: Lamp, at: f32, rattle: f32, bad: f32, pop: f32, locked: bool }
#[derive(Default)]
pub struct CableBrake { l: Vec<Brake>, order: Vec<usize>, next: usize, drag: Option<usize>, clock: f32, say: Say, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for CableBrake {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        backdrop(k, "task_cablebrake_scene.png");
        rail(k, v2(-3.2, CABLE + 0.04), v2(3.2, CABLE - 0.04), Color::rgb(0.4, 0.41, 0.46), 0.1, 2);
        stroke(k, &[v2(-3.2, CABLE + 0.06), v2(3.2, CABLE - 0.02)], Color::rgb(0.6, 0.62, 0.68), 0.025, 3);
        self.order = shuffled(N);
        for i in 0..N {
            let a = axle(i);
            let over = v2(a.x, CABLE);
            let shut = thing(k, "task_cablebrake_caliper.png", over, 4);
            let open = thing(k, "task_cablebrake_open.png", over, 4).hidden();
            let lamp = Lamp::new(k, v2(a.x, 0.62), 0.32, LAMP_OFF, 5);
            track(k, a, LONG * 0.86, 90.0 + LOCK - 3.0, 90.0 + REST + 3.0, Color::rgb(0.38, 0.4, 0.46), 0.13, 3);
            aim(pill(k, root, lever_tip(a, LONG * 0.86, LOCK), v2(0.14, LONG * 0.26), Color::rgb(0.4, 0.92, 0.45), 4, 0.07).transform(), LOCK);
            k.sprite(root, "task_cablebrake_base.png", a + v2(0.0, 0.12), 6);
            let lever = pivot(k, root, "task_cablebrake_lever.png", a, v2(0.0, LONG * 0.55 - 0.1), 7);
            self.l.push(Brake { lever, shut, open, lamp, at: REST, ..Brake::default() });
        }
        self.say = head(k, "PULL THE LIT LEVER INTO THE NOTCH");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        let next = self.order.get(self.next).copied();
        if i.pressed && next.is_some() && self.drag.is_none() {
            let hit = (0..N).find(|n| { let b = &self.l[*n]; !b.locked && (i.at.distance(lever_tip(axle(*n), LONG, b.at)) <= 0.55 || i.at.distance(lever_tip(axle(*n), LONG * 0.6, b.at)) <= 0.35) });
            if hit == next { self.drag = hit; } else if let Some(n) = hit {
                (self.l[n].rattle, self.l[n].bad) = (1.0, 1.0);
                self.errors += 1;
                SPARK.play(0.45);
                self.say.told(k, "NOT THAT ONE: WATCH THE LAMPS");
            }
        }
        if !i.down { self.drag = None; }
        for (n, b) in self.l.iter_mut().enumerate() {
            less(&mut b.rattle, i.dt * 3.0);
            less(&mut b.bad, i.dt * 2.0);
            if b.locked { b.pop = (b.pop + i.dt / 0.25).min(1.0); } else if self.drag == Some(n) {
                b.at = towards(b.at, lever_angle(axle(n), i.at).clamp(LOCK, REST), 360.0 * i.dt);
                if b.at <= LOCKS {
                    (b.at, b.locked, b.pop, self.drag) = (LOCK, true, 0.0, None);
                    b.shut.on(false);
                    b.open.on(true);
                    CLICK.play(0.6);
                    POP.play(0.45);
                    self.next += 1;
                    self.say.told(k, if self.next >= N { "BRAKES RELEASED" } else { "NEXT ONE" });
                }
            } else if b.at < REST {
                let far = b.at < REST - 15.0;
                b.at = towards(b.at, REST, 420.0 * i.dt);
                if far { b.pop = 1.0; }
                if b.at >= REST && core::mem::take(&mut b.pop) > 0.0 { THUD.play(0.4); self.say.told(k, "ALL THE WAY INTO THE NOTCH"); }
            }
            let c = if b.locked { LAMP_GO } else if self.order.get(self.next) != Some(&n) { LAMP_OFF } else if blink(self.clock * 2.5, 0.6) { LAMP_NEXT } else { Color::rgb(0.6, 0.5, 0.2) };
            b.lamp.set(if b.bad > 0.0 { Color::lerp(c, LAMP_BAD, b.bad) } else { c });
            b.lever.aim(b.at + (self.clock * 80.0).sin() * 5.0 * b.rattle);
            if b.locked { b.open.grow(1.0 + (b.pop * core::f32::consts::PI).sin() * 0.12); }
        }
    }
    fn progress(&self) -> f32 { (self.next as f32 + self.drag.map_or(0.0, |n| (REST - self.l[n].at) / (REST - LOCK) * 0.9)) / N as f32 }
    fn done(&self) -> bool { self.next >= N }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if let (true, Some(n)) = (self.script.is_empty(), self.order.get(self.next)) { self.script.arc(axle(*n), LONG * 0.95, 90.0 + REST, LOCK - REST - 6.0, 0.5).wait(axle(*n), 0.15); }
        self.script.next(dt)
    }
}
#[test]
fn every_lever_has_its_own_place() {
    let tips: Vec<Vector2> = (0..N).map(|i| lever_tip(axle(i), LONG, REST)).collect();
    assert!(tips.windows(2).all(|t| t[0].distance(t[1]) > 1.1));
    assert!(lever_tip(axle(0), LONG, LOCK).distance(tips[1]) > 0.0 && LOCK < LOCKS);
}
