//! The oxygen of our maps, each station for itself: type the code of the card, or set four valves as on the plan.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

/// The number the sabotage gave this player.
fn number() -> Option<i32> { now::me()?.myTasks().iter().filter(|t| t.alive()).find_map(|t| t.cast::<NoOxyTask>().some()).map(|t| t.targetNumber()) }
/// Repaired, or somebody else has done this station.
fn over(console: i32) -> bool { sabotage::system::<LifeSuppSystemType>(SystemTypes::LifeSupp).is_some_and(|s| !s.IsActive() || s.GetConsoleComplete(console)) }
fn repaired(console: i32) { sabotage::update(SystemTypes::LifeSupp, ADD_USER | console as u8 & CONSOLE_MASK); }
fn code(n: i32) -> String { format!("{:05}", n.unsigned_abs() % 100_000) }
/// Which of the four valves have to be open; never none.
fn plan(n: i32, console: i32) -> u32 { match ((n >> (console * 4 & 31)) ^ (n >> 9)) & 15 { 0 => 9, w => w as u32 } }

#[derive(Default)]
pub struct Keypad { console: i32, code: String, typed: String, keys: Vec<(Vector2, char)>, shown: Say, red: Red, errors: u32, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for Keypad {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.console = k.console.unwrap_or(0);
        self.code = code(number().unwrap_or_else(|| 10_000 + pick(89_999) as i32));
        let ink = Color::rgb(0.15, 0.15, 0.2);
        k.sprite(root, "task_steel_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_card.png", v2(-2.3, 0.9), 1);
        k.text(root, v2(-2.3, 1.35), "SENSOR RESET", 1.6, Color::rgb(0.3, 0.3, 0.35), 2);
        k.text(root, v2(-2.3, 0.75), &self.code, 3.6, ink, 2);
        self.red = Red::new(k.sprite(root, "task_display.png", v2(1.0, 1.75), 1), Color::rgb(1.0, 0.5, 0.5));
        self.shown = Say::new(k.text(root, v2(1.0, 1.72), "_____", 3.4, Color::rgb(0.5, 1.0, 0.6), 2));
        let mut l = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
        shuffle(&mut l, &mut pick);
        for (i, c) in l.into_iter().enumerate() {
            let at = v2(-0.5 + (i % 5) as f32 * 0.8, 0.55 - (i / 5) as f32 * 0.9);
            grow(k.sprite(root, "task_key.png", at, 2).transform(), 0.7);
            k.text(root, at, &c.to_string(), 3.0, ink, 3);
            self.keys.push((at, c));
        }
        k.text(root, v2(1.0, -1.55), "CLIMATE CONTROL", 1.8, Color::WHITE, 2);
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.red.tick(i.dt);
        if self.done { return; }
        if over(self.console) { self.done = true; return; }
        let Some((_, c)) = self.keys.iter().find(|b| i.pressed && kit::within(i.at, b.0, v2(0.36, 0.36))) else { return };
        self.typed.push(*c);
        if self.typed == self.code { repaired(self.console); self.done = true; } else if self.typed.len() >= 5 { self.typed.clear(); self.red.hit(); self.errors += 1; }
        self.shown.number((self.typed.len() + self.errors as usize * 8) as i64, || format!("{:_<5}", self.typed));
    }
    fn progress(&self) -> f32 { self.typed.len() as f32 / 5.0 }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for c in self.code.chars().skip(self.typed.len()) { if let Some(b) = self.keys.iter().find(|b| b.1 == c) { self.script.tap(b.0); } } }
        self.script.next(dt)
    }
}

struct Valve { at: Vector2, of: Gc<SpriteRenderer>, angle: f32 }
#[derive(Default)]
pub struct ValvePlan { console: i32, want: u32, have: u32, l: Vec<Valve>, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl ValvePlan {
    fn open(&self, i: usize) -> bool { self.have >> i & 1 == 1 }
    fn paint(&self) { for (i, v) in self.l.iter().enumerate() { v.of.set_color(if self.open(i) { Color::rgb(0.7, 1.0, 0.7) } else { Color::WHITE }); } }
}
impl Mechanic for ValvePlan {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.console = k.console.unwrap_or(0);
        self.want = plan(number().unwrap_or_else(|| 1 + pick(99_998) as i32), self.console);
        self.have = (self.want + 1 + pick(15) as u32) % 16;
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        grow(k.sprite(root, "task_pipes.png", v2(0.4, -0.3), 1).transform(), 0.85);
        grow(k.sprite(root, "task_card.png", v2(-2.55, 1.35), 2).transform(), 0.8);
        k.text(root, v2(-2.55, 1.85), "PLAN", 1.6, Color::rgb(0.3, 0.3, 0.35), 3);
        for i in 0..4 {
            k.rect(root, v2(-3.1 + i as f32 * 0.37, 1.3), v2(0.28, 0.28), if self.want >> i & 1 == 1 { Color::rgb(0.35, 0.85, 0.45) } else { Color::rgb(0.85, 0.3, 0.3) }, 3);
            let at = v2(-1.1 + i as f32 * 1.4, if i % 2 == 0 { 0.45 } else { -1.05 });
            let of = k.sprite(root, "task_valve.png", at, 2);
            grow(of.transform(), 0.7);
            self.l.push(Valve { at, of: Gc::new(of), angle: 0.0 });
        }
        self.paint();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        for n in 0..4 {
            let to = if self.open(n) { 90.0 } else { 0.0 };
            let v = &mut self.l[n];
            if v.angle != to { v.angle = towards(v.angle, to, 500.0 * i.dt); aim(v.of.transform(), v.angle); }
        }
        if self.done { return; }
        if over(self.console) { self.done = true; return; }
        let Some(n) = self.l.iter().position(|v| i.pressed && i.at.distance(v.at) < 0.55) else { return };
        self.have ^= 1 << n;
        self.paint();
        if self.have == self.want { repaired(self.console); self.done = true; }
    }
    fn progress(&self) -> f32 { if self.l.is_empty() { 0.0 } else { (4 - (self.have ^ self.want).count_ones()) as f32 / 4.0 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for n in 0..4 { if (self.have ^ self.want) >> n & 1 == 1 { self.script.tap(self.l[n].at); } } }
        self.script.next(dt)
    }
}
#[test]
fn numbers_of_the_sabotage() {
    assert_eq!((code(7), code(-123_456), code(99_999), code(i32::MIN)), ("00007".into(), "23456".into(), "99999".into(), "83648".into()));
    assert_eq!((plan(0, 0), plan(0x25, 0), plan(0x25, 1)), (9, 5, 2));
    assert_eq!(plan(0x25 | 1 << 9, 0), 4);
    for c in 0..2 { for n in 0..5000 { assert!((1..16).contains(&plan(n, c))); } }
}
