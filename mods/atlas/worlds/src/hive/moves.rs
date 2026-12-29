//! What moves in the Amberhive: bees fly about their rooms and make way for players, machines run, candles flicker in the draught of whoever walks past.
use super::*;
use atlas_base::props;
use crate::air::Dice;
use life::{drawn, glow, piece};
use steps::{moving, sight};

const BEES: usize = 12;
/// How near one comes before a bee makes way.
const SHY: f32 = 1.65;
const DRAUGHT: f32 = 2.0;
/// Pictures a second.
const PACE: [(&str, f32); 5] = [("bellows_big", 5.0), ("nectar_press", 6.0), ("wax_cauldron", 5.0), ("glow_rack", 3.0), ("dance_floor", 4.0)];
struct Bee { r: Gc<SpriteRenderer>, t: Gc<Transform>, room: usize, at: Vector2, to: Vector2, speed: f32, phase: f32, wait: f32, wing: usize, flip: bool, shown: bool }
struct Machine { r: Gc<SpriteRenderer>, at: Vector2, pictures: Vec<Gc<Sprite>>, pace: f32, phase: f32, shown: Cell<usize> }
struct Candle { flame: Gc<SpriteRenderer>, t: Gc<Transform>, halo: Gc<SpriteRenderer>, feet: Vector2, phase: f32, draught: Cell<(f32, f32)>, shown: Cell<(f32, f32)>, step: Cell<i32> }
/// `todo`: furniture with candles that has no picture yet.
struct State { bees: RefCell<Vec<Bee>>, wings: [Held<Sprite>; 2], machines: RefCell<Vec<Machine>>, candles: RefCell<Vec<Candle>>, todo: RefCell<Vec<usize>> }
static S: MainCell<State> = MainCell::new(State { bees: RefCell::new(Vec::new()), wings: [const { Held::new(Sprite::NULL) }; 2], machines: RefCell::new(Vec::new()), candles: RefCell::new(Vec::new()), todo: RefCell::new(Vec::new()) });
static F: Feature = Feature::new("hive moves", |d| d.hive.is_some(), built, || { S.bees.borrow_mut().clear(); S.machines.borrow_mut().clear(); S.candles.borrow_mut().clear(); S.todo.borrow_mut().clear(); });
pub fn start() { place::add(&F) }
fn built() {
    let d = place::map();
    for (i, w) in S.wings.iter().enumerate() { w.set(art::task(&format!("task_hive_bee_{i}.png"), 120.0, v2(0.5, 0.3))); }
    if S.wings.iter().all(|w| w.get().alive()) { bees(&d); }
    let Some(h) = &d.hive else { return };
    let mut machines = Vec::new();
    for (kind, n) in h.moving.iter() {
        let pictures: Vec<Sprite> = (0..*n).map(|k| art::task(&format!("task_hive_anim_{kind}_{k}.png"), 120.0, Vector2::ZERO)).collect();
        if pictures.is_empty() || !pictures.iter().all(|p| p.alive()) { continue; }
        let pace = PACE.iter().find(|p| p.0 == kind).map_or(5.0, |p| p.1);
        machines.extend(props::of_kind(kind).into_iter().map(|(_, r, at)| Machine { r: Gc::new(r), at, pictures: pictures.iter().map(|p| Gc::new(*p)).collect(), pace, phase: air::any(0.0, *n as f32), shown: Cell::new(usize::MAX) }));
    }
    *S.machines.borrow_mut() = machines;
    *S.todo.borrow_mut() = ["candle_rack", "queen_throne"].iter().flat_map(|k| props::of_kind(k)).map(|p| p.0).collect();
}
/// In twelve rooms, the same ones for everybody.
fn bees(d: &Def) {
    let mut dice = Dice::new(4711);
    let mut rooms: Vec<(usize, f64)> = d.rooms.iter().enumerate().filter(|r| r.1.area.len() > 2).map(|r| (r.0, dice.unit())).collect();
    rooms.sort_by(|a, b| a.1.total_cmp(&b.1));
    *S.bees.borrow_mut() = rooms.iter().take(BEES).map(|(room, _)| {
        let r = place::sprite(super::S.root.get(), "Atlas_HiveBee", 0, S.wings[0].get(), Vector3::ZERO);
        place::mask(r);
        r.set_enabled(false);
        let (speed, phase) = (0.8 + dice.unit() as f32 * 0.6, dice.unit() as f32 * 10.0);
        let mut unit = || dice.unit() as f32;
        let area = &d.rooms[*room].area;
        let (at, to) = (somewhere(area, &mut unit), somewhere(area, &mut unit));
        Bee { r: Gc::new(r), t: Gc::new(r.transform()), room: *room, at, to, speed, phase, wait: 0.0, wing: 0, flip: false, shown: false }
    }).collect();
}
fn somewhere(area: &[Vector2], unit: &mut impl FnMut() -> f32) -> Vector2 {
    let (min, max) = area.iter().fold((area[0], area[0]), |(l, h), p| (v2(l.x.min(p.x), l.y.min(p.y)), v2(h.x.max(p.x), h.y.max(p.y))));
    (0..30).map(|_| { let x = unit(); v2(min.x + x * (max.x - min.x), min.y + unit() * (max.y - min.y)) }).find(|p| inside(area, *p)).unwrap_or((min + max) * 0.5)
}

