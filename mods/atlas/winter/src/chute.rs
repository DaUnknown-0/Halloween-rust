//! The rubbish chute. First station: five things are jammed in the hatch, pull out the one that lies on top. Second station: a flap sends what falls into one of two bins.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

/// A box that is turned: its middle, its direction and half its size.
#[derive(Clone, Copy, Default)]
struct Turned { at: Vector2, along: Vector2, half: Vector2 }
impl Turned {
    fn new(at: Vector2, degrees: f32, half: Vector2) -> Turned { Turned { at, along: to(degrees), half } }
    fn axes(&self) -> [Vector2; 2] { [self.along, v2(-self.along.y, self.along.x)] }
    fn holds(&self, p: Vector2) -> bool { let ([u, n], d) = (self.axes(), p - self.at); d.dot(u).abs() <= self.half.x && d.dot(n).abs() <= self.half.y }
    fn wide(&self, axis: Vector2) -> f32 { let [u, n] = self.axes(); u.dot(axis).abs() * self.half.x + n.dot(axis).abs() * self.half.y }
    /// Does it lie on the other one?
    fn meets(&self, b: &Turned) -> bool { self.axes().into_iter().chain(b.axes()).all(|a| (b.at - self.at).dot(a).abs() <= self.wide(a) + b.wide(a)) }
}

