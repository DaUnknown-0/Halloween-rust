//! Four things, and one holds the tool on each: watering beds, roasting marshmallows, feeding birds. A map brings its own pictures, or there are plain dots.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const NEED: f32 = 1.2;
const REACH: f32 = 0.75;
fn spot(i: usize) -> Vector2 { v2(-2.4 + i as f32 * 1.6, 0.55) }
#[derive(Default)]
pub struct HoldTargets { l: Vec<Gc<SpriteRenderer>>, held: [f32; 4], size: f32, plain: bool, colors: (Color, Color), tool: Gc<SpriteRenderer>, says: Say, clock: f32, last: Option<usize>, #[cfg(feature = "play")] script: kit::Script }
impl HoldTargets { fn full(&self) -> usize { self.held.iter().filter(|h| **h >= NEED).count() } }
impl Mechanic for HoldTargets {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        if k.has("task_hold_bg.png") { k.sprite(root, "task_hold_bg.png", Vector2::ZERO, 1); }
        if k.has("task_hold_center.png") { k.sprite(root, "task_hold_center.png", v2(0.0, -1.35), 2); }
        self.plain = !k.has("task_hold_off.png") || !k.has("task_hold_on.png");
        self.colors = if !self.plain { (Color::rgb(0.8, 0.8, 0.8), Color::WHITE) } else { match k.kind {
            "roast" => (Color::rgb(0.96, 0.94, 0.88), Color::rgb(0.86, 0.56, 0.22)),
            "feed" => (Color::rgb(0.42, 0.55, 0.68), Color::rgb(1.0, 0.62, 0.25)),
            _ => (Color::rgb(0.55, 0.42, 0.3), Color::rgb(0.38, 0.78, 0.42)),
        } };
        self.size = if self.plain { 0.9 } else { 1.0 };
        for p in (0..4).map(spot) {
            let r = if self.plain { k.symbol(root, p, 2, 1.0, Color::new(0.08, 0.07, 0.07, 0.85), 2); k.symbol(root, p, 2, self.size, self.colors.0, 3) } else { k.sprite(root, "task_hold_off.png", p, 3) };
            r.set_color(self.colors.0);
            self.l.push(Gc::new(r));
        }
        if k.has("task_hold_tool.png") { self.tool = Gc::new(k.sprite_at(root, "task_hold_tool.png", 100.0, Vector2::ZERO, 8, v2(0.15, 0.2))); self.tool.set_enabled(false); }
        self.says = Say::new(k.text(root, v2(0.0, 2.25), "", 2.2, Color::WHITE, 9));
        self.says.number(0, || format!("{}  0/4", k.t("HOLD ON EACH ONE")));
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.done() { return; }
        self.clock += i.dt;
        let over = (0..4).find(|n| self.held[*n] < NEED && i.at.distance(spot(*n)) < REACH).filter(|_| i.down);
        if self.tool.alive() {
            self.tool.set_enabled(i.down);
            put(self.tool.transform(), i.at);
            aim(self.tool.transform(), if over.is_some() { (self.clock * 9.0).sin() * 6.0 } else { 0.0 });
        }
        if let Some(o) = core::mem::replace(&mut self.last, over).filter(|o| Some(*o) != over && self.held[*o] < NEED) { grow(self.l[o].transform(), self.size); }
        let Some(n) = over else { return };
        self.held[n] += i.dt;
        let r = self.l[n].get();
        if self.held[n] < NEED {
            grow(r.transform(), self.size * (1.0 + 0.05 * (self.clock * 18.0).sin()));
            return r.set_color(Color::lerp(self.colors.0, self.colors.1, self.held[n] / NEED * if self.plain { 0.6 } else { 1.0 }));
        }
        if !self.plain { r.set_sprite(k.picture("task_hold_on.png")); }
        r.set_color(self.colors.1);
        grow(r.transform(), self.size * 1.08);
        let full = self.full();
        if full < 4 { return self.says.number(full as i64, || format!("{}  {full}/4", k.t("HOLD ON EACH ONE"))); }
        self.says.told(k, "DONE");
        if self.tool.alive() { self.tool.set_enabled(false); }
    }
    fn progress(&self) -> f32 { self.full() as f32 / 4.0 }
    fn done(&self) -> bool { self.full() == 4 }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for n in (0..4).filter(|n| self.held[*n] < NEED) { self.script.hold(spot(n), NEED + 0.25 - self.held[n]); } }
        self.script.next(dt)
    }
}
