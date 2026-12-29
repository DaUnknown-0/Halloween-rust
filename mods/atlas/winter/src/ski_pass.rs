//! Hold the ski pass to the reader until it is green, take it away in time, then push through the turnstile.
use crate::{parts::*, shapes::{sign, *}};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const LEDS: usize = 8;
const READS: f32 = 1.1;
const WINDOW: f32 = 0.6;
const LONG: f32 = 1.75;
/// Where the arm rests and where it is through.
const REST: f32 = 180.0;
const THROUGH: f32 = 262.0;
const READER: Vector2 = v2(1.55, 0.75);
const HOME: Vector2 = v2(-2.2, -0.75);
const POST: Vector2 = v2(1.75, -1.05);
const AXLE: Vector2 = v2(1.45, -0.55);
const LED: Vector2 = v2(1.55, 0.32);
#[derive(Clone, Copy, PartialEq, Debug)]
enum Read { Early, Good, Late }
/// What comes of a card that left the reader, or still lies there, after this time.
fn read(time: f32, away: bool) -> Option<Read> { if time > READS + WINDOW { Some(Read::Late) } else if !away { None } else if time >= READS { Some(Read::Good) } else { Some(Read::Early) } }
#[derive(Default)]
pub struct SkiPass { card: Thing, arm: Thing, leds: Vec<Paint>, lamp: Lamp, say: Say, drag: bool, reads: Option<f32>, from: Vector2, back: f32, valid: bool, pushes: bool, at: f32, rattle: f32, red: f32, clock: f32, through: bool, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl SkiPass {
    fn on_arm(at: Vector2) -> bool { kit::within(at, AXLE - v2(LONG / 2.0, 0.0), v2(LONG / 2.0, 0.3)) }
    fn tick_card(&mut self, k: &Kit, i: Input) {
        if self.back > 0.0 { less(&mut self.back, i.dt / 0.25); return self.card.put(Vector2::lerp(HOME, self.from, self.back)); }
        if i.pressed {
            if kit::within(i.at, self.card.at(), v2(0.65, 0.45)) { self.drag = true; } else if !self.drag && Self::on_arm(i.at) { self.rattle = 1.0; CLICK.play(0.4); self.say.told(k, "VALIDATE YOUR PASS FIRST"); }
        }
        if !self.drag { return; }
        let there = kit::within(i.at, READER, v2(0.85, 0.7));
        self.card.put(if there { READER - v2(0.0, 0.05) } else { i.at });
        let lies = there && i.down;
        if let Some(t) = self.reads {
            let t = if lies { t + i.dt } else { t };
            self.reads = Some(t);
            let Some(r) = read(t, !lies) else { return };
            (self.reads, self.drag) = (None, false);
            if r == Read::Good { self.valid = true; self.card.put(HOME); POP.play(0.55); return self.say.told(k, "PUSH THE TURNSTILE THROUGH"); }
            (self.from, self.back, self.red) = (self.card.at(), 1.0, 1.0);
            self.errors += 1;
            SPARK.play(0.45);
            self.say.told(k, if r == Read::Late { "TOO LATE, TRY AGAIN" } else { "TOO EARLY, TRY AGAIN" });
        } else if lies { self.reads = Some(0.0); CLICK.play(0.4); self.say.told(k, "HOLD IT... TAKE IT AWAY ON GREEN"); }
        else if !i.down { (self.drag, self.from, self.back) = (false, i.at, 1.0); }
    }
    fn tick_arm(&mut self, k: &Kit, i: Input) {
        if self.through { self.at = towards(self.at, 270.0, i.dt * 300.0); return; }
        if i.pressed && (i.at.distance(AXLE + to(self.at) * LONG * 0.75) < 0.6 || Self::on_arm(i.at)) { self.pushes = true; }
        self.pushes &= i.down;
        if self.pushes {
            self.at = angle(i.at - AXLE).rem_euclid(360.0).clamp(REST, 275.0);
            if self.at >= THROUGH { self.through = true; THUD.play(0.6); self.say.told(k, "ENJOY THE SLOPES"); }
        } else if self.at > REST {
            let was = self.at;
            self.at = towards(was, REST, i.dt * 400.0);
            if was > 200.0 && self.at <= 200.0 { CLICK.play(0.4); }
        }
    }
}
impl Mechanic for SkiPass {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        backdrop(k, "task_skipass_scene.png");
        shadow(k, root, HOME + v2(0.06, -0.55), 1.6, 0.16, 1, 0.3);
        for x in [-0.55, 0.55] { pill(k, root, HOME + v2(x, -0.66), v2(0.12, 0.34), Color::rgb(0.4, 0.27, 0.17), 2, 0.05); }
        pill(k, root, HOME - v2(0.0, 0.48), v2(1.6, 0.17), Color::rgb(0.66, 0.45, 0.27), 3, 0.06);
        pill(k, root, v2(READER.x, (READER.y + POST.y) / 2.0 + 0.2), v2(0.22, READER.y - POST.y - 0.2), Color::rgb(0.5, 0.54, 0.6), 1, 0.09);
        k.sprite(root, "task_skipass_post.png", POST, 2);
        k.sprite(root, "task_skipass_reader.png", READER, 3);
        pill(k, root, LED, v2(0.15 * LEDS as f32 + 0.16, 0.25), Color::rgb(0.16, 0.17, 0.2), 4, 0.1);
        self.leds = (0..LEDS).map(|i| Paint::new(sign(k, root, LED + v2((i as f32 - (LEDS - 1) as f32 / 2.0) * 0.15, 0.0), Sign::Dot, 0.16, LAMP_OFF, 5))).collect();
        self.lamp = Lamp::new(k, READER + v2(0.0, 0.25), 0.36, LAMP_OFF, 5);
        self.arm = pivot(k, root, "task_skipass_arm.png", AXLE, v2(-0.77, 0.0), 6);
        cap(k, AXLE, 0.36, Color::rgb(0.62, 0.65, 0.7), 7);
        self.card = thing(k, "task_skipass_card.png", HOME, 10);
        self.say = head(k, "HOLD YOUR PASS TO THE READER");
        self.at = REST;
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        less(&mut self.red, i.dt * 1.6);
        less(&mut self.rattle, i.dt * 3.0);
        if self.valid { self.tick_arm(k, i); } else { self.tick_card(k, i); }
        let part = self.reads.map(|t| t / READS);
        let green = self.valid || part.is_some_and(|p| p >= 1.0);
        let lit = part.map_or(-1, |p| ((p * LEDS as f32) as i32).min(LEDS as i32 - 1));
        let bad = Color::lerp(LAMP_OFF, LAMP_BAD, self.red);
        for (n, l) in self.leds.iter_mut().enumerate() {
            let n = n as i32;
            l.set(if self.red > 0.0 { bad } else if green { LAMP_GO } else if n == lit { Color::rgb(0.55, 0.85, 1.0) } else if n < lit { Color::rgb(0.25, 0.4, 0.55) } else { LAMP_OFF });
        }
        self.lamp.set(if self.red > 0.0 { bad } else if green { LAMP_GO } else if part.is_some() { Color::rgb(0.4, 0.6, 0.9) } else { LAMP_OFF });
        self.arm.aim(self.at - REST + (self.clock * 70.0).sin() * 4.0 * self.rattle);
    }
    fn progress(&self) -> f32 { if self.valid { 0.5 + 0.5 * part(self.at, REST, THROUGH) } else { self.reads.map_or(0.0, |t| 0.4 * (t / READS).min(1.0)) } }
    fn done(&self) -> bool { self.through }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let r = READER - v2(0.0, 0.05);
            if self.valid { self.script.arc(AXLE, LONG * 0.75, REST, 88.0, 0.45); } else { self.script.part(HOME, HOME, 0.08, false).part(HOME, HOME, 0.06, true).part(HOME, r, 0.35, true).part(r, r, READS + 0.25, true).part(r, r, 0.3, false); }
        }
        self.script.next(dt)
    }
}
#[test]
fn reading_takes_its_time() {
    assert_eq!([(0.5, false), (0.5, true), (1.2, false), (1.2, true), (1.8, false)].map(|(t, away)| read(t, away)), [None, Some(Read::Early), None, Some(Read::Good), Some(Read::Late)]);
}