const COUNT: usize = 5;
const OUT: f32 = 1.05;
const FLIES: f32 = 0.35;
const LONG: f32 = 2.45;
const HATCH: Vector2 = v2(0.0, -0.15);
const TOP: &str = "PULL OUT THE TOP ONE FIRST";
#[derive(Default)]
struct Piece { of: Thing, lies: Turned, angle: f32, size: f32, rank: usize, at: Vector2, red: f32, shakes: f32, out: Option<(f32, Vector2)> }
/// Places, angles and who lies on whom. Nearly always some are covered.
fn heap(roll: &mut dyn FnMut(f32, f32) -> f32) -> [(Vector2, f32, usize); COUNT] {
    let mut all = [(Vector2::ZERO, 0.0, 0); COUNT];
    for _ in 0..40 {
        let mut mixed = || { let mut l: [usize; COUNT] = core::array::from_fn(|i| i); shuffle(&mut l, &mut |n| (roll(0.0, n as f32) as usize).min(n - 1)); l };
        let (rows, ranks) = (mixed(), mixed());
        let side = if roll(0.0, 1.0) < 0.5 { 1.0 } else { -1.0 };
        for i in 0..COUNT {
            let y = lerp(-0.85, 0.85, rows[i] as f32 / (COUNT - 1) as f32);
            all[i] = (HATCH + v2(roll(-0.3, 0.3), y + roll(-0.1, 0.1)), if rows[i] % 2 == 0 { side } else { -side } * roll(12.0, 32.0), ranks[i]);
        }
        let boxes = all.map(|(at, a, _)| Turned::new(at, a, v2(LONG * 0.45, 0.16)));
        if (0..COUNT).filter(|i| (0..COUNT).any(|j| ranks[j] > ranks[*i] && boxes[*i].meets(&boxes[j]))).count() >= 3 { break; }
    }
    all
}
#[derive(Default)]
pub struct Jam { l: Vec<Piece>, hatch: Thing, dust: Puffs, head: Head, held: Option<usize>, grab: Vector2, rumble: f32, clock: f32, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Jam {
    fn above(&self, n: usize) -> impl Iterator<Item = usize> + '_ { let p = &self.l[n]; (0..COUNT).filter(move |q| { let q = &self.l[*q]; q.out.is_none() && q.rank > p.rank && p.lies.meets(&q.lies) }) }
    fn hit(&self, m: Vector2) -> Option<usize> { (0..COUNT).filter(|n| { let p = &self.l[*n]; p.out.is_none() && Turned { at: p.at, half: p.lies.half + v2(0.08, 0.08), ..p.lies }.holds(m) }).max_by_key(|n| self.l[*n].rank) }
    fn out(&self) -> usize { self.l.iter().filter(|p| p.out.is_some()).count() }
}
impl Mechanic for Jam {
    fn build(&mut self, k: &Kit) {
        self.head = Head::new(k, MUSEUM, "task_chute_scene0.png", TOP);
        shadow(k, k.root.get(), HATCH - v2(0.0, 1.62), 3.4, 0.22, 2, 0.3);
        self.hatch = thing(k, "task_chute_hatch.png", HATCH, 3);
        self.dust = puffs(k, 18, Color::new(0.78, 0.78, 0.8, 0.7), 30, HATCH + v2(0.0, 0.6), [1.0, -1.3, 0.5, 0.0]);
        for (i, (at, angle, rank)) in heap(&mut roll).into_iter().enumerate() {
            let of = thing(k, &format!("task_chute_piece{}.png", i % 3), at, 10 + rank as i32);
            let s = of.r().sprite().live().map_or(v2(LONG, 0.4), |s| s.bounds().extents.xy() * 2.0);
            let size = (LONG / s.x.max(0.5)).clamp(0.5, 2.0);
            // some lie the other way round
            let angle = angle + if roll(0.0, 1.0) < 0.5 { 0.0 } else { 180.0 };
            self.l.push(Piece { of, lies: Turned::new(at, angle, v2(s.x * size * 0.45, (s.y * size * 0.4).max(0.12))), angle, size, rank, at, ..Piece::default() });
        }
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.dust.tick(i.dt);
        less(&mut self.rumble, i.dt * 1.6);
        self.hatch.put(HATCH + shake(self.rumble, self.clock, 0.06));
        self.head.tick(k, i.dt, if self.done() { "THE CHUTE IS CLEAR" } else { TOP });
        if !i.down { if let Some(n) = self.held.take() { let p = &mut self.l[n]; p.of.order(10 + p.rank as i32); } }
        let hit = if self.held.is_none() { self.hit(i.at) } else { None };
        if let Some(n) = hit.filter(|_| i.pressed) {
            let on: Vec<usize> = self.above(n).collect();
            if on.is_empty() { (self.held, self.grab) = (hit, i.at); self.l[n].of.order(28); CLICK.play(0.35); } else {
                for q in on { (self.l[q].red, self.l[q].shakes) = (0.45, 0.3); }
                self.l[n].shakes = 0.35;
                self.errors += 1;
                self.head.note(k, "STUCK! ANOTHER ONE LIES ON TOP", 1.3);
                THUD.play(0.45);
            }
        }
        if let Some(n) = self.held {
            let off = i.at - self.grab;
            self.l[n].at = self.l[n].lies.at + off;
            if off.magnitude() >= OUT {
                (self.l[n].out, self.held) = (Some((0.0, off.normalized() * 6.0)), None);
                self.rumble = 0.25;
                POP.play(0.5);
                if self.done() { self.rumble = 0.6; burst(&mut self.dust, HATCH + v2(0.0, 0.6), 70.0, 0.15); THUD.play(0.6); self.head.fresh(); }
            }
        }
        let t = self.clock;
        for (n, p) in self.l.iter_mut().enumerate() {
            if let Some((time, speed)) = &mut p.out {
                if *time >= FLIES { continue; }
                *time += i.dt;
                let s = (*time / FLIES).min(1.0);
                p.at = p.at + *speed * i.dt * (1.0 - s * 0.5);
                p.of.put(p.at);
                p.of.grow(p.of.size() * (1.0 - i.dt * 1.5));
                p.of.paint(Color::WHITE.alpha(1.0 - s));
                if s >= 1.0 { p.of.on(false); }
                continue;
            }
            let mine = self.held == Some(n);
            if !mine { p.at = Vector2::lerp(p.at, p.lies.at, i.dt * 14.0); }
            less(&mut p.red, i.dt);
            less(&mut p.shakes, i.dt);
            p.of.aim(p.angle + (t * 60.0).sin() * 4.0 * p.shakes / 0.35);
            p.of.put(p.at + if p.shakes > 0.0 { v2((t * 47.0).sin() * 0.04, 0.0) } else { Vector2::ZERO });
            p.of.paint(if p.red > 0.0 && (t * 30.0).sin() > -0.3 { Color::rgb(1.0, 0.5, 0.45) } else { Color::WHITE });
            p.of.grow(p.size * if mine || hit == Some(n) { 1.04 } else { 1.0 });
        }
    }
    fn progress(&self) -> f32 { self.out() as f32 / COUNT as f32 }
    fn done(&self) -> bool { !self.l.is_empty() && self.out() == COUNT }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            if let Some(n) = (0..COUNT).filter(|n| self.l[*n].out.is_none() && self.above(*n).next().is_none()).max_by_key(|n| self.l[*n].rank) {
                let p = self.l[n].lies;
                let way = if p.along.dot(p.at - HATCH) < 0.0 { p.along * -1.0 } else { p.along };
                self.script.wait(p.at, 0.25).drag(p.at, p.at + way * (OUT + 0.5), 0.4);
            }
        }
        self.script.next(dt)
    }
}

