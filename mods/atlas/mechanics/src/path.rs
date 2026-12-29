//! Follow a line without letting go: the stars of a constellation, or the marker along the patrol on the trail map.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const SKY: Vector2 = v2(0.9, -0.05);
const R: f32 = 2.1;
const SNAP: f32 = 0.26;
static SHAPES: [[Vector2; 5]; 4] = [
    [v2(-1.0, 0.6), v2(-0.4, 0.1), v2(0.2, 0.35), v2(0.7, -0.3), v2(1.1, 0.4)], [v2(-0.9, -0.6), v2(-0.5, 0.5), v2(0.0, -0.1), v2(0.5, 0.6), v2(0.9, -0.5)],
    [v2(-1.0, 0.0), v2(-0.3, 0.6), v2(0.4, 0.5), v2(0.8, -0.2), v2(0.1, -0.7)], [v2(-0.8, 0.7), v2(-0.8, -0.3), v2(0.0, -0.6), v2(0.6, 0.0), v2(1.0, 0.7)],
];
/// Is there room for another star, away from the shape and from the other strangers?
fn room(p: Vector2, shape: &[Vector2], others: &[Vector2]) -> bool {
    shape.iter().all(|s| s.distance(p) >= 0.5) && others.iter().all(|s| s.distance(p) >= 0.45) && shape.windows(2).all(|w| kit::to_segment(p, w[0], w[1]) >= 0.4)
}
#[derive(Default)]
pub struct Constellation { shape: Vec<Vector2>, others: Vec<Vector2>, fixed: Vec<Gc<LineRenderer>>, live: Gc<LineRenderer>, at: Option<usize>, #[cfg(feature = "play")] script: kit::Script }
impl Constellation { fn again(&mut self) { for l in self.fixed.drain(..) { UObject::Destroy(l.gameObject()); } self.at = None; self.live.set_enabled(false); } }
impl Mechanic for Constellation {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let star = |p: Vector2, order: i32, by: f32| grow(k.sprite(root, "task_star.png", p, order).transform(), by);
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        grow(k.sprite(root, "task_sky.png", SKY, 1).transform(), R * 2.0 / 4.4);
        let shape = &SHAPES[pick(SHAPES.len())];
        let (by, x) = (roll(1.2, 1.45), to(roll(-25.0, 25.0)));
        self.shape = shape.iter().map(|p| SKY + v2(p.x * x.x - p.y * x.y, p.x * x.y + p.y * x.x) * by).collect();
        let card = v2(-2.55, 1.2);
        grow(k.sprite(root, "task_card.png", card, 2).transform(), 0.8);
        let line = k.line(root, Color::rgb(0.3, 0.3, 0.4), 0.035, 3, shape.len() as i32);
        for (i, p) in shape.iter().enumerate() { let p = card + *p * 0.55; kit::point(line, i as i32, p, 3); star(p, 4, 0.3); }
        for _ in 0..400 {
            let p = SKY + Random::insideUnitCircle() * (R - 0.3);
            if self.others.len() < 10 && room(p, &self.shape, &self.others) { self.others.push(p); }
        }
        for p in self.shape.iter().chain(&self.others) { star(*p, 3, 0.5); }
        self.live = Gc::new(k.line(root, Color::new(1.0, 0.95, 0.6, 0.8), 0.05, 5, 2));
        self.live.set_enabled(false);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.done() { return; }
        if i.pressed && i.at.distance(self.shape[0]) < SNAP { self.again(); self.at = Some(0); self.live.set_enabled(true); }
        let Some(n) = self.at else { return };
        if !i.down { return self.again(); }
        let next = self.shape[n + 1];
        kit::point(self.live.get(), 0, self.shape[n], 5);
        kit::point(self.live.get(), 1, i.at, 5);
        if i.at.distance(next) < SNAP {
            let l = k.line(k.root.get(), Color::rgb(1.0, 0.95, 0.6), 0.06, 4, 2);
            kit::point(l, 0, self.shape[n], 4);
            kit::point(l, 1, next, 4);
            self.fixed.push(Gc::new(l));
            self.at = Some(n + 1);
            if self.done() { self.live.set_enabled(false); }
        } else if self.others.iter().chain(&self.shape[n + 2..]).any(|p| i.at.distance(*p) < SNAP * 0.8) { self.again(); }
    }
    fn progress(&self) -> f32 { self.at.unwrap_or(0) as f32 / 4.0 }
    fn done(&self) -> bool { self.at == Some(4) }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { self.script.path(&self.shape, 0.35).wait(Vector2::ZERO, 0.3); }
        self.script.next(dt)
    }
}

#[derive(Default)]
pub struct Patrol { way: Vec<Vector2>, flags: Vec<Gc<SpriteRenderer>>, marker: Gc<Transform>, at: usize, drag: bool, #[cfg(feature = "play")] script: kit::Script }
impl Patrol { fn paint(&self) { self.flags[self.at].set_color(Color::rgb(0.5, 1.0, 0.5)); } }
impl Mechanic for Patrol {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_trailmap.png", Vector2::ZERO, 0);
        self.way = (0..6).map(|i| v2(-2.6 + i as f32 * 1.05, if i % 2 == 0 { 1.0 } else { -1.0 } * roll(0.4, 1.5))).collect();
        let line = k.line(root, Color::rgb(0.55, 0.38, 0.22), 0.2, 1, 6);
        for (i, p) in self.way.iter().enumerate() {
            kit::point(line, i as i32, *p, 1);
            let f = k.sprite(root, "task_flag.png", *p + v2(0.12, 0.35), 2);
            grow(f.transform(), 0.7);
            self.flags.push(Gc::new(f));
        }
        self.marker = Gc::new(k.sprite(root, "task_marker.png", self.way[0], 4).transform());
        k.text(root, v2(0.0, 2.2), "PATROL ROUTE", 2.2, Color::rgb(0.3, 0.22, 0.12), 3);
        self.paint();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if self.done() { return; }
        self.drag |= i.pressed && i.at.distance(at(self.marker.get())) < 0.45;
        self.drag &= i.down;
        if !self.drag { return; }
        if self.way.windows(2).all(|w| kit::to_segment(i.at, w[0], w[1]) > 0.32) { self.drag = false; return put(self.marker.get(), self.way[self.at]); }
        put(self.marker.get(), i.at);
        if i.at.distance(self.way[self.at + 1]) < 0.3 { self.at += 1; self.paint(); }
    }
    fn progress(&self) -> f32 { self.at as f32 / 5.0 }
    fn done(&self) -> bool { self.at == 5 }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let mut l = vec![at(self.marker.get())];
            l.extend(&self.way[self.at + 1..]);
            self.script.path(&l, 0.3).wait(Vector2::ZERO, 0.3);
        }
        self.script.next(dt)
    }
}
#[test]
fn strangers_keep_away() {
    let s = SHAPES[0].map(|p| p * 1.3);
    assert!(!room(s[0], &s, &[]) && !room(Vector2::lerp(s[0], s[1], 0.5), &s, &[]) && room(v2(0.0, -1.5), &s, &[]) && !room(v2(0.0, -1.5), &s, &[v2(0.1, -1.6)]));
}