every_frame! { TICK @8; while { F.live() } {
    stay();
    let (d, dt, t) = (place::map(), engine::delta_time(), engine::time());
    // a bee nobody sees looks up every eighth frame
    let n = engine::frame_count() as usize;
    for (i, b) in S.bees.borrow_mut().iter_mut().enumerate() {
        let dt = if b.shown { dt } else if (i + n) % 8 == 0 { dt * 8.0 } else { continue };
        if b.r.alive() { b.fly(&d.rooms[b.room].area, dt, t); }
    }
    for m in S.machines.borrow().iter().filter(|m| air::on_screen(m.at, 2.5) && m.r.alive()) {
        let k = (t * m.pace + m.phase) as usize % m.pictures.len();
        if m.shown.replace(k) != k { m.r.set_sprite(m.pictures[k].get()); }
    }
    let look = engine::frame_count() % 4 == 0;
    for c in S.candles.borrow().iter().filter(|c| air::on_screen(c.feet, 2.0) && c.t.alive()) { if look { c.feel(); } c.burn(t); }
} }
impl Bee {
    fn fly(&mut self, area: &[Vector2], dt: f32, t: f32) {
        self.shy(area, dt);
        if self.wait > 0.0 { self.wait -= dt; } else {
            let (d, step) = (self.to - self.at, self.speed * dt);
            let far = d.magnitude();
            if far <= step { self.at = self.to; self.to = somewhere(area, &mut || Random::value()); self.wait = air::any(0.0, 1.5); }
            else { self.at = self.at + d * (step / far); if (d.x > 0.0) != self.flip { self.flip = !self.flip; self.r.set_flipX(self.flip); } }
        }
        let on = air::on_screen(self.at, 2.0);
        if on != self.shown { self.shown = on; self.r.set_enabled(on); }
        if !on { return; }
        self.t.set_position(v3(self.at.x + (t * 1.7 + self.phase).sin() * 0.15, self.at.y + 1.1 + (t * 3.1 + self.phase).sin() * 0.12, place::depth(self.at.y - 1.5)));
        let wing = ((t + self.phase) * 16.0) as usize % 2;
        if wing != self.wing { self.wing = wing; self.r.set_sprite(S.wings[wing].get()); }
    }
    /// Out of the way of whoever walks here, but not through a wall.
    fn shy(&mut self, area: &[Vector2], dt: f32) {
        let near: Vec<(Vector2, f32)> = moving().iter().map(|w| (*w, (self.at - *w).magnitude())).filter(|w| w.1 < SHY).collect();
        if near.is_empty() || !sight(self.at) { return; }
        let push = near.iter().filter(|w| place::in_view(w.0, self.at)).fold(Vector2::ZERO, |p, (w, far)| p + if *far < 0.02 { v2(1.0, 0.0) } else { (self.at - *w) * (1.0 / far) } * ((1.0 - far / SHY) * 3.2));
        let strong = push.magnitude();
        if strong <= 0.0 { return; }
        let to = self.at + push * ((3.2 / strong).min(1.0) * dt.min(0.1));
        if inside(area, to) && place::in_view(self.at, to) { self.at = to; }
    }
}

