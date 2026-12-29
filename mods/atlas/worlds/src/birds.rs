//! Forest: small flocks sit beside the paths. They fly up above the trees when somebody comes by, and one sees that from far away, also in the dark.
use crate::air::{self, Dice};
use crate::lanterns::beside;
use atlas_base::prelude::*;

const NEAR: f32 = 2.0;
const FLIGHT: f32 = 2.6;
const AWAY: f32 = 35.0;
const Z: f32 = -5.0;
pub static WINGS: Cue = Cue::stored(&maps::STORE, "sfx_whoosh");
struct Bird { by: Vector2, phase: f32, hop: Cell<f32>, sits: Gc<SpriteRenderer>, sits_t: Gc<Transform>, flies: Gc<SpriteRenderer>, flies_t: Gc<Transform> }
/// `since`: negative while they sit.
struct Flock { path: Vector2, perch: Vector2, away: Vector2, since: Cell<f32>, flying: Cell<bool>, birds: Vec<Bird> }
static ALL: MainCell<RefCell<Vec<Flock>>> = MainCell::new(RefCell::new(Vec::new()));
static F: Feature = Feature::new("birds", |d| d.key == "wald" && options::BIRDS.get(), built, || ALL.borrow_mut().clear());
pub fn start() { place::add(&F) }

fn built() {
    WINGS.warm();
    let holder = air::group("Atlas_Birds", place::SHORT);
    let mut dice = Dice::new(5150);
    let part = |name: String, s: Sprite, at: Vector3| { let r = place::sprite(holder, &name, place::SHORT, s, at); r.transform().set_localScale(Vector3::ONE * 0.9); r };
    let l = place::map().trees.iter().enumerate().step_by(2).map(|(i, t)| {
        let perch = beside(t, &mut dice, 0.75);
        let a = dice.range(0.0, std::f32::consts::TAU);
        let birds = (0..5).map(|k| {
            let by = v2(dice.range(-0.55, 0.55), dice.range(-0.22, 0.22));
            let (phase, p) = (dice.range(0.0, 6.0), perch + by);
            let sits = part(format!("Atlas_Bird_Sit_{i}_{k}"), sitting(), v3(p.x, p.y, p.y / 1000.0 - 0.02));
            place::mask(sits);
            sits.set_flipX(dice.unit() < 0.5);
            let flies = part(format!("Atlas_Bird_Fly_{i}_{k}"), flying(), v3(p.x, p.y, Z));
            flies.set_sortingOrder(30);
            flies.set_enabled(false);
            Bird { by, phase, hop: Cell::new(0.0), sits: Gc::new(sits), sits_t: Gc::new(sits.transform()), flies: Gc::new(flies), flies_t: Gc::new(flies.transform()) }
        }).collect();
        Flock { path: t.at, perch, away: v2(a.cos(), a.sin() * 0.5 + 0.9).normalized(), since: Cell::new(-1.0), flying: Cell::new(false), birds }
    }).collect();
    *ALL.borrow_mut() = l;
}
every_frame! { LOOK @4; while { F.live() && !frame::meeting() } {
    let (now, all) = (engine::time(), frame::all());
    let near = |a: Vector2, b: Vector2| (a - b).sqr_magnitude() < NEAR * NEAR;
    for f in ALL.borrow().iter().filter(|f| f.since.get() < 0.0) { if all.iter().any(|p| !p.dead && !p.in_vent && (near(p.at, f.path) || near(p.at, f.perch))) { f.up(now); } }
} }
// In every frame only while one sees a flock or it is in the air
every_frame! { TICK @8; while { F.live() } {
    let now = engine::time();
    for f in ALL.borrow().iter() {
        let t = now - f.since.get();
        if f.since.get() < 0.0 { if air::on_screen(f.perch, 1.0) { stay(); f.hop(now); } }
        else if f.flying.get() { stay(); if t < FLIGHT { f.fly(t, now); } else { f.flying.set(false); f.each(|b| b.flies.set_enabled(false)); } }
        else if t >= FLIGHT + AWAY { f.since.set(-1.0); f.each(|b| b.sits.set_enabled(true)); }
    }
} }
impl Flock {
    fn each(&self, f: impl Fn(&Bird)) { self.birds.iter().filter(|b| b.sits.alive() && b.flies.alive()).for_each(f) }
    fn up(&self, now: f32) {
        self.since.set(now);
        self.flying.set(true);
        TICK.wake();
        self.each(|b| { b.sits.set_enabled(false); b.flies.set_enabled(true); });
        self.fly(0.0, now);
        if frame::me().is_some_and(|m| (m.at - self.perch).sqr_magnitude() < 196.0) { WINGS.play(air::volume(self.perch, 0.3, 0.05, 14.0)); }
    }
    fn hop(&self, now: f32) {
        self.each(|b| {
            let hop = ((now * 2.3 + b.phase * 3.0).sin() - 0.85).max(0.0) * 0.35;
            if b.hop.replace(hop) == hop { return; }
            let p = self.perch + b.by;
            b.sits_t.set_position(v3(p.x, p.y + hop, p.y / 1000.0 - 0.02));
        });
    }
    fn fly(&self, t: f32, now: f32) {
        let u = t / FLIGHT;
        let size = 0.9 * (0.55 + 0.45 * u);
        let c = Color::new(0.86, 0.87, 0.93, ((1.0 - u) * 2.2).min(1.0));
        for (k, b) in self.birds.iter().enumerate().filter(|(_, b)| b.flies.alive()) {
            let t = (t - k as f32 * 0.07).max(0.0);
            let to = (self.away + v2(b.by.x * 0.6, b.by.y)).normalized();
            let p = self.perch + b.by + to * (t * 2.6 + t * t * 1.4);
            if !air::on_screen(p, 1.0) { continue; }
            b.flies_t.set_position(v3(p.x, p.y, Z));
            b.flies_t.set_localScale(v3(size.copysign(to.x), size * (0.35 + 0.65 * ((now + b.phase) * 22.0).sin().abs()), 1.0));
            b.flies.set_color(c);
        }
    }
}

