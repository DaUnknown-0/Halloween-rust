//! A frozen wind gauge: knock the ice off the three cups, spin it up until the wind keeps it going.
use crate::{parts::*, shapes::*};
use atlas_base::{kit::Rotary, prelude::*};
use atlas_mechanics::tools::*;
use games::Input;

const N: usize = 3;
const ARM: f32 = 1.2;
const RUNS: f32 = 520.0;
const CRUISE: f32 = 620.0;
const SETTLES: f32 = 0.9;
const HUB: Vector2 = v2(-1.0, -0.25);
const VANE: Vector2 = v2(2.05, 0.1);
const RING: f32 = ARM + 0.62;
const POINTS: usize = 48;
#[derive(Default)]
struct Cup { of: Thing, ice: Thing, crack: Thing, hits: u8, knock: f32 }
#[derive(Default)]
pub struct WindGauge { cups: Vec<Cup>, rotor: Thing, vane: Thing, ring: Gc<LineRenderer>, shown: f32, wind: Vec<Gc<LineRenderer>>, bits: Sparks, rotary: Rotary, say: Say, at: f32, spin: f32, runs: bool, blows: f32, turn: f32, turns: f32, settled: f32, clock: f32, #[cfg(feature = "play")] script: kit::Script }
/// The vane swings into the wind. Is it nearly still there?
fn swing(at: &mut f32, speed: &mut f32, wind: f32, dt: f32) -> bool {
    let off = kit::turn(*at, wind);
    *speed += (off * 18.0 - *speed * 6.0) * dt;
    *at += *speed * dt;
    off.abs() < 4.0 && speed.abs() < 40.0
}
impl WindGauge {
    fn free(&self) -> bool { self.cups.iter().all(|c| c.hits >= 2) }
    fn cup(&self, n: usize) -> Vector2 { HUB + to(self.at + 90.0 + n as f32 * 120.0) * ARM }
}
impl Mechanic for WindGauge {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let (steel, white) = (Color::rgb(0.5, 0.53, 0.6), Color::rgb(0.88, 0.92, 0.97));
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        backdrop(k, "task_windgauge_scene.png");
        plate_of(k, root, v2(HUB.x, -2.1), v2(0.2, HUB.y + 2.1), steel, 1, Form::round(0.08).standing());
        plate_of(k, root, v2(VANE.x, -2.1), v2(0.16, VANE.y + 2.1), steel, 1, Form::round(0.07).standing());
        k.sprite(root, "task_windgauge_mast.png", VANE, 1);
        track(k, VANE, 1.05, 0.0, 360.0, white, 0.06, 2);
        for n in 0..4 {
            let (a, north) = (90.0 * n as f32, n == 1);
            aim(pill(k, root, VANE + to(a) * 1.05, v2(if north { 0.13 } else { 0.09 }, 0.34), if north { Color::rgb(0.95, 0.35, 0.25) } else { white }, 3, 0.045).transform(), a - 90.0);
        }
        track(k, HUB, RING, 0.0, 360.0, Color::rgb(0.6, 0.65, 0.73), 0.07, 1);
        self.ring = Gc::new(stroke(k, &[HUB + v2(0.0, RING); POINTS], Color::new(0.45, 1.0, 0.55, 0.95), 0.08, 3));
        self.ring.set_enabled(false);
        let g = k.group(root, "rotor", HUB);
        for n in 0..N { aim(plate_of(k, g, Vector2::ZERO, v2(ARM, 0.12), Color::rgb(0.42, 0.45, 0.5), 3, Form::round(0.06).lying()).transform(), 90.0 + n as f32 * 120.0); }
        k.sprite(g, "task_windgauge_hub.png", Vector2::ZERO, 6);
        self.rotor = Thing::of(g);
        self.cups = (0..N).map(|n| { let p = self.cup(n); Cup { of: thing(k, "task_windgauge_cup.png", p, 4), ice: thing(k, "task_windgauge_ice.png", p, 7), crack: thing(k, "task_windgauge_crack.png", p, 7).hidden(), ..Cup::default() } }).collect();
        self.vane = pivot(k, root, "task_windgauge_vane.png", VANE, v2(0.15, 0.0), 8);
        cap(k, VANE, 0.22, Color::rgb(0.55, 0.58, 0.64), 9);
        self.wind = (0..3).map(|_| { let l = k.line(root, Color::CLEAR, 0.05, 10, 2); l.set_enabled(false); Gc::new(l) }).collect();
        self.turn = roll(0.0, 360.0);
        self.blows = self.turn + roll(100.0, 260.0);
        self.rotary = Rotary::new(HUB, 0.25, ARM + 0.9);
        self.say = head(k, "KNOCK THE ICE OFF THE CUPS");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt);
        if !self.free() {
            let hit = (0..N).find(|n| i.pressed && self.cups[*n].hits < 2 && i.at.distance(self.cup(*n)) <= 0.45);
            if let Some(n) = hit {
                let at = self.cup(n);
                let c = &mut self.cups[n];
                (c.hits, c.knock) = (c.hits + 1, 1.0);
                c.ice.on(false);
                c.crack.on(c.hits == 1);
                if c.hits == 1 { CLICK.play(0.55); } else { self.bits.burst(k, at, 12, ICE, 2.4, 11, 0.09, 5.0); SPARK.play(0.4); }
                if self.free() { POP.play(0.5); self.ring.set_enabled(true); self.say.told(k, "SPIN IT UP WITH A FAST CIRCLE"); }
            }
        } else if !self.runs {
            self.rotary.tick(i);
            if self.rotary.held && i.dt > 0.0 { let push = self.rotary.delta / i.dt; if push.abs() > self.spin.abs() { self.spin = lerp(self.spin, push, (i.dt * 6.0).min(1.0)); } }
            self.spin *= (-0.9 * i.dt).exp();
            if self.spin.abs() >= RUNS { self.runs = true; for l in &self.wind { l.set_enabled(true); } POP.play(0.55); self.say.told(k, "IT RUNS!"); }
        } else {
            self.spin = towards(self.spin, self.spin.signum() * CRUISE, i.dt * 300.0);
            // small steps: the vane is stiff
            let still = swing(&mut self.turn, &mut self.turns, self.blows, i.dt.min(0.05));
            if still && !self.done() { self.settled += i.dt; if self.done() { self.say.told(k, "THE WIND GAUGE READS AGAIN"); } }
        }
        self.at = (self.at + self.spin * i.dt) % 360.0;
        self.rotor.aim(self.at);
        for n in 0..N {
            let at = self.cup(n);
            let c = &mut self.cups[n];
            less(&mut c.knock, i.dt * 4.0);
            let at = at + v2((self.clock * 70.0).sin() * 0.05 * c.knock, 0.0);
            for t in [&mut c.of, &mut c.ice, &mut c.crack] { t.put(at); }
            c.of.aim(self.at + n as f32 * 120.0);
        }
        let shown = if self.runs { 1.0 } else { (self.spin.abs() / RUNS).min(1.0) };
        if core::mem::replace(&mut self.shown, shown) != shown { for n in 0..POINTS { kit::point(self.ring.get(), n as i32, HUB + to(90.0 - 360.0 * shown * n as f32 / (POINTS - 1) as f32) * RING, 2); } }
        self.vane.aim(self.turn);
        if !self.runs { return; }
        let along = to(self.blows);
        for (n, l) in self.wind.iter().enumerate() {
            let u = (self.clock * 0.9 + n as f32 * 0.33).fract();
            let a = VANE + v2(-along.y, along.x) * ((n as f32 - 1.0) * 0.55) + along * lerp(-1.4, 1.0, u);
            kit::point(l.get(), 0, a, 10);
            kit::point(l.get(), 1, a + along * 0.45, 10);
            tint(l.get(), Color::WHITE.alpha(0.6 * (u * core::f32::consts::PI).sin()));
        }
    }
    fn progress(&self) -> f32 { self.cups.iter().map(|c| c.hits as f32).sum::<f32>() / (N * 2) as f32 * 0.5 + if self.runs { 0.4 + 0.1 * (self.settled / SETTLES).min(1.0) } else { 0.4 * (self.spin.abs() / RUNS).min(1.0) } }
    fn done(&self) -> bool { self.settled >= SETTLES }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() && !self.runs {
            match self.cups.iter().position(|c| c.hits < 2) { Some(n) => { let p = self.cup(n); self.script.tap(p).wait(p, 0.1) } None => self.script.arc(HUB, ARM, 0.0, -1260.0, 1.8) };
        }
        self.script.next(dt)
    }
}
#[test]
fn the_vane_finds_the_wind() {
    for wind in [100.0, 181.0, 260.0] {
        let (mut at, mut speed, mut still) = (0.0, 0.0, 0);
        for _ in 0..300 { if swing(&mut at, &mut speed, wind, 1.0 / 60.0) { still += 1; } }
        assert!(kit::turn(at, wind).abs() < 0.5 && still > 100, "{wind}: {at}");
    }
}
