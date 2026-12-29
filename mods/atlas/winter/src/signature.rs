//! The guest book: dip the quill, sign on the line, blot the ink.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const LINE: f32 = -0.55;
const FROM: f32 = 0.45;
const TO: f32 = 2.75;
const INKWELL: Vector2 = v2(-2.35, -1.35);
const BLOTTER: Vector2 = v2(-1.05, 0.95);
const REST: Vector2 = v2(-2.3, -1.25);
/// So much has to be written, so wide, and so far goes one dip.
const LENGTH: f32 = 2.6;
const WIDTH: f32 = 1.5;
const FULL: f32 = 7.0;
const PARTS: usize = 10;
const WET: Color = Color::rgb(0.08, 0.1, 0.3);
const NIB: Color = Color::rgb(0.6, 0.55, 0.45);
const WOOD: Color = Color::rgb(0.35, 0.28, 0.2);
#[derive(Default, Clone, Copy, PartialEq)]
enum Part { #[default] Dip, Sign, Blot }
fn on_line(p: Vector2) -> bool { (p.y - LINE).abs() <= 0.4 && (FROM - 0.15..=TO + 0.15).contains(&p.x) }
/// The parts of the line a blotter has covered that went from `a` to `b`, one more on each side.
fn covered(a: f32, b: f32) -> core::ops::Range<usize> {
    let part = |x: f32| ((x - FROM) / (TO - FROM) * PARTS as f32).floor() as i32;
    let inside = |n: i32| n.clamp(0, PARTS as i32) as usize;
    inside(part(a.min(b)) - 1)..inside(part(a.max(b)) + 2)
}
struct Stroke { line: Gc<LineRenderer>, points: i32, last: Vector2, off: bool }
#[derive(Default)]
pub struct Signature { part: Part, ink: f32, written: f32, wide: Option<(f32, f32)>, strokes: Vec<Gc<LineRenderer>>, now: Option<Stroke>, blotted: [bool; PARTS], drag: Option<Vector2>, dry: f32, squeeze: f32, quill: Gc<Transform>, blotter: Gc<Transform>, well: Gc<Transform>, nib: Paint, line: Blush, errors: u32, hint: f32, says: Say, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Signature {
    fn say(&mut self, k: &Kit, s: &'static str) { self.says.told(k, s); self.hint = 1.2; }
    fn told(&mut self, k: &Kit) { self.says.told(k, match self.part { Part::Dip => "DIP THE QUILL IN THE INK", Part::Sign => "SIGN ON THE LINE", Part::Blot => "BLOT THE INK" }); }
    fn slip(&mut self, k: &Kit) { self.line.hit(); self.errors += 1; self.say(k, "STAY ON THE LINE"); }
    fn dry_quill(&mut self, k: &Kit) { self.part = Part::Dip; self.now = None; self.say(k, "OUT OF INK, DIP AGAIN"); }
    fn write(&mut self, k: &Kit, i: Input) {
        if !i.down { self.now = None; return; }
        let inside = on_line(i.at);
        let Some(s) = &mut self.now else {
            if !i.pressed { return; }
            let l = k.line(k.root.get(), WET, 0.06, 8, 1);
            kit::point(l, 0, i.at, 8);
            self.strokes.push(Gc::new(l));
            self.now = Some(Stroke { line: Gc::new(l), points: 1, last: i.at, off: !inside });
            if !inside { self.slip(k); }
            return;
        };
        let way = i.at.distance(s.last);
        if way < 0.03 { return; }
        s.points += 1;
        s.line.set_positionCount(s.points);
        kit::point(s.line.get(), s.points - 1, i.at, 8);
        s.last = i.at;
        let slipped = !inside && !core::mem::replace(&mut s.off, !inside);
        self.ink -= way;
        if inside {
            self.written += way;
            let (a, b) = self.wide.unwrap_or((i.at.x, i.at.x));
            self.wide = Some((a.min(i.at.x), b.max(i.at.x)));
        }
        if slipped { self.slip(k); }
        if self.written >= LENGTH && self.wide.is_some_and(|w| w.1 - w.0 >= WIDTH) {
            self.part = Part::Blot;
            self.now = None;
            self.hint = 0.0;
            put(self.quill.get(), REST);
            self.told(k);
            POP.play(0.4);
        } else if self.ink <= 0.0 { self.dry_quill(k); }
    }
}
impl Mechanic for Signature {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_signature_book.png", v2(0.0, -0.15), 1);
        // the guests before
        for r in 0..3 {
            let y = 0.3 - r as f32 * 0.55;
            k.rect(root, v2(-1.35, y - 0.12), v2(1.9, 0.025), Color::new(0.45, 0.38, 0.3, 0.5), 2);
            let l = k.line(root, Color::new(0.25, 0.25, 0.4, 0.55), 0.035, 3, 24);
            let (x, waves, high, long) = (roll(-2.2, -1.9), roll(8.0, 13.0), roll(0.06, 0.12), roll(1.1, 1.6));
            for i in 0..24 { let x = x + long * i as f32 / 23.0; kit::point(l, i, v2(x, y + (x * waves + r as f32).sin() * high), 3); }
        }
        self.line = Blush::new(k.rect(root, v2((FROM + TO) / 2.0, LINE - 0.15), v2(TO - FROM, 0.035), WOOD, 2), WOOD, Color::rgb(0.9, 0.2, 0.15), 2.5);
        for a in [45.0, -45.0] { aim(k.rect(root, v2(FROM - 0.2, LINE - 0.05), v2(0.18, 0.03), WOOD, 2).transform(), a); }
        self.well = Gc::new(k.sprite(root, "task_signature_ink.png", INKWELL, 4).transform());
        self.blotter = Gc::new(k.sprite(root, "task_signature_blotter.png", BLOTTER, 5).transform());
        let quill = k.group(root, "quill", REST);
        self.quill = Gc::new(quill.transform());
        kit::set_order(quill.transform(), 12);
        k.sprite(quill, "task_signature_quill.png", v2(0.51, 0.51), 12);
        self.nib = Paint::new(disc(k, quill, Vector2::ZERO, 0.1, NIB, 13));
        self.says = head(k, "DIP THE QUILL IN THE INK");
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.line.tick(i.dt);
        if self.hint > 0.0 { self.hint -= i.dt; if self.hint <= 0.0 { self.told(k); } }
        if self.done {
            if self.dry < 1.0 {
                self.dry = (self.dry + i.dt / 0.4).min(1.0);
                let c = Color::lerp(WET, Color::rgb(0.2, 0.22, 0.3), self.dry);
                for s in &self.strokes { s.SetColors(c, c); }
            }
            return put(self.blotter.get(), Vector2::lerp(at(self.blotter.get()), BLOTTER, (i.dt * 6.0).min(1.0)));
        }
        if self.part != Part::Blot {
            put(self.quill.get(), i.at);
            if self.squeeze > 0.0 { self.squeeze = (self.squeeze - i.dt * 10.0).max(0.0); stretch(self.well.get(), 1.0 + 0.06 * self.squeeze, 1.0 - 0.06 * self.squeeze); }
            if i.pressed && i.at.distance(INKWELL) < 0.5 {
                (self.ink, self.part, self.squeeze, self.now) = (FULL, Part::Sign, 1.0, None);
                self.nib.set(WET);
                POP.play(0.35);
                return self.told(k);
            }
            if self.part == Part::Sign { self.write(k, i); } else if i.pressed && on_line(i.at) { self.say(k, "DIP THE QUILL FIRST"); }
            return self.nib.set(if self.ink > 0.0 { WET } else { NIB });
        }
        if i.pressed && i.at.distance(at(self.blotter.get())) < 0.7 { self.drag = Some(i.at); }
        if !i.down { self.drag = None; }
        let Some(before) = self.drag.replace(i.at).filter(|_| i.down) else { self.drag = None; return };
        put(self.blotter.get(), i.at);
        aim(self.blotter.get(), ((i.at.x - before.x) / i.dt.max(0.001) * -2.5).clamp(-14.0, 14.0));
        if (i.at.y - LINE).abs() < 0.5 { let from = if (before.y - LINE).abs() < 0.5 { before.x } else { i.at.x }; for b in &mut self.blotted[covered(from, i.at.x)] { *b = true; } }
        if self.blotted == [true; PARTS] { self.done = true; aim(self.blotter.get(), 0.0); self.says.told(k, "WELCOME, GUEST!"); }
    }
    fn progress(&self) -> f32 {
        match self.part { Part::Dip if self.written == 0.0 => 0.0, Part::Blot => 0.6 + 0.4 * self.blotted.iter().filter(|b| **b).count() as f32 / PARTS as f32, _ => 0.1 + 0.5 * (self.written / LENGTH).min(1.0) }
    }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            if self.part != Part::Blot {
                self.script.tap(INKWELL).wait(v2(FROM, LINE), 0.2);
                let l: Vec<Vector2> = (0..=44).map(|i| { let k = i as f32 / 44.0; v2(lerp(FROM + 0.1, TO - 0.25, k) + (k * 40.0).cos() * 0.08, LINE + 0.08 + (k * 40.0).sin() * 0.17) }).collect();
                self.script.path(&l, 0.03).wait(BLOTTER, 0.2);
            }
            self.script.path(&[BLOTTER, v2(FROM - 0.1, LINE + 0.1), v2(TO + 0.1, LINE + 0.1)], 0.45);
        }
        self.script.next(dt)
    }
}
#[test]
fn a_quick_blotter_leaves_nothing_out() {
    assert_eq!(covered(FROM, FROM), 0..2);
    assert_eq!(covered(0.0, 3.5), 0..PARTS);
    assert_eq!(covered(3.0, 3.1), PARTS..PARTS);
    assert_eq!(covered(1.6, 1.0), covered(1.0, 1.6));
}
