//! The safe behind the painting: slide it aside, find the note with the code, turn the dial left, right, left.
use crate::shapes::*;
use atlas_base::{kit::Rotary, prelude::*};
use atlas_mechanics::tools::*;
use games::Input;

const SIGNS: i32 = 6;
const NOTCH: f32 = 60.0;
const SAFE: Vector2 = v2(-0.1, -0.1);
const DIAL: Vector2 = v2(-0.1, 0.0);
const PAINTING: Vector2 = v2(-0.1, -0.05);
const ASIDE: f32 = 2.15;
const LAMP: Vector2 = v2(-2.5, -0.75);
const BOOK: Vector2 = v2(-2.5, 1.0);
/// The note lies behind the lamp, in the book or behind the painting.
const NOTES: [Vector2; 3] = [v2(-2.2, -1.5), v2(-2.45, 1.0), v2(2.05, -0.35)];
/// 1 is left.
const WAYS: [i32; 3] = [1, -1, 1];
const DARK: Color = Color::rgb(0.25, 0.2, 0.18);
const GOLD: Color = Color::rgb(0.95, 0.85, 0.4);
#[derive(Default)]
pub struct WallSafe {
    wheel: Vec<i32>, code: Vec<i32>, hidden: usize, slid: f32, drag: Option<f32>, found: bool, book_open: bool, peek: [Option<f32>; 2], phase: usize, notch: i32, from: i32, turned: f32, shown: f32, jerk: f32, turn: Rotary, opened: f32, errors: u32, hint: f32, done: bool,
    painting: Gc<Transform>, lamp: Gc<Transform>, dial: Gc<Transform>, note: Gc<GameObject>, pointer: Gc<SpriteRenderer>, book: Gc<SpriteRenderer>, door: Gc<SpriteRenderer>, open: Gc<SpriteRenderer>, red: Blush, lights: Vec<Gc<SpriteRenderer>>, says: Say, #[cfg(feature = "play")] script: kit::Script,
}
/// What stands under the pointer.
fn under(wheel: &[i32], notch: i32) -> i32 { wheel[(-notch).rem_euclid(SIGNS) as usize] }
#[derive(PartialEq, Debug)]
enum Turned { Nothing, Right, Wrong }
/// He let go of the dial after `net` notches.
fn let_go(net: i32, way: i32, there: bool) -> Turned { if net == 0 || (net.signum() == way && !there) { Turned::Nothing } else if there && net.signum() == way { Turned::Right } else { Turned::Wrong } }
fn picture(k: &Kit, parent: GameObject, which: i32, p: Vector2, order: i32, size: f32) -> Transform { let t = k.sprite(parent, &format!("task_wallsafe_sym{which}.png"), p, order).transform(); grow(t, size / 0.6); t }
impl WallSafe {
    fn told(&mut self, k: &Kit) { self.says.told(k, if self.slid < 1.0 { "SLIDE THE PAINTING ASIDE" } else if !self.found { "FIND THE NOTE WITH THE CODE" } else if WAYS[self.phase] > 0 { "TURN LEFT TO THE SYMBOL" } else { "TURN RIGHT TO THE SYMBOL" }); }
    fn look(&mut self, k: &Kit, at: usize) {
        if at != self.hidden { self.says.told(k, "NOTHING HERE"); self.hint = 1.0; return; }
        if !core::mem::replace(&mut self.found, true) { POP.play(0.4); }
        self.note.SetActive(true);
        self.told(k);
    }
    fn peeks(&mut self, dt: f32) {
        if let Some(t) = &mut self.peek[0] {
            *t += dt;
            let k = (*t / 0.25).min(1.0).min(1.0 - (*t - 1.2) / 0.25).max(0.0);
            put(self.lamp.get(), LAMP + v2(0.15, 0.6) * k);
            if *t > 1.45 { self.peek[0] = None; }
        }
        if let Some(t) = &mut self.peek[1] {
            *t += dt;
            aim(self.painting.get(), 14.0 * ((*t / 1.1).min(1.0) * core::f32::consts::PI).sin());
            if *t > 1.1 { self.peek[1] = None; }
        }
    }
    fn release(&mut self, k: &Kit) {
        match let_go(self.notch - self.from, WAYS[self.phase], under(&self.wheel, self.notch) == self.code[self.phase]) {
            Turned::Nothing => {}
            Turned::Wrong => {
                self.errors += 1;
                self.red.hit();
                self.phase = 0;
                for l in &self.lights { l.set_color(DARK); }
                self.says.told(k, "WRONG, START AGAIN");
                self.hint = 1.3;
            }
            Turned::Right => {
                self.lights[self.phase].set_color(Color::rgb(0.4, 1.0, 0.45));
                self.phase += 1;
                POP.play(0.5);
                if self.phase < 3 { return self.told(k); }
                self.done = true;
                for r in [&self.door, &self.pointer].into_iter().chain(&self.lights) { hide(r.get()); }
                self.dial.gameObject().SetActive(false);
                show(self.open.get());
                self.says.told(k, "THE SAFE IS OPEN");
            }
        }
    }
}
impl Mechanic for WallSafe {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.code = vec![0, 1, 2];
        shuffle(&mut self.code, &mut pick);
        self.wheel = (0..SIGNS).collect();
        loop { shuffle(&mut self.wheel, &mut pick); if self.wheel[0] != self.code[0] { break; } }
        self.hidden = pick(3);
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        self.door = Gc::new(k.sprite(root, "task_wallsafe_safe.png", SAFE, 2));
        self.red = Blush::new(self.door.get(), Color::WHITE, Color::rgb(1.0, 0.55, 0.5), 2.0);
        self.open = Gc::new(k.sprite(root, "task_wallsafe_open.png", SAFE, 2));
        hide(self.open.get());
        let dial = k.group(root, "dial", DIAL);
        self.dial = Gc::new(dial.transform());
        k.sprite(dial, "task_wallsafe_dial.png", Vector2::ZERO, 3);
        for (i, s) in self.wheel.iter().enumerate() { let a = i as f32 * NOTCH; aim(picture(k, dial, *s, to(90.0 + a) * 0.52, 4, 0.36), a); }
        self.pointer = Gc::new(k.symbol(root, DIAL + v2(0.0, 0.9), 0, 0.22, GOLD, 5));
        aim(self.pointer.transform(), 180.0);
        self.lights = (0..3).map(|i| Gc::new(disc(k, root, SAFE + v2(-0.35 + i as f32 * 0.35, -0.95), 0.17, DARK, 5))).collect();
        self.turn = Rotary::new(DIAL, 0.2, 1.05);
        self.lamp = Gc::new(k.sprite(root, "task_wallsafe_lamp.png", LAMP, 6).transform());
        self.book = Gc::new(k.sprite(root, "task_wallsafe_book.png", BOOK, 6));
        self.painting = Gc::new(k.sprite(root, "task_wallsafe_painting.png", PAINTING, 10).transform());
        let note = k.group(root, "note", NOTES[self.hidden]);
        kit::set_order(note.transform(), 14);
        k.sprite(note, "task_wallsafe_note.png", Vector2::ZERO, 14);
        for (i, (s, way)) in self.code.iter().zip(WAYS).enumerate() {
            let x = (i as f32 - 1.0) * 0.4;
            picture(k, note, *s, v2(x, 0.12), 15, 0.32);
            aim(k.symbol(note, v2(x, -0.25), 0, 0.16, Color::rgb(0.3, 0.2, 0.15), 15).transform(), way as f32 * 90.0);
        }
        note.SetActive(false);
        self.note = Gc::new(note);
        self.says = head(k, "SLIDE THE PAINTING ASIDE");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.red.tick(i.dt);
        self.peeks(i.dt);
        if self.done {
            if self.opened < 1.0 { self.opened = (self.opened + i.dt / 0.25).min(1.0); stretch(self.open.transform(), lerp(0.8, 1.0, self.opened), 1.0); }
            return;
        }
        if self.hint > 0.0 { self.hint -= i.dt; if self.hint <= 0.0 { self.told(k); } }
        if self.jerk > 0.0 {
            self.jerk = (self.jerk - i.dt * 6.0).max(0.0);
            self.pointer.set_color(Color::lerp(GOLD, Color::WHITE, self.jerk));
            grow(self.pointer.transform(), 0.22 * (1.0 + self.jerk * 0.4));
            grow(self.dial.get(), 1.0 + self.jerk * 0.03);
        }
        let rest = self.notch as f32 * NOTCH;
        let goal = rest + if self.turn.held { (self.turned - rest).clamp(-12.0, 12.0) } else { 0.0 };
        if (goal - self.shown).abs() > 0.01 { self.shown = lerp(self.shown, goal, (i.dt * 18.0).min(1.0)); aim(self.dial.get(), self.shown); }
        let on_painting = i.pressed && kit::within(i.at, PAINTING + v2(self.slid * ASIDE, 0.0), v2(1.2, 1.1));
        if self.slid < 1.0 && on_painting { self.drag = Some(i.at.x - self.slid * ASIDE); }
        if let Some(x) = self.drag {
            self.slid = ((i.at.x - x) / ASIDE).clamp(0.0, 1.0);
            if !i.down {
                self.drag = None;
                self.slid = if self.slid > 0.5 { 1.0 } else { 0.0 };
                if self.slid == 1.0 { THUD.play(0.4); self.told(k); }
            }
            return put(self.painting.get(), PAINTING + v2(self.slid * ASIDE, 0.0));
        }
        if on_painting && self.peek[1].is_none() { self.peek[1] = Some(0.0); return self.look(k, 2); }
        if i.pressed && self.peek[0].is_none() && kit::within(i.at, LAMP, v2(0.5, 0.8)) { self.peek[0] = Some(0.0); return self.look(k, 0); }
        if i.pressed && kit::within(i.at, BOOK, v2(0.6, 0.45)) {
            self.book_open = !self.book_open;
            self.book.set_sprite(k.picture(if self.book_open { "task_wallsafe_bookopen.png" } else { "task_wallsafe_book.png" }));
            if self.book_open { self.look(k, 1); }
            return;
        }
        if self.slid < 1.0 { return; }
        let held = self.turn.held;
        self.turn.tick(i);
        if self.turn.held && !held { (self.from, self.turned) = (self.notch, rest); }
        if !self.turn.held { if held { self.release(k); } return; }
        self.turned += self.turn.delta;
        let n = (self.turned / NOTCH).round() as i32;
        if n != self.notch { (self.notch, self.jerk) = (n, 1.0); CLICK.play(0.6); }
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else { (self.slid >= 1.0) as i32 as f32 * 0.15 + self.found as i32 as f32 * 0.15 + self.phase as f32 * 0.22 } }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let s = &mut self.script;
            if self.slid < 1.0 { s.drag(PAINTING, PAINTING + v2(ASIDE + 0.1, 0.0), 0.4).wait(Vector2::ZERO, 0.2); }
            let spot = [LAMP, BOOK, PAINTING + v2(ASIDE, 0.0)][self.hidden];
            s.tap(spot).wait(spot, 0.6);
            let mut now = self.notch;
            for (code, way) in self.code.iter().zip(WAYS).skip(self.phase) {
                let n = way_to(&self.wheel, now, *code, way);
                s.arc(DIAL, 0.6, -30.0, n as f32 * NOTCH, n.abs() as f32 * 0.18).wait(DIAL + v2(0.6, 0.0), 0.15);
                now += n;
            }
            s.wait(Vector2::ZERO, 1.0);
        }
        self.script.next(dt)
    }
}
/// How many notches in this direction until the sign is under the pointer, at least one.
#[cfg(any(test, feature = "play"))]
fn way_to(wheel: &[i32], now: i32, goal: i32, way: i32) -> i32 { (1..=SIGNS).map(|n| now + n * way).find(|n| under(wheel, *n) == goal).unwrap_or(now) - now }
#[test]
fn every_code_opens_the_safe() {
    let mut l = Luck::new(9);
    for _ in 0..200 {
        let (mut wheel, mut code): (Vec<i32>, Vec<i32>) = ((0..SIGNS).collect(), vec![0, 1, 2]);
        shuffle(&mut wheel, &mut |n| l.below(n));
        shuffle(&mut code, &mut |n| l.below(n));
        let mut now = 0;
        for (c, way) in code.into_iter().zip(WAYS) {
            let n = way_to(&wheel, now, c, way);
            now += n;
            assert!(n * way > 0 && let_go(n, way, under(&wheel, now) == c) == Turned::Right);
        }
    }
    assert_eq!((let_go(0, 1, true), let_go(2, 1, false), let_go(-1, 1, true), let_go(-1, 1, false)), (Turned::Nothing, Turned::Nothing, Turned::Wrong, Turned::Wrong));
}
