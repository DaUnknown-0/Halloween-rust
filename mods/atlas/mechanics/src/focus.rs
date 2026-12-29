//! Two pictures that have to lie on each other: the stars of the planetarium with a coarse and a fine ring, a deer in the binoculars that one finds first.
use crate::tools::*;
use atlas_base::{kit::Rotary, prelude::*};
use games::Input;

/// Seconds it has to stay sharp.
const STAY: f32 = 0.35;
struct Ring { of: Gc<Transform>, turn: Rotary, angle: f32 }
impl Ring {
    fn new(k: &Kit, p: Vector2, size: f32, order: i32, inner: f32, outer: f32) -> Ring {
        let t = k.sprite(k.root.get(), "task_focus_ring.png", p, order).transform();
        grow(t, size);
        Ring { of: Gc::new(t), turn: Rotary::new(p, inner, outer), angle: 0.0 }
    }
    fn tick(&mut self, i: Input, locked: bool) -> f32 {
        self.turn.tick(i);
        if locked || self.turn.delta == 0.0 { return 0.0; }
        self.angle += self.turn.delta;
        aim(self.of.get(), self.angle);
        self.turn.delta
    }
}
fn ghost(r: SpriteRenderer, p: Vector2, error: f32, strength: f32) { put(r.transform(), p); r.set_color(Color::WHITE.alpha((error.abs() * 3.0).min(1.0) * strength)); }

const SKY: Vector2 = v2(-1.1, -0.05);
const COARSE: Vector2 = v2(2.0, 0.95);
const FINE: Vector2 = v2(2.0, -1.2);
#[derive(Default)]
pub struct Projector { rings: Vec<Ring>, ghost: Gc<SpriteRenderer>, error: f32, still: f32, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for Projector {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_steel_panel.png", Vector2::ZERO, 0);
        let sky = |order| { let r = k.sprite(root, "task_sky.png", SKY, order); grow(r.transform(), 1.05); r };
        sky(1);
        self.ghost = Gc::new(sky(2));
        self.rings = vec![Ring::new(k, COARSE, 0.72, 2, 0.45, 0.95), Ring::new(k, FINE, 0.5, 2, 0.25, 0.7)];
        k.text(root, COARSE + v2(0.0, 0.02), "COARSE", 1.6, Color::WHITE, 3);
        k.text(root, FINE + v2(0.0, 0.02), "FINE", 1.4, Color::WHITE, 3);
        self.error = sign() * roll(0.55, 1.0);
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.error += self.rings[0].tick(i, self.done) / 360.0 + self.rings[1].tick(i, self.done) / 1440.0;
        ghost(self.ghost.get(), SKY + v2(0.55, 0.2) * self.error, self.error, 0.55);
        if self.done { return; }
        self.still = if self.error.abs() < 0.04 { self.still + i.dt } else { 0.0 };
        self.done = self.still > STAY;
    }
    fn progress(&self) -> f32 { (1.0 - self.error.abs()).max(0.0) }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { let e = -self.error; self.script.arc(COARSE, 0.7, 0.0, e * 360.0 * 0.95, 1.0).arc(FINE, 0.48, 0.0, e * 0.05 * 1440.0, 0.6).wait(FINE, 0.6); }
        self.script.next(dt)
    }
}

const RING: Vector2 = v2(2.75, -1.85);
/// The picture is so much wider than the window, to each side.
const WIDE: f32 = 6.2;
#[derive(Default)]
pub struct Binoculars { view: Gc<Transform>, ghost: Gc<SpriteRenderer>, ring: Vec<Ring>, off: f32, deer: f32, error: f32, still: f32, drag: Option<f32>, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Binoculars { fn found(&self) -> bool { (self.off + self.deer).abs() < 0.35 } }
impl Mechanic for Binoculars {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        let view = k.sprite(root, "task_panorama.png", Vector2::ZERO, 1).gameObject();
        self.view = Gc::new(view.transform());
        let d = roll(-5.5, 5.5);
        self.deer = d.signum() * d.abs().max(2.0);
        k.sprite(view, "task_deer.png", v2(self.deer, -0.4), 2);
        self.ghost = Gc::new(k.sprite(view, "task_deer.png", v2(self.deer, -0.4), 3));
        k.sprite(root, "task_binoc_overlay.png", Vector2::ZERO, 8);
        self.ring = vec![Ring::new(k, RING, 0.5, 9, 0.2, 0.7)];
        self.error = sign() * roll(0.5, 0.9);
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.error += self.ring[0].tick(i, self.done) / 360.0;
        if !self.done && !self.ring[0].turn.held {
            if i.pressed && i.at.distance(RING) > 0.8 { self.drag = Some(i.at.x); }
            if !i.down { self.drag = None; }
            if let Some(x) = &mut self.drag {
                self.off = (self.off + i.at.x - core::mem::replace(x, i.at.x)).clamp(-WIDE, WIDE);
                put(self.view.get(), v2(self.off, 0.0));
            }
        }
        ghost(self.ghost.get(), v2(self.deer, -0.4) + v2(0.35, 0.1) * self.error, self.error, 0.6);
        if self.done { return; }
        self.still = if self.found() && self.error.abs() < 0.05 { self.still + i.dt } else { 0.0 };
        self.done = self.still > STAY;
    }
    fn progress(&self) -> f32 { if self.found() { 0.5 + 0.5 * (1.0 - self.error.abs()).max(0.0) } else { 0.0 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let mut way = -self.deer - self.off;
            while way.abs() > 0.05 { let s = way.clamp(-2.5, 2.5); self.script.drag(v2(-s / 2.0, 0.5), v2(s / 2.0, 0.5), 0.3); way -= s; }
            self.script.arc(RING, 0.45, 0.0, -self.error * 360.0, 0.6).wait(RING, 0.6);
        }
        self.script.next(dt)
    }
}
