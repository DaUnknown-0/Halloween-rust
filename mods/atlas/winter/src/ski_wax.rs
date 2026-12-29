//! Wax the ski in three lanes from tip to tail, then scrape it off in one long pull.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const LANES: usize = 3;
const Y: f32 = -0.25;
const TIP: f32 = -2.35;
const TAIL: f32 = 2.85;
/// How far one may be behind the edge and still go on from there.
const REACH: f32 = 0.45;
const SLACK: f32 = 0.25;
const WAX: Vector2 = v2(-2.6, 1.0);
const SCRAPER: Vector2 = v2(-2.75, Y + 0.05);
const COLOR: Color = Color::new(0.45, 0.7, 1.0, 0.78);
/// The rows of the picture that belong to a lane.
const ROWS: [(i32, i32); LANES] = [(46, 75), (29, 46), (0, 29)];
fn lane(i: usize) -> f32 { Y + (1.0 - i as f32) * 0.17 }
/// How far something is worked on, from the tip to the tail. One has to go on where it ends.
#[derive(Clone, Copy)]
struct Edge(f32);
impl Default for Edge { fn default() -> Self { Edge(TIP) } }
impl Edge {
    /// By how much it went on.
    fn go(&mut self, from: f32, to: f32) -> f32 { if from > self.0 + REACH || to <= self.0 { return 0.0; } let old = self.0; self.0 = to.min(TAIL); self.0 - old }
    fn ended(self) -> bool { self.0 >= TAIL - SLACK }
    fn part(self) -> f32 { part(self.0, TIP, TAIL) }
}
#[derive(Default)]
pub struct SkiWax { ski: Thing, wax: Thing, scraper: Thing, shine: Thing, lanes: Vec<Cut>, shavings: Puffs, head: Head, lane: usize, edge: Edge, scraped: Edge, holds: bool, clock: f32, since: f32, done: bool, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl SkiWax {
    fn show(&mut self, i: usize, from: f32, to: f32) { let c = &mut self.lanes[i]; let (a, b) = (c.column(from), c.column(to)); c.show(a, b, ROWS[i].0, ROWS[i].1); }
    fn tick_wax(&mut self, i: Input) {
        if i.pressed && i.at.distance(self.wax.at()) < 0.7 { self.holds = true; }
        self.holds &= i.down;
        if !self.holds { return; }
        let on = (i.at.y - Y).abs() < 0.6 && i.at.x > TIP - 0.6 && i.at.x < TAIL + 0.4;
        let from = self.wax.at();
        let to = Vector2::lerp(from, v2(i.at.x, if on { lane(self.lane) } else { i.at.y }), i.dt * 22.0);
        self.wax.put(to);
        self.wax.aim(if on { (self.clock * 30.0).sin() * 4.0 } else { 0.0 });
        if !on || (from.y - Y).abs() >= 0.6 { return; }
        let more = self.edge.go(from.x, to.x);
        if more <= 0.0 { return; }
        if more > 0.01 && Random::value() < 0.3 { burst(&mut self.shavings, to, 30.0, 0.03); }
        if !self.edge.ended() { return self.show(self.lane, TIP, self.edge.0); }
        self.show(self.lane, TIP, TAIL);
        CLICK.play(0.4);
        self.lane += 1;
        self.edge = Edge::default();
        if self.lane == LANES { self.holds = false; self.wax.on(false); self.scraper.on(true); }
    }
    fn tick_scraper(&mut self, k: &Kit, i: Input) {
        if i.pressed && i.at.distance(self.scraper.at()) < 0.7 { self.holds = true; }
        if self.holds && i.down {
            let from = self.scraper.at();
            let to = Vector2::lerp(from, v2(i.at.x.clamp(TIP - 0.4, TAIL + 0.2), Y + 0.05), i.dt * 22.0);
            self.scraper.put(to);
            self.scraper.aim(-12.0);
            let more = self.scraped.go(from.x, to.x);
            if more <= 0.0 { return; }
            if more > 0.01 { burst(&mut self.shavings, v2(self.scraped.0, Y + roll(-0.25, 0.25)), 60.0, 0.03); }
            if self.scraped.ended() {
                for l in &mut self.lanes { l.of.on(false); }
                (self.done, self.holds) = (true, false);
                POP.play(0.5);
                return self.head.fresh();
            }
        } else {
            if core::mem::take(&mut self.holds) {
                self.scraper.aim(0.0);
                if self.scraped.0 > TIP + 0.8 { self.errors += 1; self.scraped = Edge::default(); SPARK.play(0.45); self.head.note(k, "KEEP IT IN ONE PULL", 1.4); }
            }
            if self.scraped.0 <= TIP { self.scraper.put(Vector2::lerp(self.scraper.at(), SCRAPER, i.dt * 6.0)); }
        }
        for n in 0..LANES { self.show(n, self.scraped.0, TAIL); }
    }
}
impl Mechanic for SkiWax {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let ski = v2(0.05, Y);
        self.head = Head::new(k, MUSEUM, "task_skiwax_scene.png", "RUB THE WAX FROM TIP TO TAIL");
        k.sprite(root, "task_skiwax_bench.png", v2(0.0, -0.78), 1);
        shadow(k, root, WAX + v2(0.05, -0.34), 1.0, 0.12, 1, 0.3);
        pill(k, root, WAX - v2(0.0, 0.25), v2(1.0, 0.14), Color::rgb(0.62, 0.42, 0.25), 2, 0.05);
        self.ski = thing(k, "task_skiwax_ski.png", ski, 2);
        self.lanes = (0..LANES).map(|_| Cut::around(k, root, "task_skiwax_gloss.png", ski, 3, COLOR)).collect();
        self.shine = Thing::new(plate_of(k, root, v2(TIP, Y), v2(0.3, 0.66), Color::WHITE.alpha(0.75), 4, Form::soft(0.15))).hidden();
        self.shine.aim(-20.0);
        self.wax = thing(k, "task_skiwax_wax.png", WAX, 6);
        self.scraper = thing(k, "task_skiwax_scraper.png", SCRAPER, 6).hidden();
        self.shavings = puffs(k, 16, COLOR, 5, WAX, [0.15, -0.45, 0.09, 0.0]);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.shavings.tick(i.dt);
        self.head.tick(k, i.dt, if self.done { "READY TO RIDE" } else if self.lane < LANES { "RUB THE WAX FROM TIP TO TAIL" } else { "SCRAPE IN ONE LONG PULL" });
        if self.done {
            self.since += i.dt;
            self.shine.on(self.since < 1.2);
            self.shine.put(v2(lerp(TIP - 0.3, TAIL + 0.3, (self.since / 0.8).min(1.0)), Y));
            self.scraper.put(Vector2::lerp(self.scraper.at(), v2(TAIL + 0.2, 1.1), i.dt * 4.0));
        } else if self.lane < LANES { self.tick_wax(i); } else { self.tick_scraper(k, i); }
    }
    fn progress(&self) -> f32 { if self.lane < LANES { 0.6 * (self.lane as f32 + self.edge.part()) / LANES as f32 } else { 0.6 + 0.4 * self.scraped.part() } }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let (y, from, s) = (lane(self.lane), self.wax.at(), &mut self.script);
            let (a, b, c) = (v2(TIP - 0.1, y), v2(TAIL + 0.1, y), v2(TAIL + 0.15, Y));
            if self.lane < LANES { s.wait(from, 0.1).part(from, from, 0.06, true).part(from, a, 0.45, true).part(a, a, 0.3, true).part(a, b, 0.8, true).part(b, b, 0.3, true).wait(b, 0.05); }
            else { s.wait(SCRAPER, 0.3).part(SCRAPER, SCRAPER, 0.08, true).part(SCRAPER, c, 0.9, true).part(c, c, 0.3, true).wait(c, 0.2); }
        }
        self.script.next(dt)
    }
}
#[test]
fn one_goes_on_where_it_ends() {
    let mut e = Edge::default();
    assert_eq!(e.go(0.5, 0.8), 0.0);
    assert!((e.go(TIP - 0.1, 0.0) + TIP).abs() < 1e-6);
    assert_eq!((e.go(0.0, -0.5), e.go(1.0, 1.2)), (0.0, 0.0));
    assert!(!e.ended() && e.go(0.4, 9.0) == TAIL && e.ended() && e.part() == 1.0);
    assert_eq!((ROWS[2].0, ROWS[0].1), (0, 75));
}