every_frame! { LIGHT @16; while { F.live() && !S.todo.borrow().is_empty() } {
    let d = place::map();
    S.todo.borrow_mut().retain(|i| {
        let (p, r) = (&d.props[*i], props::renderer(*i));
        if !r.alive() || !r.sprite().alive() { return r.alive(); }
        let b = r.bounds();
        let up = b.center.y - b.extents.y + b.extents.y * 2.0 * if p.kind == "queen_throne" { 0.62 } else { 0.75 };
        for k in 0..3 {
            let x = air::lerp(p.foot.0, p.foot.1, (k + 1) as f32 / 4.0);
            let flame = piece("CandleFlame", flame(), v2(x, up), b.center.z - 0.01, v2(0.12, 0.24));
            let halo = piece("CandleHalo", glow(), v2(x, up), b.center.z - 0.009, v2(0.72, 0.62));
            S.candles.borrow_mut().push(Candle { flame: Gc::new(flame), t: Gc::new(flame.transform()), halo: Gc::new(halo), feet: v2(x, p.base), phase: *i as f32 * 2.7 + k as f32 * 1.9, draught: Cell::new((0.0, 0.0)), shown: Cell::new((-1.0, 99.0)), step: Cell::new(-1) });
        }
        false
    });
} }
fn flame() -> Sprite { drawn(104, 24, 40, |x, y| { let w = air::lerp(0.7, 0.03, (y + 1.0) * 0.5); Color::new(1.0, 1.0, 0.7 + 0.3 * (1.0 - y), ((1.0 - x.abs() / w) * 4.0).clamp(0.0, 1.0) * ((1.0 - y.abs()) * 5.0).clamp(0.0, 1.0)) }) }
/// How strong the draught of these walkers is here, and to which side it blows.
fn draught(feet: Vector2, walk: impl Iterator<Item = Vector2>) -> (f32, f32) { walk.fold((0.0, 0.0), |(s, to), w| { let k = 1.0 - (w - feet).magnitude() / DRAUGHT; if k < 0.0 { (s, to) } else { (s.max(k), to + if feet.x >= w.x { k } else { -k }) } }) }
impl Candle {
    fn feel(&self) {
        let l = moving();
        let near = l.iter().copied().filter(|w| (*w - self.feet).sqr_magnitude() <= DRAUGHT * DRAUGHT);
        let mut near = near.peekable();
        let seen = near.peek().is_some() && sight(self.feet);
        self.draught.set(if seen { draught(self.feet, near.filter(|w| place::in_view(*w, self.feet))) } else { (0.0, 0.0) });
    }
    fn burn(&self, t: f32) {
        let now @ (d, to) = self.draught.get();
        let k = 1.0 + 0.055 * (t * 9.0 + self.phase).sin() + d * 0.25 * (t * 34.0 + self.phase).sin();
        self.t.set_localScale(v3(0.12 / k, 0.24 * k, 1.0));
        let old = self.shown.replace(now);
        if old.1 != to { self.t.set_localRotation(Quaternion::euler_z(to * -24.0)); }
        if old.0 != d { self.flame.set_color(Color::new(1.0, 0.77, 0.24, 0.88 - d * 0.18)); }
        let step = (0.16 * k * 255.0).round() as i32;
        if self.step.replace(step) != step { self.halo.set_color(Color::new(1.0, 0.6, 0.12, 0.16 * k)); }
    }
}
#[cfg(test)]
#[test]
fn candles_lean_away() {
    let w = |l: &[Vector2]| draught(v2(0.0, 0.0), l.iter().copied());
    assert_eq!((w(&[]), w(&[v2(-1.0, 0.0)]), w(&[v2(1.0, 0.0)]), w(&[v2(3.0, 0.0)])), ((0.0, 0.0), (0.5, 0.5), (0.5, -0.5), (0.0, 0.0)));
}
