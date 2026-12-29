//! The lights of Hollowmere in winter: by candlelight, find the sooty fuse, put a new one in, push the main switch up. It repairs all wrong switches at once.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const FUSES: usize = 6;
const SWITCHES: u8 = 0b1_1111;
const BOX: Vector2 = v2(-0.55, -0.05);
const SPARE: Vector2 = v2(-2.6, -1.45);
const PLATE: Vector2 = v2(2.35, -0.15);
fn socket(i: usize) -> Vector2 { BOX + v2(-1.0 + (i % 3) as f32, if i < 3 { 0.6 } else { -0.65 }) }
#[derive(Default, Clone, Copy, PartialEq)]
enum Part { #[default] Find, Insert, Switch, Wait }
/// He pushed the main switch: what he sent, and whether it has arrived. Others may work on the same switches, so it is sent again when nothing moves for a while.
#[derive(Default)]
struct Sent { from: u8, seen: u8, moved: bool, still: f32, quiet: f32, since: f32, patience: f32, right: f32 }
impl Sent {
    /// True when the wrong ones have to be sent again.
    fn again(&mut self, now: u8, dt: f32) -> bool {
        if core::mem::replace(&mut self.right, 0.0) > 0.0 { (self.moved, self.still) = (true, 0.0); }
        self.since += dt;
        if now == self.seen { self.still += dt; } else { self.moved |= now != self.from; (self.seen, self.still) = (now, 0.0); }
        (self.moved && self.still >= self.quiet) || self.since >= self.patience
    }
}
#[derive(Default)]
pub struct DarkSearch {
    live: bool, bad: usize, part: Part, fuses: Vec<Gc<SpriteRenderer>>, grab: Option<(usize, Vector2)>, pulled: bool, blamed: bool, wiggle: Option<(usize, f32)>, spare: Gc<SpriteRenderer>, drag: bool, lever: Gc<Transform>, press: Option<f32>, up: f32, sent: Sent,
    dark: Dark, candle: Gc<SpriteRenderer>, flame: Gc<SpriteRenderer>, warm: Gc<SpriteRenderer>, light: f32, clock: f32, bits: Bits, says: Say, done: bool, leave: bool, errors: u32, #[cfg(feature = "play")] script: kit::Script,
}
/// The switches that stand wrong, and how all of them stand.
fn wrong() -> Option<(u8, u8)> { sabotage::system::<SwitchSystem>(SystemTypes::Electrical).map(|s| ((s.ActualSwitches() ^ s.ExpectedSwitches()) & SWITCHES, s.ActualSwitches())) }
impl DarkSearch {
    fn light(&mut self, p: Vector2) {
        let t = self.clock;
        self.dark.set(p, 0.9 * (1.0 + 0.04 * (t * 11.0).sin() + 0.03 * (t * 27.0 + 1.3).sin()));
        let f = self.dark.at + v2(0.32, -0.08);
        put(self.flame.transform(), f);
        stretch(self.flame.transform(), 1.0 + 0.12 * (t * 19.0).sin(), 1.0 + 0.18 * (t * 23.0 + 0.5).sin());
        put(self.candle.transform(), f + v2(0.0, 0.01));
    }
    fn send(&mut self) {
        let Some((bad, now)) = wrong() else { return };
        self.sent = Sent { from: now, seen: now, quiet: roll(0.4, 1.4), patience: roll(2.0, 3.5), ..Default::default() };
        for i in (0..5).filter(|i| bad >> i & 1 == 1) { sabotage::update(SystemTypes::Electrical, i); }
    }
    fn pull(&mut self, i: Input) {
        if i.pressed { (self.grab, self.blamed) = ((0..FUSES).rev().find(|n| kit::within(i.at, socket(*n), v2(0.28, 0.45))).map(|n| (n, i.at)), false); }
        let Some((n, from)) = self.grab else { return };
        let way = i.at - from;
        let f = self.fuses[n].get();
        if n != self.bad {
            if way.magnitude() > 0.25 && !core::mem::replace(&mut self.blamed, true) { self.errors += 1; self.wiggle = Some((n, 0.3)); }
        } else if i.down {
            if way.magnitude() > 0.45 && !core::mem::replace(&mut self.pulled, true) { layer(f, 16); }
            put(f.transform(), if self.pulled { i.at } else { socket(n) + way * 0.35 });
        } else if self.pulled {
            self.bits.add(f, i.at, 16, Color::WHITE, v2(roll(-0.6, 0.6), 0.8), 0.9, roll(-200.0, 200.0));
            self.part = Part::Insert;
        } else { put(f.transform(), socket(n)); }
        if !i.down { self.grab = None; }
    }
    fn insert(&mut self, k: &Kit, i: Input) {
        let r = self.spare.get();
        if i.pressed && i.at.distance(SPARE) < 0.5 { self.drag = true; layer(r, 16); aim(r.transform(), 0.0); }
        if !self.drag { return; }
        put(r.transform(), i.at);
        if i.down { return; }
        self.drag = false;
        let p = socket(self.bad);
        if !kit::within(i.at, p, v2(0.45, 0.55)) { put(r.transform(), SPARE); aim(r.transform(), 90.0); return layer(r, 6); }
        put(r.transform(), p);
        layer(r, 4);
        let (p, c) = (p + v2(0.0, 0.4), Color::rgb(1.0, 0.85, 0.4));
        for _ in 0..5 { self.bits.add(spark(k, p, 0.04, c, 17), p, 17, c, v2(roll(-1.2, 1.2), roll(0.3, 1.5)), 0.35, 0.0); }
        self.part = Part::Switch;
    }
    fn push(&mut self, k: &Kit, i: Input) {
        if i.pressed && kit::within(i.at, PLATE - v2(0.0, 0.2), v2(0.6, 1.05)) { self.press = Some(i.at.y); }
        if !i.down { self.press = None; }
        let before = self.up;
        self.up = match self.press { Some(y) => ((i.at.y - y) / 0.85).clamp(0.0, 1.0), None => towards(before, 0.0, i.dt * 4.0) };
        if self.up >= 0.97 { self.up = 1.0; }
        if self.up != before { aim(self.lever.get(), lerp(165.0, 15.0, ease(self.up))); }
        if self.up < 1.0 { return; }
        self.part = Part::Wait;
        self.says.told(k, "LIGHTS ON");
        if self.live { self.send(); } else { self.done = true; }
    }
}
impl Mechanic for DarkSearch {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.live = k.console.is_some() && wrong().is_some();
        self.bad = pick(FUSES);
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        self.warm = Gc::new(glow(k, root, BOX, 6.0, Color::CLEAR, 1));
        k.sprite(root, "task_darksearch_box.png", BOX, 2);
        self.fuses = (0..FUSES).map(|i| Gc::new(k.sprite(root, if i == self.bad { "task_darksearch_fuse_sooty.png" } else { "task_darksearch_fuse.png" }, socket(i), 4))).collect();
        k.sprite(root, "task_darksearch_spare_tray.png", SPARE - v2(0.0, 0.3), 2);
        self.spare = Gc::new(k.sprite(root, "task_darksearch_fuse.png", SPARE, 6));
        aim(self.spare.transform(), 90.0);
        k.sprite(root, "task_darksearch_plate.png", PLATE, 2);
        self.lever = Gc::new(k.sprite_at(root, "task_darksearch_lever.png", 100.0, PLATE, 5, v2(0.5, 0.08)).transform());
        aim(self.lever.get(), 165.0);
        self.dark = Dark::new(k, v2(-3.25, -2.25), v2(3.25, 2.25), Color::new(0.02, 0.02, 0.04, 0.97), 18, false);
        self.candle = Gc::new(k.sprite_at(root, "task_darksearch_candle.png", 100.0, Vector2::ZERO, 19, v2(0.5, 1.0)));
        self.flame = Gc::new(k.sprite_at(root, "task_darksearch_flame.png", 100.0, Vector2::ZERO, 19, v2(0.5, 0.05)));
        self.says = words(k, 2.12, 2.2, "FIND THE SOOTY FUSE");
        self.light(BOX + v2(1.2, -1.3));
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt, 6.0);
        if self.leave { return; }
        if self.done {
            if self.light >= 1.0 { return; }
            self.light = (self.light + i.dt / 0.45).min(1.0);
            self.dark.fade(1.0 - self.light);
            for r in [&self.candle, &self.flame] { r.set_color(Color::WHITE.alpha((1.0 - self.light * 3.0).max(0.0))); }
            return self.warm.set_color(Color::new(1.0, 0.85, 0.55, 0.35 * self.light));
        }
        self.light(i.at);
        if let Some((n, left)) = self.wiggle {
            let left = (left - i.dt).max(0.0);
            aim(self.fuses[n].transform(), (self.clock * 60.0).sin() * 9.0 * left / 0.3);
            self.wiggle = (left > 0.0).then_some((n, left));
        }
        let state = if self.live { wrong() } else { None };
        if self.part == Part::Wait {
            let Some((bad, now)) = state else { self.done = true; return };
            if bad == 0 { self.sent.right += i.dt; self.done = self.sent.right >= 0.6; } else if self.sent.again(now, i.dt) { self.send(); }
            return;
        }
        if state.is_some_and(|s| s.0 == 0) { self.leave = true; return; }
        match self.part { Part::Find => self.pull(i), Part::Insert => self.insert(k, i), _ => self.push(k, i) }
        self.says.told(k, match self.part { Part::Find => "FIND THE SOOTY FUSE", Part::Insert => "INSERT THE NEW FUSE", Part::Switch => "PUSH THE MAIN SWITCH UP", Part::Wait => "LIGHTS ON" });
    }
    fn progress(&self) -> f32 { match self.part { _ if self.done => 1.0, Part::Find => if self.grab.is_some_and(|g| g.0 == self.bad) { 0.2 } else { 0.0 }, Part::Insert => 0.35, Part::Switch => 0.5 + self.up * 0.4, Part::Wait => 0.95 } }
    fn done(&self) -> bool { self.done }
    fn leave(&self) -> bool { self.leave }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let (bad, lever) = (socket(self.bad), PLATE - v2(0.0, 0.6));
            let (out, up) = (bad + v2(0.3, -1.0), lever + v2(0.0, 1.1));
            let s = &mut self.script;
            if self.part == Part::Find {
                let (a, b) = (socket((self.bad + 2) % FUSES), socket((self.bad + 4) % FUSES));
                s.part(BOX + v2(1.2, -1.3), a, 0.35, false).part(a, b, 0.35, false).part(b, bad, 0.35, false).wait(bad, 0.1).part(bad, bad, 0.06, true).part(bad, out, 0.3, true).wait(out, 0.1);
            }
            if self.part != Part::Switch { s.part(out, SPARE, 0.4, false).part(SPARE, SPARE, 0.08, true).part(SPARE, bad, 0.45, true).part(bad, bad, 0.06, true).wait(bad, 0.12); }
            s.part(bad, lever, 0.45, false).part(lever, lever, 0.06, true).part(lever, up, 0.3, true).part(up, up, 0.1, true).wait(lever, 1.5);
        }
        self.script.next(dt)
    }
}
#[test]
fn it_sends_again_only_when_nothing_moves() {
    let new = || Sent { from: 0b101, seen: 0b101, quiet: 0.5, patience: 2.0, ..Default::default() };
    let count = |s: &mut Sent, now: u8, seconds: f32| (0..(seconds * 100.0) as i32).filter(|_| s.again(now, 0.01)).count();
    // nobody answers: after two seconds
    let mut s = new();
    assert_eq!(count(&mut s, 0b101, 1.9), 0);
    assert!(count(&mut s, 0b101, 0.2) > 0);
    // another player turned one back: half a second after the last move
    let mut s = new();
    assert_eq!(count(&mut s, 0b001, 0.45), 0);
    assert!(count(&mut s, 0b001, 0.1) > 0);
    // it was right for a moment and is not any more
    let mut s = Sent { right: 0.3, ..new() };
    assert_eq!(count(&mut s, 0b101, 0.45), 0);
    assert!(count(&mut s, 0b101, 0.1) > 0);
}
