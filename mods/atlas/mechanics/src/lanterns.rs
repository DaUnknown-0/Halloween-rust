//! Forest Station: strike a match on its box and light the four lanterns before it burns out or the wind takes it.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const BURN: f32 = 4.5;
/// So long the match has to stay at a wick.
const LIGHT: f32 = 0.35;
const STICK: f32 = 1.3;
const BOX: Vector2 = v2(-2.3, -1.75);
const REST: Vector2 = v2(-1.7, -1.4);
const GAUGE: Vector2 = v2(2.6, -1.55);
/// Held like this, seen from the head of the match.
const HELD: f32 = 20.0;
fn lantern(i: usize) -> Vector2 { v2(-2.4 + i as f32 * 1.6, 1.2) }
#[derive(Default)]
pub struct Lanterns { l: Vec<Gc<SpriteRenderer>>, lit: [bool; 4], at: [f32; 4], stick: Gc<Transform>, flame: Gc<SpriteRenderer>, needle: Gc<Transform>, says: Say, drag: bool, burn: Option<f32>, struck: f32, last: f32, gust: f32, clock: f32, #[cfg(feature = "play")] script: kit::Script }
impl Lanterns {
    fn out(&mut self, says: &'static str) { self.burn = None; self.struck = 0.0; self.at = [0.0; 4]; self.flame.set_enabled(false); self.says.words(says); }
    fn wind(&mut self, dt: f32) -> f32 {
        self.gust -= dt;
        if self.gust <= 0.0 { self.gust = roll(2.5, 5.0); }
        (0.25 + 0.15 * (self.clock * 1.7).sin() + if self.gust < 0.8 { (self.gust / 0.8 * core::f32::consts::PI).sin() * 0.7 } else { 0.0 }).clamp(0.0, 1.0)
    }
}
impl Mechanic for Lanterns {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_dock_night.png", Vector2::ZERO, 0);
        self.l = (0..4).map(|i| Gc::new(k.sprite(root, "task_lantern_off.png", lantern(i), 2))).collect();
        k.sprite(root, "task_matchbox.png", BOX, 2);
        let stick = k.sprite_at(root, "task_match.png", 100.0, REST, 5, v2(0.5, 0.12)).gameObject();
        self.stick = Gc::new(stick.transform());
        aim(stick.transform(), 90.0);
        self.flame = Gc::new(k.sprite(stick, "task_flame.png", v2(0.0, 1.55), 6));
        self.flame.set_enabled(false);
        grow(k.sprite(root, "task_gauge.png", GAUGE, 2).transform(), 0.45);
        self.needle = Gc::new(k.sprite_at(root, "task_needle.png", 100.0, GAUGE, 3, v2(8.0 / 120.0, 0.5)).transform());
        grow(self.needle.get(), 0.45);
        k.text(root, GAUGE - v2(0.0, 0.8), "WIND", 1.8, Color::WHITE, 3);
        self.says = Say::new(k.text(root, v2(0.0, 2.25), "STRIKE A MATCH", 2.2, Color::WHITE, 4));
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        let wind = self.wind(i.dt);
        aim(self.needle.get(), 210.0 - wind * 240.0);
        if self.done() { return; }
        // lying in the box its head points to the left
        if i.pressed && (i.at.distance(REST - v2(STICK, 0.0)) < 0.7 || i.at.distance(REST) < 0.6) { (self.drag, self.last, self.struck) = (true, i.at.x, 0.0); aim(self.stick.get(), HELD); }
        if !self.drag { return; }
        if !i.down {
            self.drag = false;
            self.out("STRIKE A MATCH");
            put(self.stick.get(), REST);
            return aim(self.stick.get(), 90.0);
        }
        // the hand holds the head
        put(self.stick.get(), i.at - to(HELD + 90.0) * STICK);
        let Some(left) = &mut self.burn else {
            if kit::within(i.at, BOX, v2(1.0, 0.45)) { self.struck += (i.at.x - self.last).abs(); }
            self.last = i.at.x;
            if self.struck > 1.0 { self.burn = Some(BURN); self.flame.set_enabled(true); self.says.told(k, "LIGHT THE LANTERNS"); }
            return;
        };
        *left -= i.dt;
        let burnt = *left <= 0.0;
        let inside = (0..4).rposition(|n| !self.lit[n] && i.at.distance(lantern(n)) < 0.55);
        if burnt || (inside.is_none() && wind > 0.8) { return self.out(if burnt { "BURNT OUT" } else { "BLOWN OUT" }); }
        grow(self.flame.transform(), 0.8 + 0.2 * (self.clock * 25.0).sin());
        for n in 0..4 {
            self.at[n] = if inside == Some(n) { self.at[n] + i.dt } else { 0.0 };
            if self.at[n] >= LIGHT { self.lit[n] = true; self.l[n].set_sprite(k.picture("task_lantern_on.png")); }
        }
        if self.done() { games::visual(TaskTypes::PrimeShields); }
    }
    fn progress(&self) -> f32 { self.lit.iter().filter(|l| **l).count() as f32 / 4.0 }
    fn done(&self) -> bool { self.lit == [true; 4] }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let (a, b) = (BOX - v2(0.7, 0.0), BOX + v2(0.7, 0.0));
            self.script.wait(REST, 0.05).part(REST, REST, 0.05, true).part(REST, a, 0.2, true).part(a, b, 0.2, true).part(b, a, 0.2, true);
            let mut last = a;
            for n in (0..4).filter(|n| !self.lit[*n]) { self.script.part(last, lantern(n), 0.3, true).part(lantern(n), lantern(n), LIGHT + 0.15, true); last = lantern(n); }
            self.script.wait(last, 0.1);
        }
        self.script.next(dt)
    }
}
