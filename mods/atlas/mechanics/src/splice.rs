//! Three wires into the clamps of their colour, then the screws. Every step of the task has its own colours and signs.
use crate::tools::*;
use atlas_base::{kit::Rotary, prelude::*};
use games::Input;

const NEED: f32 = 180.0;
const COLORS: [Color; 5] = [Color::rgb(0.9, 0.2, 0.2), Color::rgb(0.2, 0.45, 0.95), Color::rgb(0.95, 0.8, 0.15), Color::rgb(0.2, 0.8, 0.35), Color::rgb(0.9, 0.5, 0.1)];
const INK: Color = Color::new(0.08, 0.08, 0.1, 0.9);
fn row(x: f32, i: usize) -> Vector2 { v2(x, 1.3 - i as f32 * 1.3) }
struct Clamp { at: Vector2, screw: Gc<SpriteRenderer>, hint: Gc<SpriteRenderer>, turn: Rotary, turned: f32, wired: bool }
struct Wire { home: Vector2, end: Gc<Transform>, line: Gc<LineRenderer>, clamp: usize, fixed: bool }
impl Wire { fn end(&self, p: Vector2) { put(self.end.get(), p); kit::point(self.line.get(), 1, p, 3); } }
#[derive(Default)]
pub struct Splice { wires: Vec<Wire>, clamps: Vec<Clamp>, drag: Option<usize>, clock: f32, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for Splice {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_steel_panel.png", Vector2::ZERO, 0);
        let kinds = [0, 1, 3].map(|n| (k.step.max(0) as usize + n) % COLORS.len());
        let mut order = [0, 1, 2];
        shuffle(&mut order, &mut pick);
        for (i, n) in order.iter().enumerate() {
            let at = row(2.1, i);
            k.sprite(root, "task_clamp.png", at, 2);
            k.rect(root, at + v2(0.72, 0.0), v2(0.3, 0.8), COLORS[kinds[*n]], 2);
            k.symbol(root, at + v2(0.72, 0.0), kinds[*n] as i32, 0.24, INK, 3);
            let hidden = |file: &str, order: i32| { let r = k.sprite(root, file, at, order); r.gameObject().SetActive(false); Gc::new(r) };
            self.clamps.push(Clamp { at, screw: hidden("task_screw.png", 6), hint: hidden("task_turn_hint.png", 7), turn: Rotary::new(at, 0.0, 0.55), turned: 0.0, wired: false });
        }
        for (i, kind) in kinds.iter().enumerate() {
            let home = row(-2.2, i);
            let line = k.line(root, COLORS[*kind], 0.14, 3, 2);
            let end = k.sprite(root, "task_wire_end.png", home, 5);
            end.set_color(COLORS[*kind]);
            k.symbol(end.gameObject(), Vector2::ZERO, *kind as i32, 0.26, INK, 6);
            kit::point(line, 0, v2(-3.3, home.y), 3);
            kit::point(line, 1, home, 3);
            self.wires.push(Wire { home, end: Gc::new(end.transform()), line: Gc::new(line), clamp: order.iter().position(|n| *n == i).unwrap_or(0), fixed: false });
        }
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if self.done() { return; }
        if i.pressed && self.drag.is_none() { self.drag = self.wires.iter().rposition(|w| !w.fixed && i.at.distance(at(w.end.get())) < 0.45); }
        if let Some(n) = self.drag {
            let w = &mut self.wires[n];
            w.end(i.at);
            if i.down { return; }
            self.drag = None;
            let c = &mut self.clamps[w.clamp];
            if i.at.distance(c.at) >= 0.6 { return w.end(w.home); }
            w.fixed = true;
            w.end(c.at - v2(0.45, 0.0));
            c.wired = true;
            c.screw.gameObject().SetActive(true);
            c.hint.gameObject().SetActive(true);
            return;
        }
        self.clock += i.dt;
        let pulse = 0.5 + 0.5 * (self.clock * 5.0).sin();
        for c in &mut self.clamps {
            c.turn.tick(i);
            if !c.wired || c.turned >= NEED { continue; }
            c.turned += c.turn.delta.abs();
            if c.turned >= NEED {
                c.hint.gameObject().SetActive(false);
                aim(c.screw.transform(), -c.turned);
                c.screw.set_color(Color::rgb(0.7, 1.0, 0.7));
                continue;
            }
            aim(c.hint.transform(), self.clock * -150.0);
            grow(c.hint.transform(), 1.0 + 0.08 * pulse);
            c.hint.set_color(Color::new(1.0, 0.93, 0.55, (0.45 + 0.5 * pulse) * (1.0 - c.turned / NEED)));
            aim(c.screw.transform(), if c.turned > 0.0 { -c.turned } else { 12.0 * (self.clock * 7.0).sin() });
        }
    }
    fn progress(&self) -> f32 { self.clamps.iter().filter(|c| c.turned >= NEED).count() as f32 / 3.0 }
    fn done(&self) -> bool { !self.clamps.is_empty() && self.clamps.iter().all(|c| c.turned >= NEED) }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            for w in self.wires.iter().filter(|w| !w.fixed) { self.script.drag(w.home, self.clamps[w.clamp].at, 0.35); }
            for c in self.clamps.iter().filter(|c| c.turned < NEED) { self.script.arc(c.at, 0.35, 90.0, -(NEED + 30.0), 0.5); }
        }
        self.script.next(dt)
    }
}
