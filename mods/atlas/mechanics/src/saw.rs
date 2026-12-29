//! A tree lies across the path: saw to and fro.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

/// So far the saw has to go.
const NEED: f32 = 9.0;
const TOP: Vector2 = v2(0.4, 0.1);
#[derive(Default)]
pub struct Saw { saw: Gc<Transform>, cut: Gc<Transform>, way: f32, last: Option<f32>, #[cfg(feature = "play")] clock: f32 }
impl Mechanic for Saw {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        grow(k.sprite(root, "task_fallen_tree.png", v2(-0.2, -0.7), 1).transform(), 1.5);
        self.cut = Gc::new(k.rect(root, v2(0.4, -0.55), v2(0.08, 0.01), Color::rgb(0.2, 0.12, 0.06), 2).transform());
        self.saw = Gc::new(k.sprite_at(root, "task_saw.png", 100.0, TOP, 4, v2(0.35, 0.4)).transform());
        k.text(root, v2(0.0, 2.1), "SAW THROUGH THE TRUNK", 2.2, Color::WHITE, 5);
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if !i.down || self.done() { self.last = None; return; }
        if i.pressed && i.at.distance(at(self.saw.get())) < 1.6 { self.last = Some(i.at.x); }
        let Some(x) = &mut self.last else { return };
        self.way += (i.at.x - core::mem::replace(x, i.at.x)).abs();
        let deep = self.progress().min(1.0) * 0.55;
        put(self.saw.get(), v2(i.at.x.clamp(-1.4, 2.2), TOP.y - deep));
        let h = (deep * 0.9).max(0.01);
        self.cut.set_localScale(v3(0.08 / 0.16, h / 0.16, 1.0));
        put(self.cut.get(), v2(0.4, -0.2 - h / 2.0));
    }
    fn progress(&self) -> f32 { self.way / NEED }
    fn done(&self) -> bool { self.way >= NEED }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) { self.clock += dt; (TOP + v2((self.clock * 9.0).sin() * 1.3, 0.0), self.clock > 0.1) }
}
