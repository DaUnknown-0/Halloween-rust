//! The photo corner: three lights and their sliders, until the live picture looks like the target.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const N: usize = 3;
/// So near counts as the same.
const NEAR: f32 = 0.09;
const X: [f32; 2] = [-1.15, 2.75];
const ROWS: [f32; N] = [-0.85, -1.33, -1.81];
const SIZE: Vector2 = v2(3.0, 2.0);
const OFF: Color = Color::rgb(0.2, 0.18, 0.16);
static LIGHTS: [(&str, &str, Color); N] = [("task_moodlight_key.png", "KEY", Color::rgb(1.0, 0.72, 0.35)), ("task_moodlight_fill.png", "FILL", Color::rgb(0.45, 0.65, 1.0)), ("task_moodlight_back.png", "BACK", Color::rgb(0.55, 1.0, 0.55))];
fn knob(i: usize, v: f32) -> Vector2 { v2(lerp(X[0], X[1], v), ROWS[i]) }
fn light(v: f32) -> Color { Color::WHITE.alpha(v * 0.9) }
struct Row { goal: f32, now: f32, layer: Gc<SpriteRenderer>, knob: Gc<Transform>, lamp: Paint }
impl Row { fn right(&self) -> bool { (self.now - self.goal).abs() <= NEAR } }
#[derive(Default)]
pub struct MoodLight { rows: Vec<Row>, flash: Vec<Gc<SpriteRenderer>>, grab: Option<usize>, after: f32, says: Say, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for MoodLight {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        let goals: Vec<f32> = (0..N).map(|_| roll(0.12, 0.95)).collect();
        let now: Vec<f32> = goals.iter().map(|g| loop { let v = roll(0.0, 1.0); if (v - g).abs() >= 0.3 { break v; } }).collect();
        let mut layers = Vec::new();
        for (x, name, lights) in [(-1.72, "TARGET", &goals), (1.72, "LIVE", &now)] {
            let at = v2(x, 0.72);
            pill(k, root, at, SIZE + v2(0.18, 0.18), Color::rgb(0.3, 0.2, 0.13), 2, 0.09);
            k.sprite(root, "task_moodlight_base.png", at, 3);
            layers = LIGHTS.iter().zip(lights).enumerate().map(|(i, (l, v))| { let r = k.sprite(root, l.0, at, 4 + i as i32); r.set_color(light(*v)); r }).collect();
            let flash = k.rect(root, at, SIZE, Color::WHITE.alpha(0.0), 9);
            flash.set_enabled(false);
            self.flash.push(Gc::new(flash));
            k.text(root, at - v2(0.0, 1.17), name, 1.4, Color::rgb(1.0, 0.92, 0.75), 6);
        }
        self.rows = (0..N).map(|i| {
            let y = ROWS[i];
            k.text(root, v2(-2.15, y), LIGHTS[i].1, 1.7, Color::WHITE, 6);
            disc(k, root, v2(-2.85, y), 0.2, LIGHTS[i].2, 6);
            slot(k, v2((X[0] + X[1]) / 2.0, y), v2(X[1] - X[0] + 0.5, 0.34), 5);
            let lamp = Paint::new(disc(k, root, v2(3.08, y), 0.2, OFF, 6));
            Row { goal: goals[i], now: now[i], layer: Gc::new(layers[i]), knob: Gc::new(k.sprite(root, "task_moodlight_knob.png", knob(i, now[i]), 8).transform()), lamp }
        }).collect();
        self.says = head(k, "MATCH THE LIVE PICTURE TO THE TARGET");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.done {
            self.after += i.dt;
            for f in &self.flash { f.set_color(Color::new(1.0, 1.0, 0.9, (1.0 - self.after / 0.5).max(0.0) * 0.55)); }
            return;
        }
        let before = self.grab;
        if i.pressed { self.grab = (0..N).rev().find(|n| i.at.distance(knob(*n, self.rows[*n].now)) < 0.38 || kit::within(i.at, v2((X[0] + X[1]) / 2.0, ROWS[*n]), v2((X[1] - X[0]) / 2.0 + 0.1, 0.18))); }
        if !i.down { self.grab = None; }
        if before != self.grab { for (n, r) in self.rows.iter().enumerate() { grow(r.knob.get(), if self.grab == Some(n) { 1.08 } else { 1.0 }); } }
        let Some(n) = self.grab else { return };
        self.rows[n].now = part(i.at.x, X[0], X[1]);
        self.done = self.rows.iter().all(Row::right);
        for (n, r) in self.rows.iter_mut().enumerate() {
            if self.done { r.now = r.goal; } else if self.grab != Some(n) { continue; }
            r.layer.set_color(light(r.now));
            put(r.knob.get(), knob(n, r.now));
            r.lamp.set(if r.right() { Color::rgb(0.4, 1.0, 0.45) } else { OFF });
        }
        if !self.done { return; }
        for f in &self.flash { f.set_enabled(true); }
        POP.play(0.6);
        self.says.told(k, "PERFECT LIGHT");
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else { self.rows.iter().map(|r| 1.0 - (((r.now - r.goal).abs() - NEAR) / 0.6).clamp(0.0, 1.0)).sum::<f32>() / N as f32 * 0.9 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for (n, r) in self.rows.iter().enumerate() { let a = knob(n, r.now); self.script.drag(a, knob(n, r.goal), 0.45).wait(a, 0.15); } }
        self.script.next(dt)
    }
}