fn sitting() -> Sprite {
    air::drawn(30, 32, 32, v2(0.5, 0.5), 100.0, |x, y| {
        let (x, y) = (x.floor(), y.floor());
        let round = |cx: f32, cy: f32, rx: f32, ry: f32| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0;
        let (body, head) = (round(14.0, 11.0, 9.0, 6.5), round(22.0, 17.0, 4.2, 4.2));
        if (25.0..=29.0).contains(&x) && (y - 17.0).abs() <= (29.0 - x) * 0.45 { return Color::rgb(0.902, 0.667, 0.235); }
        if head && (x - 23.5).abs() < 1.0 && (y - 18.0).abs() < 1.0 { return Color::rgb(0.98, 0.98, 0.98); }
        if body && y < 9.7 && x > 11.3 { return Color::rgb(0.588, 0.471, 0.373); }
        if body || head || ((2.0..=7.0).contains(&x) && y >= 10.0 && y <= 13.0 + (7.0 - x) * 0.5) { return Color::rgb(0.275, 0.216, 0.188); }
        if (x == 12.0 || x == 16.0) && (2.0..5.0).contains(&y) { Color::rgb(0.235, 0.196, 0.157) } else { Color::CLEAR }
    })
}
/// White with a dark rim: seen before trees and before the dark.
fn flying() -> Sprite {
    air::drawn(31, 48, 32, v2(0.5, 0.5), 100.0, |x, y| {
        let (a, x, y) = ((x - 24.0).abs(), x - 24.0, y - 0.5);
        let wing = (y - (15.0 + (a / 23.0 * std::f32::consts::PI).sin() * 9.0 - a * 0.15)).abs();
        let thick = air::lerp(3.4, 0.8, (a / 23.0).min(1.0));
        let body = |rx: f32, ry: f32| (x / rx).powi(2) + ((y - 14.0) / ry).powi(2) <= 1.0;
        if (a <= 23.0 && wing <= thick) || body(2.6, 4.2) { Color::WHITE } else if (a <= 23.5 && wing <= thick + 1.3) || body(3.9, 5.5) { Color::rgb(0.098, 0.086, 0.118) } else { Color::CLEAR }
    })
}
