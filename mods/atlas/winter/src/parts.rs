//! What the second half of the winter games shares: things that move, cut pictures, streams, bars, lamps, levers and sparks.
use crate::shapes::{sign, *};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;

pub const ICE: Color = Color::rgb(0.82, 0.93, 1.0);
pub const LAMP_OFF: Color = Color::rgb(0.22, 0.22, 0.25);
pub const LAMP_GO: Color = Color::rgb(0.45, 1.0, 0.5);
pub const LAMP_NEXT: Color = Color::rgb(1.0, 0.85, 0.3);
pub const LAMP_BAD: Color = Color::rgb(1.0, 0.3, 0.22);
pub const WOOD: Color = Color::rgb(0.5, 0.32, 0.18);
pub const CREAM: Color = Color::rgb(1.0, 0.97, 0.88);
pub const GREEN: Color = Color::rgb(0.4, 0.88, 0.42);

/// Counts something down to 0.
pub fn less(v: &mut f32, by: f32) { *v = (*v - by).max(0.0) }
pub fn shake(left: f32, clock: f32, wide: f32) -> Vector2 { if left <= 0.0 { Vector2::ZERO } else { v2((clock * 70.0).sin(), (clock * 53.0).cos() * 0.5) * wide * left } }
pub fn shuffled(n: usize) -> Vec<usize> { let mut l: Vec<usize> = (0..n).collect(); shuffle(&mut l, &mut pick); l }
/// How far a lever leans to the left when it points at the mouse, 0 is upright.
pub fn lever_angle(pivot: Vector2, mouse: Vector2) -> f32 { kit::turn(90.0, angle(mouse - pivot)) }
pub fn lever_tip(pivot: Vector2, long: f32, lean: f32) -> Vector2 { pivot + to(90.0 + lean) * long }
/// 1 for the part `on` of every turn, `clock` counts turns.
pub fn blink(clock: f32, on: f32) -> bool { clock.rem_euclid(1.0) < on }

// ---------------------------------------------------------------------------------------------- the frame

