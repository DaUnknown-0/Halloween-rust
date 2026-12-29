//! The radio of our maps: turn two knobs until the camera shows a picture, or the dish finds the signal.
use crate::tools::*;
use atlas_base::{kit::Rotary, prelude::*};
use games::Input;

const KNOBS: [Vector2; 2] = [v2(2.55, 1.0), v2(2.55, -1.2)];
const DISH: Vector2 = v2(-1.0, 0.1);
const SCREEN: Vector2 = v2(-1.1, 0.15);
struct Knob { of: Gc<Transform>, turn: Rotary, angle: f32, off: f32 }
#[derive(Default)]
pub struct Tune { forest: bool, l: Vec<Knob>, view: Gc<Transform>, noise: Gc<SpriteRenderer>, bars: Say, clock: f32, still: f32, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Tune { pub fn new(forest: bool) -> Self { Tune { forest, ..Default::default() } } }
impl Mechanic for Tune {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, if self.forest { "task_wald_panel.png" } else { "task_steel_panel.png" }, Vector2::ZERO, 0);
        if self.forest {
            k.rect(root, DISH, v2(4.2, 3.6), Color::rgb(0.1, 0.14, 0.24), 1);
            self.view = Gc::new(k.sprite(root, "task_dish.png", DISH, 2).transform());
            self.bars = Say::new(k.text(root, v2(-1.0, -1.7), "", 2.6, Color::rgb(0.5, 1.0, 0.6), 3));
        } else {
            self.view = Gc::new(k.sprite(root, "task_gallery.png", SCREEN, 1).transform());
            self.view.set_localScale(v3(0.52, 0.5, 1.0));
            self.noise = Gc::new(k.sprite(root, "task_static.png", SCREEN, 2));
            k.sprite(root, "task_monitor.png", SCREEN - v2(0.0, 0.1), 3);
        }
        for (at, label) in KNOBS.into_iter().zip(if self.forest { ["AZIMUTH", "FREQ"] } else { ["H-HOLD", "V-HOLD"] }) {
            let t = k.sprite(root, "task_focus_ring.png", at, 3).transform();
            grow(t, 0.55);
            k.text(root, at + v2(0.0, 0.02), label, 1.3, Color::WHITE, 4);
            self.l.push(Knob { of: Gc::new(t), turn: Rotary::new(at, 0.2, 0.75), angle: 0.0, off: sign() * roll(0.45, 0.9) });
        }
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.done { return; }
        if sabotage::system::<HudOverrideSystemType>(SystemTypes::Comms).is_some_and(|s| !s.IsActive()) { self.done = true; return; }
        self.clock += i.dt;
        for n in &mut self.l {
            n.turn.tick(i);
            if n.turn.delta == 0.0 { continue; }
            n.off += n.turn.delta / 360.0;
            n.angle += n.turn.delta;
            aim(n.of.get(), n.angle);
        }
        let (a, b, clear) = (self.l[0].off, self.l[1].off, self.progress());
        if self.forest {
            aim(self.view.get(), a * 60.0);
            let bars = (clear * 5.0).round() as usize;
            self.bars.number(bars as i64, || format!("{} {}{}", k.t("SIGNAL"), "|".repeat(bars), ".".repeat(5 - bars)));
        } else {
            self.noise.set_color(Color::WHITE.alpha((1.05 - clear).clamp(0.0, 1.0) * 0.95));
            put(self.noise.transform(), SCREEN + v2(roll(-0.02, 0.02), roll(-0.05, 0.05)));
            put(self.view.get(), SCREEN + v2(a * 0.4, (self.clock * b * 2.0).rem_euclid(0.6) - 0.3 * b.signum() * (b.abs() * 3.0).min(1.0)));
        }
        self.still = if a.abs() < 0.06 && b.abs() < 0.06 { self.still + i.dt } else { 0.0 };
        if self.still > 0.6 { sabotage::update(SystemTypes::Comms, 0); self.done = true; }
    }
    fn progress(&self) -> f32 { (1.0 - self.l.iter().map(|n| n.off.abs()).sum::<f32>() / 2.0).max(0.0) }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for n in 0..2 { self.script.arc(KNOBS[n], 0.5, 0.0, -self.l[n].off * 360.0, 0.7); } self.script.wait(Vector2::ZERO, 1.0); }
        self.script.next(dt)
    }
}
