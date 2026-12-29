//! The bird feeder: ring the bell just when a crow lands. Six have to go.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const NEED: usize = 6;
/// It may ring this long before a crow lands, and this long after.
const EARLY: f32 = 0.5;
const LATE: f32 = 0.12;
const SITS: f32 = 1.7;
const PULL: f32 = 0.55;
const SIZE: f32 = 0.85;
/// From the feet of a crow to its middle.
const BODY: Vector2 = v2(0.0, 0.51);
const GROUND: f32 = -1.95;
const BELL: Vector2 = v2(2.02, 0.29);
const BELL_HIGH: f32 = 0.56;
const HANDLE: Vector2 = v2(2.02, -0.92);
const PERCHES: [Vector2; 6] = [v2(-1.91, 0.52), v2(-2.65, -0.15), v2(-1.05, -0.1), v2(0.45, 0.33), v2(-0.2, -0.52), v2(1.42, -0.52)];
const WOOD: Color = Color::rgb(0.55, 0.36, 0.2);
const SHINE: Color = Color::rgb(1.0, 0.86, 0.3);
const RING: &str = "RING THE BELL AS THEY LAND";
static DING: Cue = Cue::stored(&maps::STORE, "sfx_task_crowbell");
/// Curve of the flight: from, over, and how long it takes.
#[derive(Clone, Copy)]
struct Flight { from: Vector2, over: Vector2, takes: f32 }
impl Flight {
    fn at(&self, perch: usize, t: f32) -> Vector2 { let u = 1.0 - (1.0 - (t / self.takes).clamp(0.0, 1.0)).powi(2); self.from * ((1.0 - u) * (1.0 - u)) + self.over * (2.0 * (1.0 - u) * u) + PERCHES[perch] * (u * u) }
}
#[derive(Clone, Copy)]
enum Now {
    /// Until then.
    Away(f32),
    Comes(usize, Flight),
    /// The first ones sat there from the beginning: nobody has to scare them.
    Sits(usize, bool),
    /// Its speed, and whether it was the bell.
    Leaves(Vector2, bool),
    Gone,
}
#[derive(Clone, Copy, PartialEq)]
enum Look { Glide, Flare, Sit, Flap }
struct Crow { of: Gc<SpriteRenderer>, now: Now, t: f32, at: Vector2, hop: f32, look: Look, left: bool }
impl Crow {
    fn perch(&self) -> Option<usize> { match self.now { Now::Comes(p, _) | Now::Sits(p, _) => Some(p), _ => None } }
    fn landing(&self) -> bool { lands(self.now, self.t) }
    fn look(&mut self, looks: &[Gc<Sprite>], l: Look, left: bool) {
        if core::mem::replace(&mut self.look, l) != l { self.of.set_sprite(looks[l as usize].get()); }
        if core::mem::replace(&mut self.left, left) != left { self.of.set_flipX(left); }
    }
    fn leaves(&mut self, speed: Vector2, bell: bool) { (self.now, self.t) = (Now::Leaves(speed, bell), 0.0); aim(self.of.transform(), 0.0); }
}
fn lands(now: Now, t: f32) -> bool { match now { Now::Comes(_, f) => f.takes - t <= EARLY, Now::Sits(_, first) => !first && t <= LATE, _ => false } }
#[derive(Default)]
pub struct Crows {
    l: Vec<Crow>, looks: Vec<Gc<Sprite>>, marks: Vec<(Gc<SpriteRenderer>, Paint)>, light: [f32; 6], bell: Gc<Transform>, handle: Gc<SpriteRenderer>, wood: Paint, cord: Vec<Gc<LineRenderer>>, waves: Vec<(Curve, f32)>, snow: Puffs, snows: f32,
    y: f32, grab: Option<f32>, ready: bool, swing: f32, swings: f32, locked: f32, drawn: Option<(f32, Vector2)>, scared: usize, clock: f32, hint: f32, says: Say, errors: u32, done: bool, #[cfg(feature = "play")] script: kit::Script,
}
/// The lower edge of the bell when it is turned by this.
fn rim(turned: f32) -> Vector2 { BELL + to(turned - 90.0) * (BELL_HIGH - 0.04) }
impl Crows {
    fn say(&mut self, k: &Kit, s: &'static str, seconds: f32) { if !self.done { self.says.told(k, s); self.hint = seconds; } }
    fn puff(&mut self, at: Vector2) { self.snow.from = at + v2(0.0, 0.05); self.snows = 0.12; }
    fn launch(&mut self, n: usize) {
        let from = pick(PERCHES.len());
        let free = (0..PERCHES.len()).map(|i| (from + i) % PERCHES.len()).find(|p| !self.l.iter().any(|c| c.perch() == Some(*p)));
        let c = &mut self.l[n];
        let Some(p) = free else { c.now = Now::Away(self.clock + 0.3); return };
        let goal = PERCHES[p];
        let left = Random::value() < match goal.x { x if x > 1.2 => 0.75, x if x < -1.2 => 0.25, _ => 0.5 };
        let from = v2(if left { -2.9 } else { 2.9 }, roll(1.45, 1.8));
        let f = Flight { from, over: v2(lerp(from.x, goal.x, 0.55), from.y.max(goal.y + 0.5) + 0.35), takes: roll(1.45, 1.85) };
        (c.now, c.t) = (Now::Comes(p, f), 0.0);
        c.of.set_color(Color::WHITE.alpha(0.0));
        show(c.of.get());
        c.look(&self.looks, Look::Glide, !left);
    }
    fn fly(&mut self, k: &Kit, n: usize, dt: f32) {
        let (clock, done) = (self.clock, self.done);
        let c = &mut self.l[n];
        let t = c.of.transform();
        c.t += dt;
        match c.now {
            Now::Away(until) => if !done && clock >= until { self.launch(n); },
            Now::Comes(p, f) => {
                let left = f.takes - c.t;
                let soon = left <= EARLY;
                c.at = f.at(p, c.t) + BODY;
                put(t, c.at);
                let flip = c.left;
                c.look(&self.looks, if left <= EARLY + 0.05 { Look::Flare } else { Look::Glide }, flip);
                if c.t - dt < 0.25 { c.of.set_color(Color::WHITE.alpha((c.t / 0.25).min(1.0))); }
                let k = (c.t / f.takes).min(1.0);
                self.light[p] = if soon { 0.55 + 0.3 * (clock * 22.0).sin() } else { (k * 1.4).min(1.0) * 0.28 };
                grow(self.marks[p].0.transform(), if soon { 1.15 } else { 0.8 + 0.2 * k });
                if left <= 0.0 { (c.now, c.t, c.hop) = (Now::Sits(p, false), 0.0, 0.0); self.puff(PERCHES[p]); }
            }
            Now::Sits(p, first) => {
                let (landed, late) = (c.t > LATE, c.t > LATE && c.t - dt <= LATE);
                let flip = c.left;
                if landed { c.look(&self.looks, Look::Sit, flip); } else { self.light[p] = 0.5; }
                c.hop = (c.hop - dt * 0.4).max(0.0);
                c.at = PERCHES[p] + BODY + v2(0.0, c.hop);
                put(t, c.at);
                let peck = if c.t % 0.7 < 0.12 { 4.0 } else { 0.0 };
                aim(t, if flip { peck } else { -peck });
                if c.t >= SITS {
                    let side = if c.at.x < 0.5 { -1.0 } else { 1.0 };
                    c.leaves(v2(1.6 * side, 2.2), false);
                    self.puff(PERCHES[p]);
                }
                if late && !first { self.say(k, "TOO LATE! IT LANDED", 1.1); }
            }
            Now::Leaves(speed, bell) => {
                let speed = speed + v2(1.5 * speed.x.signum(), 2.5) * dt;
                c.now = Now::Leaves(speed, bell);
                c.at = c.at + speed * dt;
                put(t, c.at);
                c.look(&self.looks, if c.t % 0.16 < 0.08 { Look::Flap } else { Look::Glide }, speed.x < 0.0);
                let edge = ((2.95 - c.at.x.abs()).min(1.75 - c.at.y) / 0.35).clamp(0.0, 1.0);
                let seen = edge.min(1.0 - ((c.t - 0.35) / 0.4).clamp(0.0, 1.0));
                c.of.set_color(Color::WHITE.alpha(seen));
                if seen <= 0.0 { hide(c.of.get()); c.now = if bell { Now::Gone } else { Now::Away(clock + roll(0.5, 0.9)) }; }
            }
            Now::Gone => {}
        }
    }
    fn ring(&mut self, k: &Kit) {
        (self.swing, self.swings) = (1.0, 0.0);
        DING.play(0.55);
        for (i, w) in self.waves.iter_mut().enumerate() { w.0.of.set_enabled(false); w.1 = i as f32 * -0.12; }
        if self.done { return; }
        let before = self.scared;
        for n in 0..self.l.len() {
            let c = &mut self.l[n];
            let Some(p) = c.perch().filter(|_| c.landing()) else { continue };
            let side = if c.at.x < BELL.x - 0.3 { -1.0 } else { 1.0 };
            c.of.set_color(Color::WHITE);
            c.leaves(v2(2.2 * side, 2.6), true);
            self.scared += 1;
            self.puff(PERCHES[p]);
        }
        if self.scared > before {
            if self.scared >= NEED { self.done = true; self.says.told(k, "ALL CLEAR!"); } else { self.say(k, if self.scared > before + 1 { "TWO AT ONCE!" } else { "SHOO!" }, 0.6); }
            return;
        }
        self.errors += 1;
        self.locked = 0.7;
        let comes = self.l.iter().any(|c| matches!(c.now, Now::Comes(..)));
        self.say(k, if comes { "TOO EARLY! WAIT FOR THE LANDING" } else { "NO CROW IS LANDING" }, 1.2);
        for c in self.l.iter_mut().filter(|c| matches!(c.now, Now::Sits(..))) { c.hop = 0.08; }
    }
    fn pull(&mut self, k: &Kit, i: Input) {
        if self.done || !i.down { self.grab = None; }
        if i.pressed && !self.done {
            let near = i.at.distance(v2(HANDLE.x, self.y)) < 0.45;
            let turned = self.drawn.map_or(0.0, |d| d.0);
            let on_cord = kit::to_segment(i.at, rim(turned), v2(HANDLE.x, self.y)) < 0.2 && i.at.y < BELL.y - BELL_HIGH;
            if self.locked <= 0.0 && (near || on_cord) { self.grab = Some(self.y - i.at.y); } else if near { self.say(k, "THE BELL IS STILL SWINGING", 0.8); } else { self.say(k, "PULL THE BELL CORD", 1.0); }
        }
        let goal = self.grab.map_or(HANDLE.y, |d| (i.at.y + d).clamp(HANDLE.y - PULL, HANDLE.y));
        self.y = towards(self.y, goal, i.dt * if self.grab.is_some() { 14.0 } else { 4.5 });
        if self.ready && self.y <= HANDLE.y - PULL * 0.8 { self.ready = false; self.ring(k); }
        self.ready |= self.y >= HANDLE.y - PULL * 0.3;
    }
    fn hang(&mut self, dt: f32) {
        let turned = (self.swings * 13.0).sin() * 26.0 * self.swing + (HANDLE.y - self.y) * 10.0;
        let handle = v2(HANDLE.x + (self.swings * 9.0).sin() * 0.04 * self.swing, self.y);
        if self.drawn.replace((turned, handle)) != Some((turned, handle)) {
            aim(self.bell.get(), turned);
            put(self.handle.transform(), handle);
            for (l, order) in self.cord.iter().zip([5, 6]) { kit::point(l.get(), 0, rim(turned), order); kit::point(l.get(), 1, handle + v2(0.0, 0.17), order); }
        }
        self.wood.set(if self.locked > 0.0 { Color::rgb(0.6, 0.6, 0.62) } else { WOOD });
        for (l, t) in self.waves.iter_mut().filter(|w| w.1 < 0.55) {
            let before = *t;
            *t += dt;
            let k = *t / 0.55;
            if k >= 1.0 { l.of.set_enabled(false); }
            if !(0.0..1.0).contains(&k) { continue; }
            if before <= 0.0 { l.of.set_enabled(true); }
            let c = Color::new(1.0, 0.95, 0.75, (1.0 - k) * 0.85);
            l.of.SetColors(c, c);
            l.draw(8, |s| { let d = to(s * 360.0); BELL + v2(0.0, BELL_HIGH * -0.55) + v2(d.x, d.y * 0.8) * (0.35 + 1.5 * k) });
        }
    }
}
impl Mechanic for Crows {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        scene(k, "task_crows_scene.png");
        for (file, x, dark, wide) in [("task_crows_scarecrow.png", -1.85, 0.0, v2(0.9, 0.18)), ("task_crows_feeder.png", 0.45, 0.0, v2(0.6, 0.14)), ("task_crows_post.png", 2.42, 0.58, v2(0.6, 0.14))] {
            shadow(k, root, v2(x + dark, GROUND + 0.02), wide.x, wide.y, 2, 0.3);
            k.sprite_at(root, file, 100.0, v2(x, GROUND), 3, v2(0.5, 0.0));
        }
        self.marks = PERCHES.iter().map(|p| { let r = plate_of(k, root, *p + v2(0.0, 0.02), v2(0.7, 0.16), SHINE.alpha(0.0), 4, Form::soft(0.08)); (Gc::new(r), Paint::new(r)) }).collect();
        self.bell = Gc::new(k.sprite_at(root, "task_crows_bell.png", 100.0, BELL, 6, v2(0.5, 1.0)).transform());
        self.cord = [(INK, 0.085, 5), (Color::rgb(0.86, 0.76, 0.55), 0.045, 6)].into_iter().map(|(c, w, o)| Gc::new(k.line(root, c, w, o, 2))).collect();
        self.handle = Gc::new(pill(k, root, HANDLE, v2(0.17, 0.38), WOOD, 7, 0.08));
        self.wood = Paint::new(self.handle.get());
        self.y = HANDLE.y;
        self.ready = true;
        self.waves = (0..2).map(|_| { let l = k.line(root, Color::CLEAR, 0.05, 8, 33); l.set_enabled(false); (Curve::new(l, 33), 9.0) }).collect();
        self.snow = Puffs::new(k, root, 14, Color::WHITE.alpha(0.85), 9);
        (self.snow.spread, self.snow.rise, self.snow.size, self.snow.rate, self.snow.on) = (0.25, 0.35, 0.16, 40.0, false);
        self.looks = ["glide", "flare", "sit", "flap"].iter().map(|n| Gc::new(k.picture(&format!("task_crows_{n}.png")))).collect();
        let mut order: Vec<usize> = (0..PERCHES.len()).collect();
        shuffle(&mut order, &mut pick);
        let mut next = 0.5;
        for (i, p) in order.into_iter().enumerate().take(NEED) {
            let r = k.show(root, "crow", self.looks[0].get(), PERCHES[p] + BODY, 10);
            grow(r.transform(), SIZE);
            let mut c = Crow { of: Gc::new(r), now: Now::Away(next), t: 0.0, at: PERCHES[p] + BODY, hop: 0.0, look: Look::Glide, left: false };
            next += roll(0.85, 1.25);
            // two sit there already
            if i < 2 { (c.now, c.t) = (Now::Sits(p, true), SITS - 1.3 - i as f32 * 0.5); c.look(&self.looks, Look::Sit, PERCHES[p].x > 0.5); } else { hide(r); }
            self.l.push(c);
        }
        self.says = words(k, 2.08, 2.3, RING);
        DING.warm();
        self.hang(0.0);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.swings += i.dt;
        self.swing = (self.swing - i.dt * 1.1).max(0.0);
        self.locked = (self.locked - i.dt).max(0.0);
        if self.hint > 0.0 { self.hint -= i.dt; if self.hint <= 0.0 && !self.done { self.says.told(k, RING); } }
        self.snows = (self.snows - i.dt).max(0.0);
        self.snow.on = self.snows > 0.0;
        self.snow.tick(i.dt);
        self.pull(k, i);
        self.hang(i.dt);
        self.light = [0.0; 6];
        for n in 0..self.l.len() { self.fly(k, n, i.dt); }
        for (m, a) in self.marks.iter_mut().zip(self.light) { m.1.set(SHINE.alpha(a)); }
    }
    fn progress(&self) -> f32 { self.scared as f32 / NEED as f32 }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        let soon = self.l.iter().any(|c| matches!(c.now, Now::Comes(_, f) if (0.08..=0.34).contains(&(f.takes - c.t))));
        if self.script.is_empty() {
            if !soon || self.done || self.locked > 0.0 || !self.ready { return (HANDLE + v2(0.6, 0.0), false); }
            let low = HANDLE - v2(0.0, PULL + 0.15);
            self.script.wait(HANDLE, 0.02).part(HANDLE, HANDLE, 0.03, true).part(HANDLE, low, 0.07, true).part(low, low, 0.05, true).wait(low, 0.05);
        }
        self.script.next(dt)
    }
}
#[test]
fn only_a_landing_crow_counts() {
    let f = Flight { from: v2(-2.9, 1.5), over: v2(0.0, 2.0), takes: 1.6 };
    assert_eq!([0.5, 1.09, 1.11, 1.6].map(|t| lands(Now::Comes(3, f), t)), [false, false, true, true]);
    assert_eq!([0.0, 0.11, 0.13].map(|t| lands(Now::Sits(3, false), t)), [true, true, false]);
    assert!(!lands(Now::Sits(3, true), 0.0) && !lands(Now::Gone, 0.0));
    assert_eq!((f.at(3, 0.0), f.at(3, 1.6)), (f.from, PERCHES[3]));
}