/// The background, behind everything else of the first order.
pub fn backdrop(k: &Kit, file: &str) { if k.has(file) { k.sprite(k.root.get(), file, v2(0.0, -0.03), 1).transform().set_localPosition(v3(0.0, -0.03, -0.005)); } }
/// The words above the game. What went well or wrong stands there for a moment, then again what to do.
#[derive(Default)]
pub struct Head { say: Say, left: f32 }
impl Head {
    /// With the panel, the background and the first words.
    pub fn new(k: &Kit, panel: &str, scene: &str, words: &str) -> Head {
        let root = k.root.get();
        k.sprite(root, panel, Vector2::ZERO, 0);
        backdrop(k, scene);
        Head { say: Say::new(k.text(root, v2(0.0, 2.08), words, 2.3, Color::WHITE, 30)), left: 0.0 }
    }
    pub fn note(&mut self, k: &Kit, words: &'static str, time: f32) { self.say.told(k, words); self.left = time; }
    /// Nothing of it matters any more.
    pub fn fresh(&mut self) { self.left = 0.0 }
    /// `words`: what stands there when nothing happened lately.
    pub fn tick(&mut self, k: &Kit, dt: f32, words: &'static str) { less(&mut self.left, dt); if self.left <= 0.0 { self.say.told(k, words); } }
    pub fn number(&mut self, key: i64, text: impl FnOnce() -> String) { self.say.number(key, text) }
}
pub const WALD: &str = "task_wald_panel.png";
pub const MUSEUM: &str = "task_museum_panel.png";

// ---------------------------------------------------------------------------------------------- things that move

/// A picture, or a group of them, that moves. The game hears of it only when something changed.
#[derive(Default)]
pub struct Thing { t: Gc<Transform>, r: Gc<SpriteRenderer>, z: f32, at: Vector2, angle: f32, size: Vector2, color: Color, on: bool }
impl Thing {
    pub fn of(o: GameObject) -> Thing { let t = o.transform(); let p = t.localPosition(); Thing { t: Gc::new(t), z: p.z, at: p.xy(), size: t.localScale().xy(), color: Color::WHITE, on: true, ..Default::default() } }
    pub fn new(r: SpriteRenderer) -> Thing { Thing { r: Gc::new(r), color: r.color(), ..Thing::of(r.gameObject()) } }
    pub fn hidden(mut self) -> Thing { self.on(false); self }
    pub fn at(&self) -> Vector2 { self.at }
    pub fn angle(&self) -> f32 { self.angle }
    pub fn size(&self) -> f32 { self.size.x }
    pub fn seen(&self) -> bool { self.on }
    pub fn r(&self) -> SpriteRenderer { self.r.get() }
    pub fn o(&self) -> GameObject { self.t.gameObject() }
    pub fn put(&mut self, p: Vector2) { if core::mem::replace(&mut self.at, p) != p { self.t.set_localPosition(p.xy0().with_z(self.z)); } }
    pub fn aim(&mut self, degrees: f32) { if core::mem::replace(&mut self.angle, degrees) != degrees { aim(self.t.get(), degrees); } }
    pub fn stretch(&mut self, x: f32, y: f32) { let s = v2(x, y); if core::mem::replace(&mut self.size, s) != s { stretch(self.t.get(), x, y); } }
    pub fn grow(&mut self, by: f32) { self.stretch(by, by) }
    pub fn paint(&mut self, c: Color) { if core::mem::replace(&mut self.color, c) != c { self.r.set_color(c); } }
    pub fn on(&mut self, on: bool) { if core::mem::replace(&mut self.on, on) != on { self.t.gameObject().SetActive(on); } }
    pub fn order(&mut self, order: i32) { self.r.set_sortingOrder(order); self.z = order as f32 * -0.01; self.t.set_localPosition(self.at.xy0().with_z(self.z)); }
    pub fn gone(&self) { UObject::Destroy(self.t.gameObject()) }
}
/// A picture that turns around a point it does not lie on.
pub fn pivot(k: &Kit, parent: GameObject, file: &str, at: Vector2, off: Vector2, order: i32) -> Thing { let g = k.group(parent, file, at); k.sprite(g, file, off, order); Thing::of(g) }
pub fn thing(k: &Kit, file: &str, at: Vector2, order: i32) -> Thing { Thing::new(k.sprite(k.root.get(), file, at, order)) }
/// The same, held by a point of the picture other than its middle.
pub fn held(k: &Kit, parent: GameObject, file: &str, at: Vector2, order: i32, by: Vector2) -> Thing { Thing::new(k.sprite_at(parent, file, 100.0, at, order, by)) }

pub fn puffs(k: &Kit, count: usize, color: Color, order: i32, from: Vector2, [spread, rise, size, rate]: [f32; 4]) -> Puffs {
    let mut p = Puffs::new(k, k.root.get(), count, color, order);
    (p.from, p.spread, p.rise, p.size, p.rate) = (from, spread, rise, size, rate);
    p
}
/// Many at once: as many as come at this rate in this time.
pub fn burst(p: &mut Puffs, from: Vector2, rate: f32, time: f32) { let before = core::mem::replace(&mut p.rate, rate); p.from = from; p.tick(time); p.rate = before; }

struct Spark { of: Thing, speed: Vector2, left: f32, life: f32, weight: f32, spin: f32, grow: f32 }
/// Things that fly, fall and fade, each with its own weight.
#[derive(Default)]
pub struct Sparks(Vec<Spark>);
impl Sparks {
    pub fn add(&mut self, of: Thing, speed: Vector2, life: f32, weight: f32, spin: f32, grow: f32) { self.0.push(Spark { of, speed, left: life, life, weight, spin, grow }) }
    pub fn burst(&mut self, k: &Kit, at: Vector2, n: usize, color: Color, speed: f32, order: i32, size: f32, weight: f32) {
        for _ in 0..n {
            let d = to(roll(0.0, 360.0));
            self.add(Thing::new(k.rect(k.root.get(), at, v2(size, size), color, order)), v2(d.x, d.y * 0.7 + 0.6) * speed * roll(0.5, 1.0), roll(0.35, 0.6), weight, roll(-400.0, 400.0), 0.0);
        }
    }
    pub fn tick(&mut self, dt: f32) {
        self.0.retain_mut(|b| {
            b.left -= dt;
            if b.left <= 0.0 { b.of.gone(); return false; }
            b.speed.y -= b.weight * dt;
            b.of.put(b.of.at + b.speed * dt);
            if b.spin != 0.0 { b.of.aim(b.of.angle + b.spin * dt); }
            if b.grow != 0.0 { let s = b.of.size * (1.0 + b.grow * dt); b.of.stretch(s.x, s.y); }
            b.of.paint(b.of.color.alpha((b.left / (b.life * 0.6)).min(1.0)));
            true
        });
    }
}

// ---------------------------------------------------------------------------------------------- parts of pictures

/// A rectangle of a picture, in its dots. Every other rectangle is another sprite: the one before goes.
#[derive(Default)]
pub struct Cut { pub of: Thing, tex: Gc<Texture2D>, own: Gc<Sprite>, now: [i32; 4], low: Vector2, pub w: i32, pub h: i32 }
impl Cut {
    /// `low`: where the lower left corner of the whole picture is.
    pub fn new(k: &Kit, parent: GameObject, file: &str, low: Vector2, order: i32, color: Color) -> Cut {
        let tex = k.picture(file).live().map_or(Texture2D::NULL, |s| s.texture());
        let r = k.show(parent, "cut", Sprite::NULL, low, order);
        r.set_color(color);
        let (w, h) = if tex.alive() { (tex.width(), tex.height()) } else { (0, 0) };
        Cut { of: Thing::new(r).hidden(), tex: Gc::new(tex), own: Gc::default(), now: [0; 4], low, w, h }
    }
    /// The whole picture stands around `middle`.
    pub fn around(k: &Kit, parent: GameObject, file: &str, middle: Vector2, order: i32, color: Color) -> Cut { let mut c = Cut::new(k, parent, file, middle, order, color); c.low = middle - v2(c.w as f32, c.h as f32) / 200.0; c }
    /// The column of dots at this place. Only every third one counts, for fewer sprites.
    pub fn column(&self, x: f32) -> i32 { let n = ((x - self.low.x) * 100.0).round().clamp(0.0, self.w as f32) as i32; if n == self.w { n } else { n - n % 3 } }
    pub fn show(&mut self, x0: i32, x1: i32, y0: i32, y1: i32) {
        let now = [x0.clamp(0, self.w), x1.clamp(0, self.w), y0.clamp(0, self.h), y1.clamp(0, self.h)];
        let [x0, x1, y0, y1] = now;
        let on = x1 > x0 && y1 > y0;
        self.of.on(on);
        if !on || core::mem::replace(&mut self.now, now) == now { return; }
        let s = art::cut(self.tex.get(), Rect::new(x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32), Vector2::ZERO, 100.0);
        self.of.r().set_sprite(s);
        self.of.put(self.low + v2(x0 as f32, y0 as f32) / 100.0);
        self.throw(Gc::new(s));
    }
    fn throw(&mut self, next: Gc<Sprite>) { let old = core::mem::replace(&mut self.own, next); if old.alive() { UObject::Destroy(old.get()); } }
}
impl Drop for Cut { fn drop(&mut self) { self.throw(Gc::default()) } }

/// What is in a pot or a glass. Two rows of its picture stand for empty and full.
#[derive(Default)]
pub struct Fill { cut: Cut, low: f32, high: f32 }
impl Fill {
    pub fn new(k: &Kit, parent: GameObject, file: &str, bottom: Vector2, order: i32, (low, high): (i32, i32), color: Color) -> Fill {
        let mut cut = Cut::new(k, parent, file, bottom, order, color);
        cut.low.x -= cut.w as f32 / 200.0;
        Fill { cut, low: low as f32, high: high as f32 }
    }
    pub fn range(&mut self, a: f32, b: f32) { let row = |v: f32| lerp(self.low, self.high, v.clamp(0.0, 1.0)).round() as i32; let (a, b) = (row(a), row(b)); self.cut.show(0, self.cut.w, a, b); }
    pub fn paint(&mut self, c: Color) { self.cut.of.paint(c) }
}

// ---------------------------------------------------------------------------------------------- lines

pub fn stroke(k: &Kit, p: &[Vector2], color: Color, width: f32, order: i32) -> LineRenderer {
    let l = k.line(k.root.get(), color, width, order, p.len() as i32);
    for (i, p) in p.iter().enumerate() { kit::point(l, i as i32, *p, order); }
    l
}
/// A line with ink around it.
pub fn rail(k: &Kit, a: Vector2, b: Vector2, color: Color, width: f32, order: i32) { stroke(k, &[a, b], INK, width + 0.07, order); stroke(k, &[a, b], color, width, order + 1); }
/// A part of a circle with ink around it, `from` and `to` in degrees.
pub fn track(k: &Kit, middle: Vector2, r: f32, from: f32, to: f32, color: Color, width: f32, order: i32) {
    arc(k, middle, r, from, to - from, INK, width + 0.08, order);
    arc(k, middle, r, from, to - from, color, width, order + 1);
}
pub fn tint(l: LineRenderer, c: Color) { l.set_startColor(c); l.set_endColor(c); }

/// Something that flows, with ink around it, a little thinner at its end.
#[derive(Default)]
pub struct Stream { ink: Gc<LineRenderer>, core: Gc<LineRenderer>, points: i32, order: i32, on: bool, color: Color }
impl Stream {
    pub fn new(k: &Kit, color: Color, width: f32, order: i32, points: i32) -> Stream {
        let line = |c, o| Gc::new(k.line(k.root.get(), c, width, o, points));
        let mut s = Stream { ink: line(INK, order), core: line(color, order + 1), points, order, on: true, color };
        s.width(width);
        s.on(false);
        s
    }
    pub fn on(&mut self, on: bool) { if core::mem::replace(&mut self.on, on) != on { self.ink.set_enabled(on); self.core.set_enabled(on); } }
    pub fn paint(&mut self, c: Color) { if core::mem::replace(&mut self.color, c) != c { tint(self.core.get(), c); } }
    pub fn width(&self, w: f32) { for (l, more) in [(&self.ink, 0.06), (&self.core, 0.0)] { l.set_startWidth(w + more); l.set_endWidth(w * 0.75 + more); } }
    /// `f` from 0 to 1
    pub fn draw(&self, f: impl Fn(f32) -> Vector2) { for i in 0..self.points { let p = f(i as f32 / (self.points - 1) as f32); kit::point(self.ink.get(), i, p, self.order); kit::point(self.core.get(), i, p, self.order + 1); } }
    /// Falls from a to b, bent to the right, and trembles a little.
    pub fn fall(&self, a: Vector2, b: Vector2, bend: f32, tremble: f32, clock: f32) { self.draw(|k| v2(lerp(a.x, b.x, k) + bend * k * (1.0 - k) * 2.0 + (clock * 31.0 + k * 9.0).sin() * tremble * k, lerp(a.y, b.y, k * k))) }
}

// ---------------------------------------------------------------------------------------------- instruments

/// A gauge with a groove that fills up.
#[derive(Default)]
pub struct Meter { fill: Thing, shown: f32, at: Vector2, size: Vector2, up: bool, order: i32 }
impl Meter {
    pub fn new(k: &Kit, at: Vector2, size: Vector2, up: bool, order: i32, ticks: bool) -> Meter {
        let root = k.root.get();
        let thin = if up { size.x } else { size.y };
        pill(k, root, at, size + v2(0.22, 0.22), Color::rgb(0.36, 0.38, 0.44), order, thin * 0.5 + 0.11);
        pill(k, root, at, size + v2(0.06, 0.06), Color::rgb(0.2, 0.21, 0.25), order + 1, thin * 0.5 + 0.03);
        if ticks {
            for n in 1..10 {
                let (f, long) = (n as f32 / 10.0, if n == 5 { 0.2 } else { 0.12 });
                let (p, s) = if up { (v2(size.x / 2.0 + 0.17 + long / 2.0, size.y * (f - 0.5)), v2(long, 0.045)) } else { (v2(size.x * (f - 0.5), -size.y / 2.0 - 0.17 - long / 2.0), v2(0.045, long)) };
                plate_of(k, root, at + p, s, INK, order, Form::soft(0.02));
            }
        }
        let mut m = Meter { at, size, up, order, shown: 0.0, fill: Thing::default() };
        m.fill = Thing::new(plate_of(k, root, m.spot(0.0), size, Color::WHITE, order + 3, m.form())).hidden();
        m
    }
    fn form(&self) -> Form { if self.up { Form::round(self.size.x * 0.5).standing() } else { Form::round(self.size.y * 0.5).lying() } }
    fn spot(&self, part: f32) -> Vector2 { self.at + if self.up { v2(0.0, self.size.y * (part - 0.5)) } else { v2(self.size.x * (part - 0.5), 0.0) } }
    /// (along, across) as a size
    fn span(&self, long: f32, wide: f32) -> Vector2 { if self.up { v2(wide, long) } else { v2(long, wide) } }
    fn across(&self) -> f32 { if self.up { self.size.x } else { self.size.y } }
    fn along(&self) -> f32 { if self.up { self.size.y } else { self.size.x } }
    pub fn mark(&self, k: &Kit, part: f32, color: Color, order: i32) { pill(k, k.root.get(), self.spot(part), self.span(0.07, self.across() + 0.34), color, order.max(self.order + 4), 0.035); }
    pub fn zone(&self, k: &Kit, from: f32, to: f32, color: Color) {
        let s = self.span(self.along() * (to - from), self.across() + 0.04);
        plate_of(k, k.root.get(), self.spot((from + to) * 0.5), s, color.alpha(color.a.max(0.55)), self.order + 2, Form::soft(s.x.min(s.y) * 0.5));
    }
    pub fn set(&mut self, part: f32, color: Color) {
        self.fill.paint(color);
        let long = self.along() * part.clamp(0.0, 1.0);
        self.fill.on(long > 0.01);
        if long > 0.01 && core::mem::replace(&mut self.shown, long) != long { resize(self.fill.r(), self.span(long, self.across()), self.form()); }
    }
}

/// A lamp in a metal ring, with light around it when it is bright.
#[derive(Default)]
pub struct Lamp { lens: Paint, halo: Paint }
impl Lamp {
    pub fn new(k: &Kit, at: Vector2, size: f32, color: Color, order: i32) -> Lamp {
        let root = k.root.get();
        let halo = plate_of(k, root, at, v2(size, size) * 1.9, Color::CLEAR, order, Form::soft(size * 0.95));
        pill(k, root, at, v2(size, size) * 1.18, Color::rgb(0.42, 0.44, 0.5), order, size * 0.59);
        let mut l = Lamp { lens: Paint::new(sign(k, root, at, Sign::Dot, size, color, order + 1)), halo: Paint::new(halo) };
        l.set(color);
        l
    }
    pub fn set(&mut self, c: Color) { self.lens.set(c); self.halo.set(c.alpha((((c.r + c.g + c.b) / 3.0 - 0.35) * 1.4).clamp(0.0, 1.0) * 0.55)); }
}
/// The end of an axle, with a spot of light on it.
pub fn cap(k: &Kit, at: Vector2, size: f32, color: Color, order: i32) {
    let root = k.root.get();
    sign(k, root, at, Sign::Dot, size, color, order);
    plate_of(k, root, at + v2(-0.16, 0.16) * size, v2(size, size) * 0.26, Color::new(1.0, 1.0, 1.0, 0.55), order + 1, Form::soft(size * 0.13));
}

/// How many are done: pictures on a plate that light up one after the other.
#[derive(Default)]
pub struct Counter { l: Vec<Thing>, size: f32, done: usize }
impl Counter {
    pub fn new(k: &Kit, at: Vector2, n: usize, file: &str, size: f32, lean: f32) -> Counter {
        const APART: f32 = 0.48;
        let root = k.root.get();
        pill(k, root, at, v2(n as f32 * APART + 0.2, 0.56), Color::new(0.36, 0.25, 0.16, 0.95), 3, 0.16);
        let l = (0..n).map(|i| { let mut t = thing(k, file, at + v2((i as f32 - (n - 1) as f32 / 2.0) * APART, 0.0), 4); t.grow(size); t.aim(lean); t.paint(Color::new(0.18, 0.14, 0.12, 0.75)); t }).collect();
        Counter { l, size, done: 0 }
    }
    pub fn one(&mut self) { if let Some(t) = self.l.get_mut(self.done) { t.paint(Color::WHITE); t.grow(self.size * 1.15); self.done += 1; } }
}

#[test]
fn levers() {
    let p = v2(1.0, 1.0);
    for lean in [-38.0, 0.0, 20.0, 70.0] { assert!((lever_angle(p, lever_tip(p, 1.5, lean)) - lean).abs() < 1e-3); }
    assert!(lever_tip(p, 1.0, 45.0).x < 1.0, "to the left");
    assert!(blink(3.2, 0.5) && !blink(3.7, 0.5));
}
