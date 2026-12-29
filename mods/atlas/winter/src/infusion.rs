//! The sauna: three ladles of water onto the hot stones, then fan the steam to the guests with the towel.
use crate::{parts::*, shapes::*, taproom::Taproom};
use atlas_base::prelude::*;
use games::Input;

const POURS: usize = 3;
/// Shorter strokes of the towel do not count.
const STROKE: f32 = 0.45;
const GAIN: f32 = 0.13;
const BUCKET: Vector2 = v2(-2.35, -1.45);
const STONES: Vector2 = v2(0.75, -0.55);
const HOME: Vector2 = v2(-2.35, -1.15);
const TOWEL: Vector2 = v2(-1.1, 0.4);
const CLOUD: (Vector2, Vector2) = (v2(0.75, -0.35), v2(1.75, 1.25));
const WATER: Color = Color::new(0.45, 0.75, 1.0, 0.95);
const DIP: &str = "DIP, POUR ON THE STONES";
fn in_bucket(p: Vector2) -> bool { kit::within(p, BUCKET, v2(0.7, 0.6)) }
/// Strokes to and fro. Every turn after a long one makes steam, a fast one more.
#[derive(Default)]
struct Fan { last: f32, way: f32, far: f32, time: f32 }
impl Fan {
    fn tick(&mut self, x: f32, dt: f32) -> f32 {
        let by = x - core::mem::replace(&mut self.last, x);
        self.time += dt;
        if by.abs() < 1e-4 { return 0.0; }
        let mut steam = 0.0;
        if by * self.way < 0.0 {
            if self.far >= STROKE { steam = GAIN * (self.far / self.time.max(0.05) / 4.0).clamp(0.35, 1.2); }
            (self.far, self.time) = (0.0, 0.0);
        }
        self.way = by.signum();
        self.far += by.abs();
        steam
    }
}
#[derive(Default)]
struct Infusion { ladle: Thing, water: Thing, towel: Thing, cloud: Thing, bench: Thing, count: Counter, steam: Puffs, splash: Puffs, drips: Puffs, head: Head, at: Vector2, holds: bool, full: bool, pour: Option<f32>, poured: usize, fan: Option<Fan>, level: f32, shown: f32, since: f32, clock: f32, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Infusion {
    fn dip(&mut self) { if !core::mem::replace(&mut self.full, true) { CLICK.play(0.35); } }
    fn tick_ladle(&mut self, k: &Kit, i: Input) {
        if let Some(t) = &mut self.pour {
            *t += i.dt;
            let t = *t;
            self.ladle.aim((t / 0.2).min(1.0) * -70.0);
            (self.drips.from, self.drips.rate) = (self.at + v2(0.05, -0.1), if t < 0.35 { 30.0 } else { 0.0 });
            if t > 0.55 { self.pour = None; }
            return;
        }
        if i.pressed && (i.at.distance(self.at) < 0.8 || in_bucket(i.at)) { self.holds = true; if in_bucket(i.at) { self.dip(); } }
        if self.holds && i.down {
            self.at = Vector2::lerp(self.at, i.at, i.dt * 18.0);
            if in_bucket(self.at) { self.dip(); }
            self.ladle.aim(12.0);
        } else if core::mem::take(&mut self.holds) {
            self.at = i.at;
            if self.full && kit::within(self.at, STONES, v2(1.0, 0.6)) {
                (self.full, self.pour) = (false, Some(0.0));
                self.poured += 1;
                self.count.one();
                burst(&mut self.steam, STONES, 60.0, 0.1);
                SPARK.play(0.55);
            } else if self.full && !in_bucket(self.at) {
                self.full = false;
                self.errors += 1;
                burst(&mut self.splash, self.at, 80.0, 0.1);
                self.head.note(k, "SPILLED! DIP AGAIN", 1.2);
            }
        }
        if !self.holds && self.pour.is_none() { self.rest(i.dt); }
        self.ladle.put(self.at);
        self.water.on(self.full);
    }
    fn rest(&mut self, dt: f32) { self.at = Vector2::lerp(self.at, HOME, dt * 6.0); self.ladle.put(self.at); self.ladle.aim(35.0); }
    fn tick_towel(&mut self, i: Input) {
        less(&mut self.level, i.dt * if self.fan.is_some() { 0.02 } else { 0.05 });
        if i.pressed { self.fan = Some(Fan { last: i.at.x, ..Fan::default() }); }
        if !i.down { self.fan = None; }
        let from = self.towel.at();
        let p = Vector2::lerp(from, if self.fan.is_some() { v2(i.at.x.clamp(-2.6, 2.4), i.at.y.clamp(-0.6, 1.2)) } else { TOWEL }, i.dt * 20.0);
        self.towel.put(p);
        self.towel.aim(((from.x - p.x) / i.dt.max(1e-4) * 3.0).clamp(-30.0, 30.0));
        let steam = self.fan.as_mut().map_or(0.0, |f| f.tick(i.at.x, i.dt));
        if steam <= 0.0 { return; }
        self.level = (self.level + steam).min(1.0);
        burst(&mut self.steam, STONES, 40.0, 0.05);
        if self.done() { POP.play(0.5); }
    }
}
impl Mechanic for Infusion {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, MUSEUM, "task_infusion_scene.png", DIP);
        self.bench = thing(k, "task_infusion_bench.png", v2(1.75, 1.05), 1);
        k.sprite(root, "task_infusion_stove.png", v2(0.75, -1.2), 2);
        k.sprite(root, "task_infusion_bucket.png", BUCKET, 3);
        self.cloud = thing(k, "task_infusion_cloud.png", CLOUD.0, 9);
        self.cloud.paint(Color::WHITE.alpha(0.0));
        self.steam = puffs(k, 14, Color::WHITE.alpha(0.55), 8, STONES, [0.6, 1.1, 0.45, 1.5]);
        self.splash = puffs(k, 10, WATER, 6, STONES, [0.25, -0.5, 0.12, 0.0]);
        self.drips = puffs(k, 10, WATER, 7, STONES, [0.15, -0.7, 0.1, 0.0]);
        self.at = HOME;
        self.ladle = held(k, root, "task_infusion_ladle.png", HOME, 5, v2(0.14, 0.5));
        self.water = Thing::new(pill(k, self.ladle.o(), Vector2::ZERO, v2(0.3, 0.15), WATER, 6, 0.075)).hidden();
        self.towel = thing(k, "task_infusion_towel.png", TOWEL, 10).hidden();
        self.count = Counter::new(k, v2(-2.05, 1.55), POURS, "task_infusion_ladle.png", 0.27, 35.0);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let waves = self.poured >= POURS && self.pour.is_none();
        self.clock += i.dt;
        for p in [&mut self.steam, &mut self.splash, &mut self.drips] { p.tick(i.dt); }
        self.drips.rate = 0.0;
        self.head.tick(k, i.dt, if self.done() { "THE GUESTS ARE STEAMING" } else if waves { "WAVE THE TOWEL" } else { DIP });
        if !waves { self.tick_ladle(k, i); } else {
            self.towel.on(true);
            self.rest(i.dt);
            if self.done() {
                self.since += i.dt;
                self.bench.paint(Color::lerp(Color::WHITE, Color::rgb(1.0, 0.93, 0.85), self.since * 2.0));
                self.towel.put(Vector2::lerp(self.towel.at(), TOWEL, i.dt * 4.0));
            } else { self.tick_towel(i); }
        }
        self.shown = atlas_mechanics::tools::towards(self.shown, self.level, i.dt * 1.5);
        let part = if self.poured < POURS { self.poured as f32 / POURS as f32 * 0.15 } else { 0.15 + self.shown * 0.85 };
        self.steam.rate = 1.5 + self.poured as f32 * 2.0;
        if self.poured == 0 { return; }
        self.cloud.put(Vector2::lerp(CLOUD.0, CLOUD.1, part) + v2((self.clock * 1.7).sin() * 0.06, (self.clock * 2.3).sin() * 0.04));
        self.cloud.grow(0.35 + part * 0.75);
        self.cloud.paint(Color::WHITE.alpha((0.15 + part * 1.2).min(1.0)));
    }
    fn progress(&self) -> f32 { self.poured as f32 * 0.15 + self.level * 0.55 }
    fn done(&self) -> bool { self.level >= 1.0 }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        let s = &mut self.script;
        if s.is_empty() {
            if self.poured < POURS { s.wait(HOME, 0.3).drag(BUCKET + v2(0.0, 0.2), STONES + v2(0.0, 0.1), 0.45).wait(STONES, 0.5); }
            else if !self.towel.seen() { s.wait(STONES, 0.1); }
            else { let (a, b) = (v2(-0.6, 0.5), v2(1.2, 0.5)); s.part(a, a, 0.06, false).part(a, a, 0.06, true); for _ in 0..16 { s.part(a, b, 0.16, true).part(b, a, 0.16, true); } }
        }
        s.next(dt)
    }
}
/// The guests are at two stations: the bar is one of them.
#[derive(Default)]
pub struct Guests { bar: Option<Taproom>, sauna: Infusion }
macro_rules! both { ($s:ident, $m:ident $($a:tt)*) => { match &$s.bar { Some(b) => b.$m $($a)*, None => $s.sauna.$m $($a)* } } }
macro_rules! both_mut { ($s:ident, $m:ident $($a:tt)*) => { match &mut $s.bar { Some(b) => b.$m $($a)*, None => $s.sauna.$m $($a)* } } }
impl Mechanic for Guests {
    fn build(&mut self, k: &Kit) { if k.console.map_or(k.step % 2 == 1, |c| c == 0) { self.bar = Some(Taproom::default()); } both_mut!(self, build(k)) }
    fn tick(&mut self, k: &Kit, i: Input) { both_mut!(self, tick(k, i)) }
    fn progress(&self) -> f32 { both!(self, progress()) }
    fn done(&self) -> bool { both!(self, done()) }
    fn errors(&self) -> u32 { both!(self, errors()) }
    #[cfg(feature = "play")]
    fn play(&mut self, k: &Kit, dt: f32) -> (Vector2, bool) { both_mut!(self, play(k, dt)) }
}
#[test]
fn only_long_strokes_make_steam() {
    let run = |wide: f32, fast: f32| { let mut f = Fan::default(); (1..=120).map(|n| { let t = n as f32 / 60.0 * fast / wide; f.tick(wide * (1.0 - (t % 2.0 - 1.0).abs()), 1.0 / 60.0) }).sum::<f32>() };
    assert_eq!(run(0.3, 6.0), 0.0);
    assert!(run(1.5, 6.0) > run(1.5, 2.0) && run(1.5, 2.0) > 0.0);
}
