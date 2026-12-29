//! Hold the button: a can up to the red line and not over it, or a tank until it is full. Refuelling alternates between both.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

/// Between these the can is right.
const LINE: (f32, f32) = (0.75, 0.9);
const BUTTON: Vector2 = v2(2.6, -1.5);
/// Without a picture: how full, and what became of it.
#[derive(Default)]
struct Level { pour: bool, now: f32, holding: bool, done: bool }
impl Level {
    /// What to say when it went wrong.
    fn tick(&mut self, dt: f32, hold: bool) -> Option<&'static str> {
        if self.done { return None; }
        let let_go = core::mem::replace(&mut self.holding, hold) && !hold;
        if hold { self.now += if self.pour { 0.3 } else { 0.36 } * dt; }
        if self.pour { if self.now >= 1.0 { (self.now, self.done) = (1.0, true); } return None; }
        let wrong = if self.now > 1.0 { "OVERFLOW" } else if let_go && self.now > LINE.1 { "TOO MUCH" } else { self.done = let_go && self.now >= LINE.0; return None };
        self.now = 0.0;
        Some(wrong)
    }
}
pub struct Fill { forest: bool, l: Level, fill: Gc<SpriteRenderer>, stream: Gc<SpriteRenderer>, color: Color, foot: Vector2, high: f32, red: f32, shown: (f32, f32), says: Say, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Fill {
    pub fn new(pour: bool, forest: bool) -> Self { Fill { forest, l: Level { pour, ..Level::default() }, fill: Gc::default(), stream: Gc::default(), color: Color::WHITE, foot: Vector2::ZERO, high: 0.0, red: 0.0, shown: (-1.0, 0.0), says: Say::default(), errors: 0, #[cfg(feature = "play")] script: Default::default() } }
    fn show(&mut self) {
        if core::mem::replace(&mut self.shown, (self.l.now, self.red)) == (self.l.now, self.red) { return; }
        let h = (self.l.now * self.high).max(0.01);
        let t = self.fill.transform();
        t.set_localScale(v3(0.8 / 0.16, h / 0.16, 1.0));
        put(t, self.foot + v2(0.0, h / 2.0));
        self.fill.set_color(self.color.alpha(1.0 - self.red * 0.6));
    }
}
impl Mechanic for Fill {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, if self.forest { "task_wald_panel.png" } else { "task_steel_panel.png" }, Vector2::ZERO, 0);
        self.color = if self.forest { Color::rgb(0.85, 0.65, 0.15) } else { Color::rgb(0.35, 0.6, 0.95) };
        let (stream, size, order);
        if self.l.pour {
            let glass = v2(1.1, -0.1);
            k.sprite(root, "task_boiler.png", v2(-1.2, -0.3), 1);
            k.sprite(root, "task_sightglass.png", glass, 2);
            (self.foot, self.high) = (glass - v2(0.0, 1.7), 3.4);
            k.rect(root, self.foot + v2(0.0, self.high), v2(1.0, 0.05), Color::rgb(0.3, 0.85, 0.4), 3);
            (stream, size, order) = (v2(-1.2, 1.8), v2(0.14, 0.7), 2);
        } else {
            let can = v2(-0.1, -0.75);
            k.sprite(root, "task_tap.png", v2(-0.5, 1.55), 2);
            k.sprite(root, "task_can.png", can, 2);
            (self.foot, self.high) = (can - v2(0.0, 0.9), 1.4);
            k.rect(root, self.foot + v2(0.0, self.high * (LINE.0 + LINE.1) / 2.0), v2(1.0, 0.04), Color::rgb(0.9, 0.2, 0.2), 3);
            (stream, size, order) = (v2(-0.1, 0.55), v2(0.12, 1.2), 1);
        }
        self.fill = Gc::new(k.rect(root, self.foot, v2(0.8, 0.01), self.color, 1));
        self.stream = Gc::new(k.rect(root, stream, size, self.color, order));
        self.stream.set_enabled(false);
        k.sprite(root, "task_button.png", BUTTON, 2);
        k.text(root, BUTTON + v2(0.0, 0.75), "HOLD", 2.0, Color::WHITE, 3);
        self.says = Say::new(k.text(root, v2(0.0, 2.1), "", 2.4, Color::WHITE, 3));
        self.show();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.red = (self.red - i.dt * 2.0).max(0.0);
        let (before, hold) = (self.l.holding, !self.l.done && i.down && i.at.distance(BUTTON) < 0.55);
        if let Some(s) = self.l.tick(i.dt, hold) { self.red = 1.0; self.errors += 1; self.says.words(s); }
        if self.l.done { self.says.words(""); }
        if hold != before { self.stream.set_enabled(hold); }
        self.show();
    }
    fn progress(&self) -> f32 { self.l.now }
    fn done(&self) -> bool { self.l.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { self.script.hold(BUTTON, if self.l.pour { 3.6 } else { ((LINE.0 + LINE.1) / 2.0 - self.l.now).max(0.02) / 0.36 }).wait(BUTTON, 0.4); }
        self.script.next(dt)
    }
}
#[test]
fn up_to_the_line() {
    let hold = |pour: bool, t: f32| { let mut l = Level { pour, ..Level::default() }; let mut said = None; for _ in 0..(t * 100.0) as i32 { said = said.or(l.tick(0.01, true)); } said = said.or(l.tick(0.01, false)); (l.done, said) };
    assert_eq!(hold(false, 2.3), (true, None));
    assert_eq!(hold(false, 1.5), (false, None));
    assert_eq!(hold(false, 2.6), (false, Some("TOO MUCH")));
    assert_eq!(hold(false, 2.9), (false, Some("OVERFLOW")));
    assert_eq!(hold(true, 3.5), (true, None));
    assert_eq!(hold(true, 3.2), (false, None));
}
