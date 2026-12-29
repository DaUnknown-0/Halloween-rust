//! The oxygen of Hollowmere in winter is a fire: stack the logs, strike a match, hold it to them, pump the bellows. Each hearth for itself.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const LOGS: usize = 3;
const GRATE: Vector2 = v2(-1.05, -1.35);
const FIRE: Vector2 = v2(-1.05, -0.95);
/// Where a log lies in the hearth and how it is turned.
const PILE: [(Vector2, f32); LOGS] = [(v2(-1.45, -1.2), 6.0), (v2(-0.65, -1.2), -6.0), (v2(-1.05, -0.98), 0.0)];
const HOME: [(Vector2, f32); LOGS] = [(v2(1.8, -1.3), 4.0), (v2(2.7, -1.3), -4.0), (v2(2.25, -1.0), 0.0)];
const STRIP: Vector2 = v2(2.2, 0.86);
const STRIP_HALF: Vector2 = v2(0.7, 0.15);
const MATCH: Vector2 = v2(2.2, 0.42);
/// The head of the match while it lies there.
const HEAD: Vector2 = v2(2.8, 0.42);
/// So far and so fast over the strip.
const STRIKE: [f32; 2] = [0.75, 2.6];
const BURNS: f32 = 7.0;
const BELLOWS: Vector2 = v2(1.25, -0.55);
/// A new fire, what one push of the bellows adds, and what it loses in a second.
const KINDLED: f32 = 0.15;
const PUFF: f32 = 0.22;
const DIES: f32 = 0.05;
const BOTTOM: Vector2 = v2(0.5, 0.05);
struct Log { of: Gc<SpriteRenderer>, home: Vector2, at: Vector2, lies: Option<usize>, fly: Option<(f32, Vector2)> }
#[derive(Default, PartialEq, Clone, Copy)]
enum Part { #[default] Logs, Match, Bellows }
#[derive(Default)]
pub struct Hearth {
    console: Option<i32>, part: Part, logs: Vec<Log>, drag: Option<usize>, stick: Gc<SpriteRenderer>, flame: Gc<SpriteRenderer>, shine: Paint, shines: Gc<Transform>, head: Vector2, held: bool, lit: Option<f32>, strike: Option<(f32, f32)>,
    bellows: Gc<Transform>, squeeze: f32, press: Option<f32>, ready: bool, fire: f32, flames: Vec<Gc<Transform>>, warm: Gc<SpriteRenderer>, clock: f32, hint: Option<(&'static str, f32)>, bits: Bits, says: Say, done: bool, leave: bool, #[cfg(feature = "play")] script: kit::Script,
}
/// Repaired, or somebody else has done this one.
fn over(console: i32) -> bool { sabotage::system::<LifeSuppSystemType>(SystemTypes::LifeSupp).is_some_and(|s| !s.IsActive() || s.GetConsoleComplete(console)) }
impl Hearth {
    fn say(&mut self, s: &'static str) { self.hint = Some((s, 1.3)); }
    fn placed(&self) -> usize { self.logs.iter().filter(|l| l.lies.is_some()).count() }
    fn hold(&mut self, head: Vector2, turned: f32) {
        self.head = head;
        put(self.stick.transform(), head);
        aim(self.stick.transform(), turned);
        put(self.shines.get(), head);
        put(self.flame.transform(), head + v2(0.0, 0.02));
    }
    fn smoke(&mut self, k: &Kit, p: Vector2) { let c = Color::new(0.8, 0.8, 0.8, 0.6); self.bits.add(glow(k, k.root.get(), p, 0.35, c, 15), p, 15, c, v2(roll(-0.1, 0.1), 0.6), 0.6, 0.0); }
    fn stack(&mut self, k: &Kit, i: Input) {
        if i.pressed {
            self.drag = self.logs.iter().rposition(|l| l.lies.is_none() && l.fly.is_none() && i.at.distance(l.at) < 0.5);
            if self.drag.is_none() && (i.at.distance(MATCH) < 0.5 || kit::within(i.at, BELLOWS + v2(0.0, 0.35), v2(0.9, 0.45))) { self.say("STACK THE LOGS FIRST"); }
            if let Some(n) = self.drag { layer(self.logs[n].of.get(), 11); }
        }
        let Some(n) = self.drag else { return };
        let placed = self.placed();
        let l = &mut self.logs[n];
        l.at = i.at;
        put(l.of.transform(), i.at);
        if i.down { return; }
        self.drag = None;
        l.fly = Some((0.0, i.at));
        layer(l.of.get(), 4 + (placed == 2) as i32);
        if !kit::within(i.at, GRATE + v2(0.0, 0.4), v2(1.3, 0.8)) { return; }
        l.lies = Some(placed);
        aim(l.of.transform(), PILE[placed].1);
        let ash = Color::new(0.55, 0.52, 0.5, 0.9);
        for _ in 0..4 { let p = PILE[placed].0 + v2(roll(-0.3, 0.3), -0.1); self.bits.add(spark(k, p, 0.05, ash, 9), p, 9, ash, v2(roll(-0.4, 0.4), roll(0.3, 0.8)), 0.5, 0.0); }
        if placed + 1 == LOGS { self.part = Part::Match; }
    }
    fn strike(&mut self, k: &Kit, i: Input) {
        if i.pressed && (i.at.distance(self.head) < 0.6 || (self.lit.is_none() && i.at.distance(MATCH) < 0.5)) { (self.held, self.strike) = (true, None); }
        if let Some(t) = &mut self.lit {
            *t += i.dt;
            if *t > BURNS {
                (self.lit, self.held) = (None, false);
                grow(self.flame.transform(), 0.0);
                self.shine.set(Color::CLEAR);
                self.hold(HEAD, 0.0);
                return self.say("THE MATCH BURNT OUT");
            }
            let f = 1.0 + 0.15 * (self.clock * 31.0).sin();
            stretch(self.flame.transform(), f, f * (1.0 + 0.1 * (self.clock * 23.0).sin()));
        }
        if !self.held { return; }
        self.hold(i.at, if self.lit.is_some() { 70.0 } else { 10.0 });
        if self.lit.is_none() {
            let inside = kit::within(i.at, STRIP, STRIP_HALF + v2(0.05, 0.1));
            if inside && self.strike.is_none() { self.strike = Some((i.at.x, 0.0)); }
            if let Some((from, t)) = &mut self.strike {
                *t += i.dt;
                let (way, t) = ((i.at.x - *from).abs(), *t);
                if way >= STRIKE[0] {
                    self.strike = None;
                    if way / t.max(0.01) >= STRIKE[1] {
                        self.lit = Some(0.0);
                        self.shine.set(Color::new(1.0, 0.7, 0.3, 0.55));
                        let c = Color::rgb(1.0, 0.8, 0.3);
                        for _ in 0..6 { self.bits.add(spark(k, i.at, 0.05, c, 15), i.at, 15, c, v2(roll(-1.2, 1.2), roll(0.2, 1.4)), 0.35, 0.0); }
                    } else { self.smoke(k, i.at); self.say("STRIKE FASTER"); }
                } else if !inside { self.strike = None; if way > 0.2 { self.smoke(k, i.at); } }
            }
        }
        if i.down { return; }
        self.held = false;
        if self.lit.is_none() { return self.hold(HEAD, 0.0); }
        if !kit::within(i.at, FIRE + v2(0.0, 0.1), v2(1.2, 0.75)) { return self.say("HOLD IT TO THE LOGS"); }
        (self.fire, self.part) = (KINDLED, Part::Bellows);
        hide(self.stick.get());
        hide(self.flame.get());
        self.shine.set(Color::CLEAR);
    }
    fn pump(&mut self, k: &Kit, i: Input) {
        if i.pressed && kit::within(i.at, BELLOWS + v2(0.0, 0.35), v2(1.0, 0.55)) { self.press = Some(i.at.y); }
        if !i.down { self.press = None; }
        let before = self.squeeze;
        self.squeeze = match self.press { Some(y) => ((y - i.at.y) / 0.45).clamp(0.0, 1.0), None => towards(before, 0.0, i.dt * 5.0) };
        if self.squeeze != before { stretch(self.bellows.get(), 1.0 + 0.04 * self.squeeze, 1.0 - 0.45 * self.squeeze); }
        self.ready |= self.squeeze <= 0.25;
        if self.ready && self.squeeze >= 0.8 {
            self.ready = false;
            self.fire = (self.fire + PUFF).min(1.0);
            let (p, c) = (v2(0.35, -0.7), Color::WHITE.alpha(0.5));
            for _ in 0..3 { self.bits.add(glow(k, k.root.get(), p, 0.3, c, 9), p, 9, c, v2(roll(-2.5, -1.9), roll(-0.2, 0.4)), 0.4, 0.0); }
            if self.fire >= 1.0 {
                self.done = true;
                self.says.told(k, "THE FIRE ROARS");
                if let Some(c) = self.console { sabotage::update(SystemTypes::LifeSupp, ADD_USER | c as u8 & CONSOLE_MASK); }
                return;
            }
        }
        self.fire = (self.fire - DIES * i.dt).max(KINDLED);
    }
    fn burn(&mut self, k: &Kit, dt: f32) {
        let (t, fire) = (self.clock, self.fire);
        for (i, f) in self.flames.iter().enumerate() {
            let n = i as f32;
            let high = if i == 1 { fire } else { ((fire - 0.3) / 0.7).max(0.0) };
            let s = if high <= 0.0 { 0.0 } else { (0.45 + 1.15 * high) * (1.0 + 0.1 * (t * (17.0 + n * 5.0) + n).sin()) };
            stretch(f.get(), s * (0.9 + 0.1 * (t * 13.0 + n).sin()), s);
        }
        self.warm.set_color(Color::new(1.0, 0.55, 0.15, fire * (0.55 + 0.05 * (t * 9.0).sin())));
        if fire > 0.5 && Random::value() < dt * 8.0 * fire {
            let (p, c) = (FIRE + v2(roll(-0.5, 0.5), 0.4), Color::rgb(1.0, 0.75, 0.3));
            self.bits.add(spark(k, p, 0.04, c, 8), p, 8, c, v2(roll(-0.2, 0.2), roll(0.6, 1.2)), 0.7, 0.0);
        }
    }
}
impl Mechanic for Hearth {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.console = k.console;
        self.ready = true;
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_hearth_fireplace.png", v2(-1.05, -0.05), 1);
        self.warm = Gc::new(glow(k, root, FIRE + v2(0.0, 0.3), 3.2, Color::CLEAR, 2));
        k.sprite(root, "task_hearth_grate.png", GRATE, 3);
        k.sprite(root, "task_hearth_basket.png", v2(2.25, -1.45), 3);
        let flame = |p: Vector2, order: i32| { let r = k.sprite_at(root, "task_hearth_flame.png", 100.0, p, order, BOTTOM); grow(r.transform(), 0.0); r };
        self.flames = (0..3).map(|i| Gc::new(flame(FIRE + v2((i as f32 - 1.0) * 0.42, 0.0), 6).transform())).collect();
        self.logs = HOME.iter().enumerate().map(|(i, (p, turned))| {
            let r = k.sprite(root, "task_hearth_log.png", *p, 4 + (i == 2) as i32);
            aim(r.transform(), *turned);
            Log { of: Gc::new(r), home: *p, at: *p, lies: None, fly: None }
        }).collect();
        k.sprite(root, "task_hearth_matchbox.png", v2(2.2, 1.25), 3);
        k.sprite(root, "task_hearth_strip.png", STRIP, 4);
        self.bellows = Gc::new(k.sprite_at(root, "task_hearth_bellows.png", 100.0, BELLOWS, 5, v2(0.5, 0.1)).transform());
        self.stick = Gc::new(k.sprite_at(root, "task_hearth_match.png", 100.0, MATCH, 12, v2(0.97, 0.5)));
        let shine = glow(k, root, MATCH, 0.6, Color::CLEAR, 13);
        self.shine = Paint::new(shine);
        self.shines = Gc::new(shine.transform());
        self.flame = Gc::new(flame(MATCH, 14));
        self.hold(HEAD, 0.0);
        self.says = words(k, 2.12, 2.2, "STACK THE LOGS");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt, 1.2);
        if self.part == Part::Bellows { self.burn(k, i.dt); }
        if self.done || self.leave { return; }
        if self.console.is_some_and(over) { self.leave = true; return; }
        for l in &mut self.logs {
            let Some((t, from)) = &mut l.fly else { continue };
            *t = (*t + i.dt / 0.16).min(1.0);
            l.at = Vector2::lerp(*from, l.lies.map_or(l.home, |n| PILE[n].0), ease(*t));
            put(l.of.transform(), l.at);
            if *t >= 1.0 { l.fly = None; }
        }
        if let Some((_, left)) = &mut self.hint { *left -= i.dt; if *left <= 0.0 { self.hint = None; } }
        match self.part { Part::Logs => self.stack(k, i), Part::Match => self.strike(k, i), Part::Bellows => self.pump(k, i) }
        if self.done { return; }
        let normal = match self.part { Part::Logs => "STACK THE LOGS", Part::Match if self.lit.is_some() => "LIGHT THE LOGS", Part::Match => "STRIKE THE MATCH", Part::Bellows => "PUMP THE BELLOWS" };
        self.says.told(k, self.hint.map_or(normal, |h| h.0));
    }
    fn progress(&self) -> f32 {
        match self.part { _ if self.done => 1.0, Part::Logs => self.placed() as f32 / LOGS as f32 * 0.3, Part::Match => if self.lit.is_some() { 0.42 } else { 0.32 }, Part::Bellows => 0.5 + part(self.fire, KINDLED, 1.0) * 0.5 }
    }
    fn done(&self) -> bool { self.done }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let s = &mut self.script;
            for (n, l) in self.logs.iter().enumerate().filter(|l| l.1.lies.is_none()) { s.drag(l.home, GRATE + v2(0.1 * (n as f32 - 1.0), 0.3), 0.28); }
            if self.part != Part::Bellows {
                let (side, goal) = (v2(STRIP.x + STRIP_HALF.x + 0.3, MATCH.y), FIRE + v2(0.0, 0.1));
                let (a, b) = (v2(side.x, STRIP.y), STRIP - v2(STRIP_HALF.x - 0.05, 0.0));
                let grab = MATCH + v2(0.3, 0.0);
                s.wait(grab, 0.25).part(grab, grab, 0.06, true).part(grab, side, 0.15, true).part(side, a, 0.12, true).part(a, b, 0.18, true).part(b, goal, 0.45, true).part(goal, goal, 0.08, true).wait(goal, 0.15);
            }
            let (up, down) = (v2(1.35, -0.05), v2(1.35, -0.65));
            for _ in 0..6 { s.wait(up, 0.08).part(up, up, 0.05, true).part(up, down, 0.16, true).part(down, up, 0.1, false); }
        }
        self.script.next(dt)
    }
}
#[test]
fn six_pushes_are_enough() {
    let mut f = KINDLED;
    let mut n = 0;
    while f < 1.0 { f = (f + PUFF).min(1.0); n += 1; if f < 1.0 { f = (f - DIES * 0.6).max(KINDLED); } }
    assert!(n <= 6, "{n}");
}
