//! The music room: record the carols while the needle stays in the green, then thread the tape at the player and pull its lever.
use crate::shapes::{sign, *};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const NEED: f32 = 4.0;
const GREEN: [f32; 2] = [0.42, 0.68];
const LOUD: f32 = 0.86;
const DIAL: Vector2 = v2(1.3, 1.3);
const PIN: Vector2 = v2(1.3, 0.9);
const REELS: [Vector2; 2] = [v2(0.55, 0.05), v2(2.05, 0.05)];
/// The fader goes from x = 0 to here.
const WAY: f32 = 2.6;
const FADER: f32 = -1.45;
const SLEEPS: Color = Color::rgb(0.4, 0.1, 0.1);
fn fader(gain: f32) -> Vector2 { v2(WAY * gain, FADER) }
/// How loud the choir is, never too quiet for the whole fader.
fn choir(t: f32, phase: [f32; 2]) -> f32 { (1.0 + 0.4 * (0.6 * t + phase[0]).sin() + 0.15 * (1.5 * t + phase[1]).sin()).max(0.6) }
fn level(choir: f32, gain: f32) -> f32 { choir * (0.25 + 1.15 * gain) * 0.55 }
#[cfg(any(test, feature = "play"))]
fn best_gain(choir: f32) -> f32 { (((GREEN[0] + GREEN[1]) / 2.0 / 0.55 / choir - 0.25) / 1.15).clamp(0.0, 1.0) }

#[derive(Default)]
pub struct Record { phase: [f32; 2], clock: f32, gain: f32, needle: f32, recorded: f32, rewinds: f32, turned: f32, errors: u32, grab: bool, hand: Gc<Transform>, reels: Vec<Gc<Transform>>, knob: Gc<Transform>, lamp: Paint, meter: Blush, says: Say, done: bool, #[cfg(feature = "play")] near: bool }
impl Mechanic for Record {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.phase = [roll(0.0, 6.28), roll(0.0, 6.28)];
        self.gain = roll(0.15, 0.6);
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_tapedeck_mic.png", v2(-1.85, -0.1), 2);
        self.meter = Blush::new(k.sprite(root, "task_tapedeck_meter.png", DIAL, 3), Color::WHITE, Color::rgb(1.0, 0.45, 0.4), 2.5);
        self.hand = Gc::new(plate_of(k, root, PIN, v2(0.05, 0.62), Color::rgb(0.72, 0.12, 0.1), 6, Form::round(0.025).standing()).transform());
        sign(k, root, PIN, Sign::Dot, 0.16, Color::rgb(0.2, 0.18, 0.17), 7);
        let band = k.line(root, Color::rgb(0.25, 0.17, 0.12), 0.05, 3, 2);
        for (i, r) in REELS.into_iter().enumerate() {
            kit::point(band, i as i32, r - v2(0.0, 0.5), 3);
            self.reels.push(Gc::new(k.sprite(root, "task_tapedeck_reel.png", r, 4).transform()));
        }
        self.lamp = Paint::new(disc(k, root, v2(1.3, 0.62), 0.3, SLEEPS, 6));
        slot(k, v2(WAY / 2.0, FADER), v2(WAY + 0.55, 0.36), 3);
        for i in 0..7 { k.rect(root, v2(WAY * i as f32 / 6.0, FADER - 0.32), v2(0.04, if i % 3 == 0 { 0.22 } else { 0.14 }), Color::new(0.85, 0.8, 0.7, 0.8), 3); }
        self.knob = Gc::new(k.sprite(root, "task_tapedeck_knob.png", fader(self.gain), 8).transform());
        self.says = head(k, "KEEP THE NEEDLE IN THE GREEN");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.meter.tick(i.dt);
        if self.done { return self.lamp.set(Color::rgb(0.35, 0.9, 0.4)); }
        let held = self.grab;
        self.grab |= i.pressed && (i.at.distance(fader(self.gain)) < 0.5 || kit::within(i.at, v2(WAY / 2.0, FADER), v2(1.5, 0.3)));
        self.grab &= i.down;
        if self.grab { self.gain = part(i.at.x, 0.0, WAY); put(self.knob.get(), fader(self.gain)); }
        if self.grab != held { grow(self.knob.get(), if self.grab { 1.08 } else { 1.0 }); }
        self.needle = towards(self.needle, level(choir(self.clock, self.phase), self.gain) + (self.clock * 23.0).sin() * 0.012, i.dt * 2.2);
        aim(self.hand.get(), 55.0 - 110.0 * self.needle.clamp(0.0, 1.0));
        let mut spin = 0.0;
        if self.rewinds > 0.0 {
            self.rewinds -= i.dt;
            self.says.told(k, "TOO LOUD! TAPE WOUND BACK");
            spin = 260.0;
        } else if self.needle > LOUD {
            (self.recorded, self.rewinds) = ((self.recorded - 1.0).max(0.0), 0.8);
            self.meter.hit();
            self.errors += 1;
            SPARK.play(0.45);
        } else if (GREEN[0]..=GREEN[1]).contains(&self.needle) {
            self.recorded += i.dt;
            spin = -160.0;
            self.says.told(k, "RECORDING");
        } else { self.says.told(k, if self.needle < GREEN[0] { "TOO QUIET, TURN IT UP" } else { "A BIT LOUD, TURN IT DOWN" }); }
        if spin != 0.0 { self.turned += spin * i.dt; for (r, by) in self.reels.iter().zip([1.0, 0.8]) { aim(r.get(), self.turned * by); } }
        self.lamp.set(if spin < 0.0 && self.clock % 0.8 < 0.5 { Color::rgb(1.0, 0.22, 0.18) } else { SLEEPS });
        if self.recorded >= NEED { self.done = true; self.says.told(k, "CAROLS RECORDED"); }
    }
    fn progress(&self) -> f32 { (self.recorded / NEED).min(1.0) }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) {
        if !core::mem::replace(&mut self.near, true) { return (fader(self.gain), false); }
        (fader(best_gain(choir(self.clock + 0.15, self.phase))), true)
    }
}

