//! Three mugs, each filling faster than the one before: hold to tap, let go at the line.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::towards;
use games::Input;

const MUGS: usize = 3;
const LINE: f32 = 0.82;
const GOOD: (f32, f32) = (0.74, 0.9);
const FLOWS: [f32; MUGS] = [0.38, 0.46, 0.54];
const SPOUT: Vector2 = v2(-0.12, 0.01);
const TAP: Vector2 = v2(0.0, -0.97);
const QUEUE: [Vector2; 2] = [v2(-1.9, -1.1), v2(-2.75, -1.1)];
/// The last one stays below the tap.
const DONE: [Vector2; 2] = [v2(2.75, -1.1), v2(1.9, -1.1)];
/// The bottom of the inside, seen from the middle of the mug.
const INSIDE: Vector2 = v2(-0.18, -0.47);
const WIDE: f32 = 0.66;
const FOAM: Color = Color::new(1.0, 0.98, 0.92, 0.97);
const WORDS: &str = "HOLD TO TAP, STOP AT THE LINE";
#[derive(Default)]
struct Mug { of: Thing, beer: Fill, foam: Fill, level: f32 }
#[derive(Default, Clone, Copy, PartialEq)]
enum Is { #[default] Comes, Fills, Leaves, Spills }
#[derive(Clone, Copy, PartialEq, Debug)]
enum End { TooLittle, Good, Over }
/// What it is when one lets go with the mug this full.
fn end(level: f32) -> End { if level > GOOD.1 { End::Over } else if level >= GOOD.0 { End::Good } else { End::TooLittle } }
#[derive(Default)]
pub struct Taproom { l: Vec<Mug>, lever: Thing, line: Thing, stream: Stream, froth: Puffs, head: Head, is: Is, since: f32, full: usize, flows: bool, lean: f32, shakes: f32, clock: f32, errors: u32, #[cfg(feature = "play")] pause: f32 }
impl Taproom { fn go(&mut self, is: Is) { (self.is, self.since) = (is, 0.0); } }
impl Mechanic for Taproom {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, MUSEUM, "task_taproom_back.png", WORDS);
        k.sprite(root, "task_taproom_counter.png", v2(0.0, -1.75), 2);
        self.lever = held(k, root, "task_taproom_handle.png", v2(-0.85, 1.0), 2, v2(0.5, 0.05));
        k.sprite(root, "task_taproom_tower.png", v2(-0.57, -0.27), 3);
        self.stream = Stream::new(k, Color::rgb(0.98, 0.72, 0.2), 0.09, 4, 8);
        for i in 0..MUGS {
            let mut of = thing(k, "task_taproom_mug.png", QUEUE[i.min(1)], 5);
            let fill = |order, c| Fill::new(k, of.o(), "task_taproom_fill.png", v2(0.0, -0.65), order, (18, 118), c);
            let (beer, foam) = (fill(6, Color::new(0.95, 0.66, 0.12, 0.92)), fill(7, FOAM));
            plate_of(k, of.o(), INSIDE + v2(-0.22, 0.5), v2(0.07, 0.78), Color::WHITE.alpha(0.35), 8, Form::soft(0.035));
            of.grow(0.8);
            of.on(i < 2);
            self.l.push(Mug { of, beer, foam, level: 0.0 });
        }
        self.line = Thing::new(pill(k, root, TAP + INSIDE + v2(0.0, LINE), v2(WIDE + 0.2, 0.075), Color::rgb(0.95, 0.22, 0.2), 9, 0.037)).hidden();
        self.froth = puffs(k, 14, FOAM, 9, TAP + INSIDE + v2(0.0, 1.05), [0.4, -0.55, 0.2, 0.0]);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.since += i.dt;
        less(&mut self.shakes, i.dt * 3.0);
        self.froth.tick(i.dt);
        self.head.tick(k, i.dt, if self.done() { "CHEERS!" } else { WORDS });
        let (n, was) = (self.full, core::mem::take(&mut self.flows));
        let way = smooth(self.since / 0.35);
        match self.is {
            _ if self.done() => {}
            Is::Comes => {
                for (m, (from, to)) in self.l[n..].iter_mut().zip([(QUEUE[0], TAP), (QUEUE[1], QUEUE[0]), (QUEUE[1], QUEUE[1])]) { m.of.on(true); m.of.put(Vector2::lerp(from, to, way)); }
                self.l[n].of.grow(lerp(0.8, 1.0, way));
                if way >= 1.0 { self.go(Is::Fills); }
            }
            Is::Fills => {
                self.flows = i.down;
                let m = &mut self.l[n];
                if i.down { m.level += FLOWS[n] * i.dt; }
                let end = if m.level >= 1.0 { End::Over } else if was && !i.down { end(m.level) } else { End::TooLittle };
                match end {
                    End::Over => {
                        self.flows = false;
                        (self.errors, self.shakes) = (self.errors + 1, 1.0);
                        burst(&mut self.froth, TAP + INSIDE + v2(0.0, 1.05), 90.0, 0.15);
                        SPARK.play(0.5);
                        self.head.note(k, "IT FOAMED OVER!", 1.3);
                        self.go(Is::Spills);
                    }
                    End::Good => { POP.play(0.45); self.full += 1; self.head.fresh(); self.go(Is::Leaves); }
                    End::TooLittle if was && !i.down && m.level > 0.02 => self.head.note(k, "NOT FULL YET", 1.0),
                    _ => {}
                }
            }
            Is::Leaves => {
                let m = &mut self.l[n - 1].of;
                m.put(Vector2::lerp(TAP, DONE[n - 1], way));
                m.grow(lerp(1.0, 0.8, way));
                if way >= 1.0 { self.go(Is::Comes); }
            }
            Is::Spills => {
                let s = (self.since / 0.6).min(1.0);
                let up = (s * core::f32::consts::PI).sin();
                let m = &mut self.l[n];
                m.of.aim(up * 40.0);
                m.of.put(TAP + v2(-0.6, 0.15) * up);
                if s > 0.5 { m.level = 0.0; }
                if s >= 1.0 { m.of.aim(0.0); self.go(Is::Fills); }
            }
        }
        if self.is == Is::Fills && !self.done() { self.l[self.full].of.put(TAP + shake(self.shakes, self.clock, 0.07)); }
        self.lean = towards(self.lean, if self.flows { -38.0 } else { 0.0 }, i.dt * 260.0);
        self.lever.aim(self.lean);
        for m in &mut self.l {
            let level = m.level.min(1.0);
            let foam = level - if level > 0.04 { (level * 0.5).min(0.1) } else { 0.0 };
            m.beer.range(0.0, foam);
            m.foam.range(foam, level);
        }
        self.stream.on(self.flows);
        if self.flows {
            let from = SPOUT - v2(0.0, 0.02);
            self.stream.fall(from, v2(from.x + 0.01, (TAP.y + INSIDE.y + self.l[self.full].level).min(from.y - 0.05)), 0.0, 0.012, self.clock);
            self.stream.width(0.085 + (self.clock * 40.0).sin() * 0.01);
        }
        self.line.on(!self.done() && matches!(self.is, Is::Fills | Is::Spills));
        if self.line.seen() { self.line.put(self.l[self.full].of.at() + INSIDE + v2(0.0, LINE)); }
    }
    fn progress(&self) -> f32 { (self.full as f32 + self.l.get(self.full).map_or(0.0, |m| (m.level / LINE).min(1.0) * 0.9)) / MUGS as f32 }
    fn done(&self) -> bool { self.full >= MUGS }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.pause -= dt;
        let full = self.l.get(self.full).is_none_or(|m| m.level >= LINE);
        if full { self.pause = 0.3; }
        (v2(0.6, 0.4), self.is == Is::Fills && self.pause <= 0.0)
    }
}
#[test]
fn letting_go() {
    assert_eq!([0.5, 0.74, LINE, 0.9, 0.95].map(end), [End::TooLittle, End::Good, End::Good, End::Good, End::Over]);
    assert!(FLOWS.iter().all(|f| (GOOD.1 - GOOD.0) / f > 0.25), "one has a quarter of a second");
}
