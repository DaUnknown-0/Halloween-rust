//! Start the generator: choke out, a few fast pulls at the cord, then hold the needle in the green with the throttle.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::towards;
use games::Input;

const FAR: f32 = 1.7;
const FAST: f32 = 0.4;
const HOLDS: f32 = 2.0;
const GREENS: (f32, f32) = (0.58, 0.76);
const ENGINE: Vector2 = v2(-1.35, -0.45);
const CORD: Vector2 = v2(-0.83, -0.74);
const GRIP: Vector2 = v2(-0.35, -0.74);
const CHOKE: Vector2 = v2(-2.25, 0.85);
const OUT: f32 = 0.55;
const DIAL: Vector2 = v2(2.15, 0.75);
const LEVER: Vector2 = v2(2.15, -1.0);
const TALL: f32 = 1.3;
fn lever(k: f32) -> Vector2 { LEVER + v2(0.0, (k - 0.5) * TALL) }
/// Where the needle wants to be with this much throttle.
fn speed(throttle: f32) -> f32 { throttle * 0.95 + 0.05 }
#[derive(Clone, Copy, PartialEq)]
enum Hand { Choke, Cord { time: f32 }, Lever }
#[derive(Default)]
pub struct PullStart { engine: Thing, grip: Thing, choke: Thing, lever: Thing, needle: Thing, cord: Stream, smoke: Puffs, head: Head, hand: Option<Hand>, clock: f32, open: f32, throttle: f32, rpm: f32, green: f32, shakes: f32, runs: bool, pulls: usize, need: usize, errors: u32, #[cfg(feature = "play")] script: kit::Script, #[cfg(feature = "play")] step: u8 }
impl PullStart {
    fn pull(&mut self, k: &Kit, fast: bool) {
        self.shakes = 1.0;
        if !fast { return self.head.note(k, "FASTER! YANK IT", 1.2); }
        if self.open < 0.9 { self.errors += 1; return self.head.note(k, "IT SPUTTERS. CHOKE FIRST", 1.4); }
        self.pulls += 1;
        burst(&mut self.smoke, ENGINE + v2(0.7, 0.85), 30.0, 0.1);
        if self.pulls < self.need { return self.head.note(k, "ALMOST, AGAIN", 1.0); }
        (self.runs, self.open) = (true, 0.0);
        self.head.fresh();
    }
}
impl Mechanic for PullStart {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, WALD, "task_pullstart_scene.png", "PULL THE CHOKE");
        self.engine = thing(k, "task_pullstart_engine.png", ENGINE, 2);
        slot(k, CHOKE - v2(OUT / 2.0, 0.0), v2(OUT + 0.5, 0.34), 2);
        self.choke = thing(k, "task_pullstart_choke.png", CHOKE, 4);
        self.cord = Stream::new(k, Color::rgb(0.86, 0.8, 0.62), 0.045, 3, 2);
        self.cord.on(true);
        self.grip = thing(k, "task_pullstart_grip.png", GRIP, 5);
        self.grip.aim(-90.0);
        k.sprite(root, "task_pullstart_gauge.png", DIAL, 2);
        k.sprite(root, "task_pullstart_dial.png", DIAL, 3);
        self.needle = held(k, root, "task_pullstart_needle.png", DIAL, 4, v2(0.5, 14.0 / 84.0));
        sign(k, root, DIAL, Sign::Dot, 0.2, Color::rgb(0.35, 0.35, 0.38), 5);
        pill(k, root, LEVER, v2(0.38, TALL + 0.42), METAL, 2, 0.1);
        pill(k, root, LEVER, v2(0.11, TALL + 0.2), SLOT, 3, 0.055);
        self.lever = thing(k, "task_pullstart_lever.png", lever(0.0), 4);
        self.smoke = puffs(k, 10, Color::new(0.45, 0.45, 0.48, 0.6), 6, ENGINE + v2(0.7, 0.85), [0.1, 0.8, 0.28, 0.0]);
        self.need = 2 + atlas_mechanics::tools::pick(2);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let done = self.done();
        self.clock += i.dt;
        less(&mut self.shakes, i.dt * 2.5);
        self.smoke.tick(i.dt);
        self.head.tick(k, i.dt, if done { "PURRING NICELY" } else if self.runs { "HOLD THE NEEDLE IN THE GREEN" } else if self.open < 0.9 { "PULL THE CHOKE" } else { "YANK THE CORD TO THE RIGHT" });
        if !i.down { self.hand = None; }
        if done { self.hand = None; } else if !self.runs {
            if i.pressed && i.at.distance(self.choke.at()) < 0.4 { self.hand = Some(Hand::Choke); } else if i.pressed && i.at.distance(self.grip.at()) < 0.5 { self.hand = Some(Hand::Cord { time: 0.0 }); }
            match &mut self.hand {
                Some(Hand::Choke) => self.open = ((CHOKE.x - i.at.x) / OUT).clamp(0.0, 1.0),
                Some(Hand::Cord { time }) => {
                    let x = (i.at.x - GRIP.x).clamp(0.0, FAR + 0.3);
                    if x > 0.1 { *time += i.dt; }
                    let fast = *time <= FAST;
                    self.grip.put(GRIP + v2(x, (i.at.y - GRIP.y) * 0.2));
                    if x >= FAR { self.hand = None; self.pull(k, fast); }
                }
                _ => {}
            }
        } else {
            if i.pressed && i.at.distance(lever(self.throttle)) < 0.45 { self.hand = Some(Hand::Lever); }
            if self.hand == Some(Hand::Lever) { self.throttle = ((i.at.y - LEVER.y) / TALL + 0.5).clamp(0.0, 1.0); }
            let wobble = 0.035 * (self.clock * 7.3).sin() + 0.02 * (self.clock * 15.1).sin();
            self.rpm = towards(self.rpm, (speed(self.throttle) + wobble).clamp(0.0, 1.0), i.dt * 0.9);
            if (GREENS.0..=GREENS.1).contains(&self.rpm) { self.green += i.dt; } else { less(&mut self.green, i.dt * 2.0); }
        }
        if !matches!(self.hand, Some(Hand::Cord { .. })) { self.grip.put(Vector2::lerp(self.grip.at(), GRIP, i.dt * 12.0)); }
        self.choke.put(CHOKE - v2(self.open * OUT, 0.0));
        self.lever.put(lever(self.throttle));
        self.needle.aim(110.0 - self.rpm * 220.0);
        self.cord.draw(|k| if k == 0.0 { CORD } else { self.grip.at() });
        let shakes = if self.runs { v2((self.clock * 47.0).sin(), (self.clock * 39.0).cos()) * 0.025 * (0.4 + self.rpm) } else { shake(self.shakes, self.clock, 0.07) };
        self.engine.put(ENGINE + shakes);
        self.smoke.rate = if self.runs { 3.0 + self.rpm * 5.0 } else { 0.0 };
    }
    fn progress(&self) -> f32 { if self.runs { 0.5 + 0.5 * (self.green / HOLDS).min(1.0) } else { 0.45 * self.pulls as f32 / self.need.max(1) as f32 + if self.open > 0.9 { 0.05 } else { 0.0 } } }
    fn done(&self) -> bool { self.green >= HOLDS }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        let s = &mut self.script;
        if self.runs && self.step < 2 {
            self.step = 2;
            let k = ((GREENS.0 + GREENS.1) / 2.0 - 0.05) / 0.95;
            *s = kit::Script::default();
            s.wait(lever(0.0), 0.2).drag(lever(0.0), lever(k), 0.4);
        } else if self.step == 0 { self.step = 1; s.wait(CHOKE, 0.3).drag(CHOKE, CHOKE - v2(OUT + 0.2, 0.0), 0.3); }
        else if self.step == 1 && s.is_empty() { s.wait(GRIP, 0.35).drag(GRIP, GRIP + v2(FAR + 0.4, 0.0), 0.18); }
        s.next(dt)
    }
}
#[test]
fn the_green_can_be_held() {
    let k = ((GREENS.0 + GREENS.1) / 2.0 - 0.05) / 0.95;
    assert!(speed(k) - 0.055 > GREENS.0 && speed(k) + 0.055 < GREENS.1, "whatever the wobble does");
    assert!(speed(1.0) > GREENS.1 && speed(0.0) < GREENS.0);
}