const TOTAL: usize = 6;
const START: Vector2 = v2(0.0, 1.38);
/// Here the flap decides.
const DECIDES: f32 = 0.32;
const LEAN: f32 = 48.0;
const FLAP: f32 = 1.25;
const AXLE: Vector2 = v2(0.0, 0.14);
const BIN: Vector2 = v2(1.95, -1.3);
const MOUTH: f32 = -0.62;
const STEEL: Color = Color::rgb(0.55, 0.58, 0.62);
#[derive(Default, Clone, Copy, PartialEq)]
enum Is { #[default] Queued, Waits, Falls, Along, Flies, Sinks, Back, Stored }
#[derive(Default)]
struct Item { of: Thing, kind: usize, side: f32, is: Is, t: f32, from: Vector2, base: f32 }
impl Item { fn go(&mut self, is: Is) { (self.is, self.t, self.from) = (is, 0.0, self.of.at()); } }
#[derive(Default)]
struct Bin { of: Thing, side: f32, bump: f32, shakes: f32 }
#[derive(Default)]
pub struct Sort { items: Vec<Item>, queue: std::collections::VecDeque<usize>, bins: Vec<Bin>, flap: Thing, side: f32, flash: f32, dust: Puffs, head: Head, since: f32, clock: f32, errors: u32, #[cfg(feature = "play")] pause: f32 }
fn flap_end(side: f32) -> Vector2 { AXLE + to(side * LEAN - 90.0) * (FLAP - 0.1) }
fn size_of(s: SpriteRenderer) -> Vector2 { s.sprite().live().map_or(v2(0.62, 0.55), |s| s.bounds().extents.xy() * 2.0) }
impl Sort {
    fn stored(&self) -> usize { self.items.iter().filter(|i| i.is == Is::Stored).count() }
    fn land(&mut self, k: &Kit, n: usize) {
        let i = &mut self.items[n];
        if self.bins[i.kind].side == i.side {
            i.is = Is::Stored;
            i.of.on(false);
            self.bins[i.kind].bump = 1.0;
            burst(&mut self.dust, v2(BIN.x * i.side, MOUTH + 0.05), 50.0, 0.08);
            THUD.play(0.4);
            if self.done() { for b in &mut self.bins { b.bump = 1.0; } POP.play(0.55); self.head.fresh(); }
            return;
        }
        self.bins[1 - i.kind].shakes = 1.0;
        i.of.put(v2(i.of.at().x, MOUTH));
        i.go(Is::Back);
        i.of.order(25);
        self.errors += 1;
        self.head.note(k, "WRONG BIN!", 1.3);
        SPARK.play(0.45);
    }
}
impl Mechanic for Sort {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, MUSEUM, "task_chute_scene1.png", "CLICK TO FLIP THE FLAP");
        pill(k, root, v2(0.0, 1.02), v2(1.04, 1.9), STEEL, 3, 0.14);
        pill(k, root, v2(0.0, 1.08), v2(0.74, 1.7), Color::rgb(0.4, 0.37, 0.35), 4, 0.1);
        pill(k, root, AXLE, v2(1.2, 0.22), STEEL, 7, 0.1);
        self.flap = Thing::new(plate_of(k, root, AXLE, v2(0.2, FLAP), STEEL, 8, Form { pivot: v2(0.5, 1.0), ..Form::round(0.09) }));
        crate::shapes::sign(k, root, AXLE, Sign::Dot, 0.16, Color::rgb(0.35, 0.36, 0.4), 9);
        self.side = atlas_mechanics::tools::sign();
        self.flap.aim(self.side * LEAN);
        let first = atlas_mechanics::tools::sign();
        for (n, side) in [first, -first].into_iter().enumerate() {
            let at = v2(BIN.x * side, BIN.y);
            shadow(k, root, at - v2(0.0, 0.68), 1.5, 0.18, 5, 0.35);
            let of = thing(k, &format!("task_chute_bin{n}.png"), at, 10);
            pill(k, of.o(), v2(0.0, -0.08), v2(0.86, 0.58), Color::rgb(0.93, 0.88, 0.76), 11, 0.1);
            let icon = k.sprite(of.o(), &format!("task_chute_item{n}.png"), v2(0.0, -0.08), 12);
            let s = size_of(icon);
            grow(icon.transform(), (0.66 / s.x.max(0.1)).min(0.4 / s.y.max(0.1)));
            self.bins.push(Bin { of, side, ..Bin::default() });
        }
        let kinds = [0, 0, 1, 1, pick(2), pick(2)];
        for n in shuffled(TOTAL) {
            let mut of = thing(k, &format!("task_chute_item{}.png", kinds[n]), START, 6);
            let s = size_of(of.r());
            // long things fall upright
            let (base, long, thin) = if s.x > s.y * 1.6 { (90.0, s.x, s.y) } else { (0.0, s.y, s.x) };
            of.grow((0.85 / long.max(0.1)).min(0.55 / thin.max(0.1)));
            self.items.push(Item { of: of.hidden(), kind: kinds[n], base, ..Item::default() });
        }
        self.queue = (0..TOTAL).collect();
        self.dust = puffs(k, 12, Color::new(0.8, 0.8, 0.82, 0.7), 13, BIN, [0.4, 0.5, 0.3, 0.0]);
        self.since = 9.0;
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let done = self.done();
        self.clock += i.dt;
        self.since += i.dt;
        self.dust.tick(i.dt);
        less(&mut self.flash, i.dt * 4.0);
        self.head.tick(k, i.dt, if done { "ALL SORTED" } else { "CLICK TO FLIP THE FLAP" });
        if i.pressed && !done { (self.side, self.flash) = (-self.side, 1.0); CLICK.play(0.45); }
        self.flap.aim(towards(self.flap.angle(), self.side * LEAN, 700.0 * i.dt));
        self.flap.stretch(1.0 + self.flash * 0.4, 1.0);
        for b in &mut self.bins {
            less(&mut b.bump, i.dt * 4.0);
            less(&mut b.shakes, i.dt * 2.2);
            b.of.put(v2(BIN.x * b.side, BIN.y) + shake(b.shakes, self.clock, 0.1));
            b.of.stretch(1.0 + b.bump * 0.12, 1.0 - b.bump * 0.06);
        }
        if self.since >= 0.3 && !self.items.iter().any(|i| matches!(i.is, Is::Waits | Is::Falls)) {
            if let Some(n) = self.queue.pop_front() { let i = &mut self.items[n]; i.of.put(START); i.of.aim(i.base); i.of.order(6); i.of.on(true); i.go(Is::Waits); }
        }
        for n in 0..TOTAL {
            let it = &mut self.items[n];
            if matches!(it.is, Is::Queued | Is::Stored) { continue; }
            it.t += i.dt;
            let after = |time: f32| (it.t / time).min(1.0);
            match it.is {
                Is::Waits => { it.of.paint(Color::WHITE.alpha(after(0.15))); it.of.put(START + v2((it.t * 40.0).sin() * 0.015, 0.0)); if it.t >= 0.25 { it.of.put(START); it.go(Is::Falls); } }
                Is::Falls => {
                    it.of.put(v2(0.0, (it.of.at().y - 2.1 * i.dt).max(DECIDES)));
                    if it.of.at().y <= DECIDES { (it.side, self.since) = (self.side, 0.0); it.of.order(9); it.go(Is::Along); }
                }
                Is::Along => { let s = after(0.26); it.of.put(Vector2::lerp(it.from, flap_end(it.side), s * s)); it.of.aim(it.base + it.side * LEAN * s); if s >= 1.0 { it.go(Is::Flies); } }
                Is::Flies => {
                    let s = after(0.32);
                    it.of.put(Vector2::lerp(it.from, v2(BIN.x * it.side, MOUTH), s) + v2(0.0, 1.2 * s * (1.0 - s)));
                    it.of.aim(it.base + it.side * (LEAN + 70.0 * s));
                    if s >= 1.0 { it.of.order(6); it.go(Is::Sinks); }
                }
                Is::Sinks => { let s = after(0.16); it.of.put(Vector2::lerp(it.from, v2(it.from.x, BIN.y + 0.05), s)); if s >= 1.0 { self.land(k, n); } }
                Is::Back => {
                    let s = after(0.65);
                    it.of.put(Vector2::lerp(it.from, START + v2(0.0, 0.3), s) + v2(0.0, 4.0 * s * (1.0 - s)));
                    it.of.aim(it.base - 360.0 * s * it.side);
                    it.of.paint(Color::WHITE.alpha(1.0 - ((s - 0.75) * 4.0).clamp(0.0, 1.0)));
                    if s >= 1.0 { it.is = Is::Queued; it.of.on(false); self.queue.push_back(n); }
                }
                _ => {}
            }
        }
    }
    fn progress(&self) -> f32 { self.stored() as f32 / TOTAL as f32 }
    fn done(&self) -> bool { self.stored() == TOTAL }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.pause -= dt;
        let wrong = self.items.iter().any(|i| i.is == Is::Falls && i.of.at().y < 0.9 && self.bins[i.kind].side != self.side);
        if wrong && self.pause <= 0.0 { self.pause = 0.4; }
        (v2(0.0, -1.0), self.pause > 0.3)
    }
}
#[test]
fn boxes_that_lie_on_each_other() {
    let b = |x, y, a| Turned::new(v2(x, y), a, v2(1.0, 0.2));
    assert!(b(0.0, 0.0, 0.0).meets(&b(0.0, 0.9, 90.0)));
    assert!(!b(0.0, 0.0, 0.0).meets(&b(0.0, 0.5, 0.0)));
    assert!(!b(0.0, 0.0, 45.0).meets(&b(0.0, 0.7, 45.0)) && b(0.0, 0.0, 45.0).meets(&b(0.0, 0.7, -45.0)));
    assert!(b(0.0, 0.0, 30.0).holds(to(30.0) * 0.9) && !b(0.0, 0.0, 30.0).holds(to(60.0) * 0.9));
}
#[test]
fn a_heap_can_always_be_cleared() {
    let mut d = dice(11);
    let mut covered = 0;
    for _ in 0..300 {
        let h = heap(&mut |a, b| a + (b - a) * d(1000) as f32 / 1000.0);
        let mut ranks = h.map(|p| p.2);
        ranks.sort();
        assert_eq!(ranks, [0, 1, 2, 3, 4]);
        let boxes = h.map(|(at, a, _)| Turned::new(at, a, v2(LONG * 0.45, 0.16)));
        covered += (0..COUNT).filter(|i| (0..COUNT).any(|j| h[j].2 > h[*i].2 && boxes[*i].meets(&boxes[j]))).count();
    }
    assert!(covered >= 880, "{covered}");
}
#[test]
fn the_flap_leads_over_the_bins() { assert!(flap_end(1.0).x > 0.8 && flap_end(-1.0).x < -0.8 && (flap_end(1.0).x - BIN.x).abs() < 1.2); }
