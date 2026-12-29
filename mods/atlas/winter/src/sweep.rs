//! The chimney: push the brush up three times and look what falls out.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const STROKES: usize = 3;
const X: f32 = -0.5;
const REST: f32 = -1.5;
const TOP: f32 = -0.1;
const BOTTOM: f32 = -2.25;
const SHAFT: Vector2 = v2(-0.5, -0.05);
const BOOT: Vector2 = v2(-1.35, -1.72);
const LIST: Vector2 = v2(0.5, -1.8);
const SOOT: [f32; STROKES] = [1.0, 0.66, 0.4];
#[derive(Default)]
pub struct Sweep { soot: Vec<(Gc<SpriteRenderer>, f32)>, brush: Gc<Transform>, pole: Gc<SpriteRenderer>, boot: Gc<SpriteRenderer>, list: Gc<SpriteRenderer>, y: f32, shown: Vector2, grab: Option<f32>, up: bool, strokes: usize, bump: f32, falls: Option<f32>, clock: f32, bits: Bits, says: Say, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Sweep {
    fn show(&mut self) {
        let p = v2(X + (self.clock * 40.0).sin() * 0.03 * self.bump, self.y);
        if core::mem::replace(&mut self.shown, p) == p { return; }
        let up = part(self.y, REST, TOP);
        put(self.brush.get(), p);
        grow(self.brush.get(), lerp(1.0, 0.4, up));
        let half = lerp(0.065, 0.045, up);
        fit(self.pole.get(), v2(X - half, BOTTOM), v2(X + half, self.y));
    }
    fn dust(&mut self, k: &Kit, p: Vector2, life: f32) {
        let c = Color::new(0.07, 0.06, 0.06, 0.9);
        self.bits.add(spark(k, p, roll(0.04, 0.09), c, 12), p, 12, c, v2(roll(-0.35, 0.35), roll(-0.6, 0.1)), life + roll(0.0, 0.4), 0.0);
    }
    fn stroke(&mut self, k: &Kit) {
        let r = 1.5 * SOOT[self.strokes];
        self.strokes += 1;
        self.bump = 1.0;
        for _ in 0..22 { let p = SHAFT + to(roll(0.0, 360.0)) * r * roll(0.8, 1.05); self.dust(k, p, 0.9); }
        if self.strokes < STROKES { return; }
        self.done = true;
        self.falls = Some(0.0);
        self.fall(k, 0.0);
        show(self.boot.get());
        show(self.list.get());
        self.says.told(k, "WHAT FELL OUT?");
    }
    fn fall(&mut self, k: &Kit, dt: f32) {
        let Some(t) = self.falls else { return };
        let t = (t + dt / 0.7).min(1.0);
        self.falls = (t < 1.0).then_some(t);
        let (late, swing) = (t * 0.95, (t * 9.0).sin() * (1.0 - t));
        for (r, p, size, turned) in [
            (&self.boot, Vector2::lerp(SHAFT + v2(-0.1, 0.05), BOOT, t * t), t * t, lerp(-30.0, 12.0, t)),
            (&self.list, Vector2::lerp(SHAFT + v2(0.1, 0.05), LIST, late * late) + v2(swing * 0.25, 0.0), late, swing * 25.0 - 8.0),
        ] { let o = r.transform(); put(o, p); grow(o, lerp(0.3, 1.0, size)); aim(o, turned); }
        if t < 1.0 { return; }
        let c = Color::new(0.6, 0.58, 0.56, 0.6);
        for _ in 0..8 { let p = BOOT + v2(roll(-0.3, 0.3), 0.0); self.bits.add(glow(k, k.root.get(), p, 0.3, c, 12), p, 12, c, v2(roll(-0.6, 0.6), roll(0.2, 0.6)), 0.45, 0.0); }
    }
}
impl Mechanic for Sweep {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_sweep_shaft.png", SHAFT, 1);
        self.soot = SOOT.iter().enumerate().map(|(i, s)| { let r = k.sprite(root, "task_sweep_soot.png", SHAFT, (3 + STROKES - i) as i32); grow(r.transform(), *s); (Gc::new(r), 1.0) }).collect();
        self.pole = Gc::new(k.rect(root, Vector2::ZERO, Vector2::ONE, Color::rgb(0.5, 0.34, 0.18), 8));
        self.brush = Gc::new(k.sprite_at(root, "task_sweep_brush.png", 100.0, v2(X, REST), 9, v2(0.5, 0.35)).transform());
        self.boot = Gc::new(k.sprite(root, "task_sweep_boot.png", SHAFT, 11));
        self.list = Gc::new(k.sprite(root, "task_sweep_wishlist.png", SHAFT, 11));
        hide(self.boot.get());
        hide(self.list.get());
        k.sprite(root, "task_sweep_ash.png", v2(-0.5, -1.8), 10);
        self.says = words(k, 2.12, 2.2, "PUSH THE BRUSH UP");
        self.y = REST;
        self.show();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt, 3.2);
        self.bump = (self.bump - i.dt * 3.0).max(0.0);
        for (r, a) in self.soot.iter_mut().take(self.strokes).filter(|s| s.1 > 0.0) { *a = (*a - i.dt * 2.5).max(0.0); r.set_color(Color::WHITE.alpha(*a)); }
        self.fall(k, i.dt);
        if self.done { self.y = towards(self.y, REST, i.dt * 6.0); return self.show(); }
        // the hand holds the pole this far below the brush
        if i.pressed && (i.at.x - X).abs() < 0.5 && i.at.y > BOTTOM - 0.1 && i.at.y < self.y + 0.45 { self.grab = Some(self.y - i.at.y); }
        if !i.down { self.grab = None; }
        self.y = match self.grab { Some(d) => (i.at.y + d).clamp(REST, TOP), None => towards(self.y, REST, i.dt * 6.0) };
        self.up &= self.y > REST + 0.3;
        if self.grab.is_some() {
            if self.y > REST + 0.3 && Random::value() < i.dt * 10.0 { let p = v2(X + roll(-0.4, 0.4), self.y + 0.2); self.dust(k, p, 0.6); }
            if self.y >= TOP - 0.02 && !core::mem::replace(&mut self.up, true) { self.stroke(k); }
        }
        self.show();
        if !self.done { self.says.told(k, if self.up && self.grab.is_some() { "PULL IT BACK DOWN" } else if self.strokes == 0 { "PUSH THE BRUSH UP" } else { "AGAIN, HARD" }); }
    }
    fn progress(&self) -> f32 { self.strokes as f32 / STROKES as f32 }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        let (a, b) = (v2(X, -1.7), v2(X, -0.05));
        if self.script.is_empty() { self.script.drag(a, b, 0.32).wait(a, 0.45); }
        self.script.next(dt)
    }
}
