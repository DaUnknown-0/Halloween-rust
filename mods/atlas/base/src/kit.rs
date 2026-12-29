//! What a minigame draws with. Every picture and word goes through the map first: it may have its own (`taskArt`, `taskText`, by game or for all).
use crate::map::Def;
use crate::{art, place};
use game::*;
use il2::prelude::*;
use std::rc::Rc;

pub struct Kit {
    pub root: Gc<GameObject>, pub kind: &'static str,
    /// NULL when the game was opened without one.
    pub task: Gc<NormalPlayerTask>,
    /// Of the task; when refuelling the station: can, engine, can, engine.
    pub step: i32, pub map: Rc<Def>,
    /// Where the power has to go.
    pub target: SystemTypes,
    /// None when no console opened it.
    pub console: Option<i32>,
    pub(crate) temp: RefCell<Vec<Gc<UObject>>>,
}
impl Drop for Kit { fn drop(&mut self) { for o in self.temp.get_mut().drain(..) { if o.alive() { UObject::Destroy(o.get()); } } } }
fn number(k: &str, digits: &str) -> Option<u32> { (digits.len() == 7 || digits.len() == 9).then(|| u32::from_str_radix(digits.strip_prefix('#')?, 16).ok()).flatten().filter(|_| k != digits) }
impl Kit {
    fn own(&self, t: &crate::map::Table<String, String>, key: &str) -> String { t.get(&format!("{}:{key}", self.kind)).or_else(|| t.get(key)).cloned().unwrap_or_else(|| key.into()) }
    pub fn art(&self, file: &str) -> String { self.own(&self.map.task_art, file) }
    pub fn t(&self, text: &str) -> String { self.own(&self.map.task_text, text) }
    /// A colour the map may change: `"dust:INK": "#a0b0c0"`.
    pub fn tint(&self, key: &str, normal: Color) -> Color {
        let s = self.t(key);
        let Some(v) = number(key, &s) else { return normal };
        let [r, g, b, a] = (if s.len() == 7 { v << 8 | 0xFF } else { v }).to_be_bytes().map(|b| b as f32 / 255.0);
        Color::new(r, g, b, a)
    }
    /// For something that is no minigame of ours, such as a window of Among Us in other clothes.
    pub fn over(root: GameObject, kind: &'static str) -> Kit { Kit { root: Gc::new(root), kind, task: Gc::default(), step: 0, map: place::map(), target: SystemTypes::Hallway, console: None, temp: RefCell::new(Vec::new()) } }
    /// Is there such a picture?
    pub fn has(&self, file: &str) -> bool { art::has_task(&self.art(file)) }
    pub fn picture(&self, file: &str) -> Sprite { art::task(&self.art(file), 100.0, v2(0.5, 0.5)) }
    /// Destroyed when the game is closed: textures and sprites it made.
    pub fn temp<T: Is<UObject> + Copy>(&self, o: T) -> T { self.temp.borrow_mut().push(Gc::new(o.up())); o }

    fn at(&self, parent: GameObject, name: &str, p: Vector2, order: i32) -> GameObject { let o = place::child(parent, name, place::UI); o.transform().set_localPosition(p.xy0().with_z(order as f32 * -0.01)); o }
    pub fn group(&self, parent: GameObject, name: &str, p: Vector2) -> GameObject { self.at(parent, name, p, 0) }
    pub fn sprite(&self, parent: GameObject, file: &str, p: Vector2, order: i32) -> SpriteRenderer { self.sprite_at(parent, file, 100.0, p, order, v2(0.5, 0.5)) }
    pub fn sprite_at(&self, parent: GameObject, file: &str, ppu: f32, p: Vector2, order: i32, pivot: Vector2) -> SpriteRenderer { self.show(parent, file, art::task(&self.art(file), ppu, pivot), p, order) }
    /// A sprite the game made itself.
    pub fn show(&self, parent: GameObject, name: &str, s: Sprite, p: Vector2, order: i32) -> SpriteRenderer {
        let r = self.at(parent, name, p, order).add::<SpriteRenderer>();
        r.set_sprite(s);
        r.set_sortingOrder(order);
        r
    }
    pub fn text(&self, parent: GameObject, p: Vector2, text: &str, size: f32, color: Color, order: i32) -> TextMeshPro {
        let o = self.at(parent, "text", p, order);
        let t = o.add::<TextMeshPro>();
        font(t);
        t.set_text(self.t(text));
        t.set_fontSize(size);
        t.set_color(color);
        t.set_alignment(TextAlignmentOptions::Center);
        t.set_enableWordWrapping(false);
        t.rectTransform().set_sizeDelta(v2(6.0, 1.0));
        t.set_sortingOrder(order);
        t
    }
    pub fn line(&self, parent: GameObject, color: Color, width: f32, order: i32, points: i32) -> LineRenderer {
        static INK: MainCell<Held<Material>> = MainCell::new(Held::new(Material::NULL));
        if !INK.get().alive() { let m = Material::new(Shader::Find("Sprites/Default")); keep(m); INK.set(m); }
        let l = place::child(parent, "line", place::UI).add::<LineRenderer>();
        l.set_useWorldSpace(false);
        l.set_positionCount(points);
        l.set_startWidth(width);
        l.set_endWidth(width);
        l.set_sharedMaterial(INK.get());
        l.set_startColor(color);
        l.set_endColor(color);
        l.set_sortingOrder(order);
        l.set_numCapVertices(4);
        l
    }
    /// A plain rectangle.
    pub fn rect(&self, parent: GameObject, p: Vector2, size: Vector2, color: Color, order: i32) -> SpriteRenderer {
        let r = self.sprite(parent, "task_white.png", p, order);
        r.transform().set_localScale(v3(size.x / 0.16, size.y / 0.16, 1.0));
        r.set_color(color);
        r
    }
    /// Triangle, square, circle, diamond, cross.
    pub fn symbol(&self, parent: GameObject, p: Vector2, shape: i32, size: f32, color: Color, order: i32) -> SpriteRenderer {
        static SHAPES: MainCell<[Held<Sprite>; 5]> = MainCell::new([const { Held::new(Sprite::NULL) }; 5]);
        let shape = shape.rem_euclid(5) as usize;
        if !SHAPES[shape].get().alive() {
            let t = common::ui::paint_colors(64, 64, |x, y| {
                let (u, v) = (x / 32.0 - 1.0, 1.0 - y / 32.0);
                let (a, b) = (u.abs(), v.abs());
                let d = match shape {
                    0 => (-v - 0.78).max(0.866 * a + 0.5 * v - 0.43),
                    1 => a.max(b) - 0.72,
                    2 => u.hypot(v) - 0.8,
                    3 => (a + b) * 0.7071 - 0.66,
                    _ => (((u - v).abs() * 0.7071).min((u + v).abs() * 0.7071) - 0.2).max(a.max(b) - 0.82),
                };
                Color::new(1.0, 1.0, 1.0, (0.5 - d * 32.0 / 1.5).clamp(0.0, 1.0))
            });
            let s = art::cut(t, art::whole(t), v2(0.5, 0.5), 64.0);
            keep(s);
            SHAPES[shape].set(s);
        }
        let r = self.show(parent, "symbol", SHAPES[shape].get(), p, order);
        r.transform().set_localScale(Vector3::ONE * size);
        r.set_color(color);
        r
    }
}
/// The writing of the game.
pub fn font(t: TextMeshPro) {
    let from = common::now::hud().and_then(|h| h.get_in_children::<TextMeshPro>(true).live()).or_else(|| UObject::find::<TextMeshPro>(false).live().filter(|f| !f.same(t)));
    if let Some(f) = from { t.set_font(f.font()); t.set_fontSharedMaterial(f.fontSharedMaterial()); }
}
pub fn point(l: LineRenderer, i: i32, p: Vector2, order: i32) { l.SetPosition(i, p.xy0().with_z(order as f32 * -0.01)); }
pub fn within(p: Vector2, middle: Vector2, half: Vector2) -> bool { (p.x - middle.x).abs() <= half.x && (p.y - middle.y).abs() <= half.y }
/// To the front or back without moving it.
pub fn set_order(t: Transform, order: i32) { t.set_localPosition(t.localPosition().with_z(order as f32 * -0.01)); }
/// How far a point is from a line between two others.
pub fn to_segment(p: Vector2, a: Vector2, b: Vector2) -> f32 { let ab = b - a; (p - a - ab * ((p - a).dot(ab) / ab.sqr_magnitude().max(1e-5)).clamp(0.0, 1.0)).magnitude() }
/// From one angle to another the short way round.
pub fn turn(from: f32, to: f32) -> f32 { let d = (to - from).rem_euclid(360.0); if d > 180.0 { d - 360.0 } else { d } }

/// Something one turns: `delta` degrees since the last frame while it is held.
#[derive(Clone, Copy, Default)]
pub struct Rotary { pub middle: Vector2, pub inner: f32, pub outer: f32, pub delta: f32, pub held: bool, last: f32 }
impl Rotary {
    pub fn new(middle: Vector2, inner: f32, outer: f32) -> Self { Rotary { middle, inner, outer, ..Default::default() } }
    pub fn tick(&mut self, i: crate::games::Input) {
        let d = i.at - self.middle;
        let a = d.y.atan2(d.x).to_degrees();
        if i.pressed && (self.inner..=self.outer).contains(&d.magnitude()) { self.held = true; self.last = a; }
        self.held &= i.down;
        self.delta = if self.held { turn(self.last, a) } else { 0.0 };
        self.last = a;
    }
}

/// A mouse that follows a script: what the self-players of the games are made of.
#[cfg(feature = "play")]
#[derive(Default)]
pub struct Script { parts: std::collections::VecDeque<(Vector2, Vector2, f32, bool)>, t: f32, last: Vector2 }
#[cfg(feature = "play")]
impl Script {
    pub fn is_empty(&self) -> bool { self.parts.is_empty() }
    pub fn part(&mut self, a: Vector2, b: Vector2, t: f32, down: bool) -> &mut Self { self.parts.push_back((a, b, t, down)); self }
    pub fn wait(&mut self, p: Vector2, t: f32) -> &mut Self { self.part(p, p, t, false) }
    pub fn tap(&mut self, p: Vector2) -> &mut Self { self.hold(p, 0.08) }
    pub fn hold(&mut self, p: Vector2, t: f32) -> &mut Self { self.wait(p, 0.06).part(p, p, t, true).wait(p, 0.12) }
    pub fn drag(&mut self, a: Vector2, b: Vector2, t: f32) -> &mut Self { self.path(&[a, b], t) }
    pub fn path(&mut self, p: &[Vector2], each: f32) -> &mut Self {
        let (Some(a), Some(z)) = (p.first(), p.last()) else { return self };
        self.wait(*a, 0.06).part(*a, *a, 0.06, true);
        for w in p.windows(2) { self.part(w[0], w[1], each, true); }
        self.part(*z, *z, 0.05, true).wait(*z, 0.12)
    }
    pub fn arc(&mut self, middle: Vector2, r: f32, from: f32, by: f32, t: f32) -> &mut Self {
        let n = (by.abs() / 12.0).ceil().max(1.0) as i32;
        let p: Vec<Vector2> = (0..=n).map(|i| { let a = (from + by * i as f32 / n as f32).to_radians(); middle + v2(a.cos(), a.sin()) * r }).collect();
        self.path(&p, t / n as f32)
    }
    pub fn next(&mut self, dt: f32) -> (Vector2, bool) {
        let Some(&(a, b, t, down)) = self.parts.front() else { return (self.last, false) };
        self.t += dt;
        self.last = Vector2::lerp(a, b, if t <= 0.0 { 1.0 } else { (self.t / t).min(1.0) });
        if self.t >= t { self.t = 0.0; self.parts.pop_front(); }
        (self.last, down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn angles_and_colours() {
        assert_eq!((turn(170.0, -170.0), turn(-170.0, 170.0), turn(10.0, 30.0)), (20.0, -20.0, 20.0));
        assert_eq!((number("INK", "#ff000080"), number("INK", "INK"), number("INK", "#12")), (Some(0xff000080), None, None));
        assert!((to_segment(v2(1.0, 1.0), Vector2::ZERO, v2(2.0, 0.0)) - 1.0).abs() < 1e-6);
        assert!((to_segment(v2(3.0, 0.0), Vector2::ZERO, v2(2.0, 0.0)) - 1.0).abs() < 1e-6);
    }
}