/// Reel, three rollers, and where the tape goes into the player.
const WAYS: [Vector2; 5] = [v2(2.55, 1.15), v2(1.55, -0.35), v2(0.75, 1.05), v2(0.05, -0.75), v2(-0.85, 0.25)];
const PLAYER: Vector2 = v2(-1.75, 0.0);
const LEVER: Vector2 = v2(2.45, -1.75);
const LONG: f32 = 1.05;
const OFF: f32 = -38.0;
const ON: f32 = 40.0;
/// Its tip, `angle` degrees to the right of straight up.
fn tip(angle: f32) -> Vector2 { LEVER + to(90.0 - angle) * LONG }
#[derive(Default)]
pub struct Thread { reached: usize, drag: bool, angle: f32, grab: bool, running: Option<f32>, turned: f32, spool: Gc<Transform>, player: Gc<Transform>, lever: Gc<Transform>, rollers: Vec<Gc<SpriteRenderer>>, tape: Gc<LineRenderer>, notes: Vec<(Gc<SpriteRenderer>, Vector2, f32)>, says: Say, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Thread {
    /// `end`: where the hand holds the tape.
    fn lay(&self, end: Option<Vector2>) {
        self.tape.set_positionCount((self.reached + 1 + end.is_some() as usize) as i32);
        for (i, p) in WAYS[..=self.reached].iter().copied().chain(end).enumerate() { kit::point(self.tape.get(), i as i32, p, 6); }
    }
}
impl Mechanic for Thread {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.angle = OFF;
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        self.player = Gc::new(k.sprite(root, "task_tapedeck_player.png", PLAYER, 2).transform());
        self.spool = Gc::new(k.sprite(root, "task_tapedeck_reel.png", WAYS[0], 4).transform());
        for w in WAYS.windows(2) {
            let n = (w[0].distance(w[1]) / 0.22).round().max(2.0) as i32;
            for i in 1..n { disc(k, root, Vector2::lerp(w[0], w[1], i as f32 / n as f32), 0.09, Color::new(1.0, 0.95, 0.8, 0.45), 3); }
        }
        self.rollers = WAYS[1..4].iter().map(|p| Gc::new(k.sprite(root, "task_tapedeck_roller.png", *p, 5))).collect();
        disc(k, root, WAYS[4], 0.36, Color::new(0.15, 0.1, 0.08, 0.9), 4);
        self.tape = Gc::new(k.line(root, Color::rgb(0.3, 0.2, 0.13), 0.08, 6, 2));
        pill(k, root, LEVER - v2(0.0, 0.05), v2(1.2, 0.32), Color::rgb(0.42, 0.29, 0.18), 4, 0.14);
        let lever = k.group(root, "lever", LEVER);
        k.sprite(lever, "task_tapedeck_lever.png", v2(0.0, LONG / 2.0), 6);
        self.lever = Gc::new(lever.transform());
        aim(self.lever.get(), -self.angle);
        self.says = head(k, "THREAD THE TAPE");
        self.lay(None);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        for (n, (r, p, age)) in self.notes.iter_mut().enumerate() {
            *age += i.dt;
            *p = *p + v2((*age * 5.0 + n as f32).sin() * 0.4, 0.9) * i.dt;
            put_at(r.transform(), *p, 9);
            r.set_color(Color::WHITE.alpha((1.4 - *age).clamp(0.0, 1.0)));
        }
        if let Some(t) = &mut self.running {
            *t += i.dt;
            self.turned -= 220.0 * i.dt;
            stretch(self.player.get(), 1.0 + (*t * 18.0).sin() * 0.012, 1.0 + (*t * 18.0 + 1.0).sin() * 0.012);
            aim(self.spool.get(), self.turned);
            if self.notes.len() < 6 && *t > self.notes.len() as f32 * 0.22 {
                let p = PLAYER + v2(0.5 + roll(-0.3, 0.3), 1.2);
                self.notes.push((Gc::new(k.sprite(k.root.get(), "task_tapedeck_note.png", p, 9)), p, 0.0));
            }
            self.done |= *t >= 0.7;
            return;
        }
        let last = WAYS.len() - 1;
        if self.reached < last {
            let held = self.drag;
            self.drag |= i.pressed && i.at.distance(WAYS[self.reached]) < 0.5;
            self.drag &= i.down;
            if self.drag && i.at.distance(WAYS[self.reached + 1]) < 0.34 {
                self.reached += 1;
                if let Some(r) = self.rollers.get(self.reached - 1) { r.set_color(Color::rgb(0.75, 1.0, 0.75)); }
                CLICK.play(0.5);
            }
            if self.drag { self.turned -= 200.0 * i.dt; for r in &self.rollers { aim(r.transform(), self.turned); } }
            if self.reached == last { self.drag = false; self.says.told(k, "PULL THE LEVER"); }
            if self.drag || held { self.lay(self.drag.then_some(i.at)); }
            return;
        }
        self.grab |= i.pressed && i.at.distance(tip(self.angle)) < 0.5;
        self.grab &= i.down;
        let before = self.angle;
        let d = i.at - LEVER;
        self.angle = if self.grab { d.x.atan2(d.y.max(0.05)).to_degrees().clamp(OFF, ON) } else { towards(self.angle, OFF, 260.0 * i.dt) };
        if self.angle >= ON - 4.0 {
            (self.angle, self.running, self.turned) = (ON, Some(0.0), 0.0);
            POP.play(0.6);
            self.says.told(k, "PLAYING");
        }
        if self.angle != before { aim(self.lever.get(), -self.angle); }
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else { self.reached as f32 / 4.0 * 0.75 + if self.running.is_some() { 0.25 } else { 0.0 } } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { self.script.path(&WAYS[self.reached..], 0.35).wait(tip(OFF), 0.2).drag(tip(OFF), tip(ON + 6.0), 0.4).wait(tip(ON), 1.2); }
        self.script.next(dt)
    }
}

#[test]
fn the_choir_can_always_be_recorded() {
    for i in 0..400 {
        let c = choir(i as f32 * 0.31, [1.0, 4.0]);
        let l = level(c, best_gain(c));
        assert!((GREEN[0]..=GREEN[1]).contains(&l), "{c} {l}");
    }
}
