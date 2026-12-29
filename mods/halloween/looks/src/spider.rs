//! The legs of the spider: every foot stays on the ground until the body has moved too far, then it steps to where the body is going. Lengths are
//! those of the drawing (300 x 375 with y downwards), the third axis is made up by looking at it from the side and slightly from above.
use crate::spider_legs::{Leg, DRAWN, LEGS, PARTS};
use hw_base::prelude::*;
use season::wear::{Special, Worn};
use std::collections::BTreeMap;
use std::f32::consts::PI;

const FACE: [f32; 4] = [134.0, 242.0, 256.0, 172.0];
const GROUND: f32 = 336.0;
/// Picture to hat: the costume was drawn at 600 x 750 with this scale and shift.
const OUT: f32 = 2.0;
const FIT: f32 = 1.14;
const FIT_X: f32 = -30.6;
const FIT_Y: f32 = -49.34;
const SHIFT_X: f32 = 10.0;
const TO_HAT: f32 = OUT * FIT / (600.0 * 0.375);

const REACH: f32 = 52.0;
const REACH_UP: f32 = 12.0;
const REACH_DOWN: f32 = 40.0;
const EMERGENCY: f32 = 72.0;
const HARD_REACH: f32 = 78.0;
const STAGGER: f32 = 0.025;
const FIDGET_EVERY: (f32, f32) = (2.0, 4.5);

fn turned() -> (f32, f32, f32, f32) { let ((sp, cp), (se, ce)) = (72f32.to_radians().sin_cos(), 16f32.to_radians().sin_cos()); (sp, cp, se, ce) }
fn project([f, l, z]: [f32; 3]) -> Vector2 { let (sp, cp, se, ce) = turned(); v2(FACE[3] + sp * f + cp * l, GROUND - ce * z + se * (cp * f - sp * l)) }
fn depth(f: f32, l: f32) -> f32 { let (sp, cp, ..) = turned(); cp * f - sp * l }
/// How far a foot is from its place, up and down counted more.
fn away(df: f32, dv: f32) -> f32 { df.hypot(dv * REACH / if dv > 0.0 { REACH_UP } else { REACH_DOWN }) }
fn v(a: [f32; 3], b: [f32; 3], f: impl Fn(f32, f32) -> f32) -> [f32; 3] { [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])] }
fn long(a: [f32; 3]) -> f32 { (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt() }

/// A place on the ground of the picture, `f` forward and `u` up, in space.
fn on_ground(leg: &Leg, f: f32, u: f32, z: f32) -> [f32; 3] {
    let (sp, cp, se, ce) = turned();
    let [rf, rl] = leg.rest;
    let p = project([rf, rl, 0.0]);
    let (x, y) = (p.x + f - rf, p.y - u);
    let f3 = (x - FACE[3] - cp * rl) / sp;
    [f3, rl, (GROUND + se * (cp * f3 - sp * rl) - y) / ce + z]
}
/// Hip, knee and tip in the picture. The knee points up.
fn joints(leg: &Leg, foot: [f32; 3]) -> [Vector2; 3] {
    let (hip, a, b) = (leg.hip, leg.femur, leg.tibia);
    let mut foot = foot;
    let d = v(foot, hip, |f, h| f - h);
    let n = long(d);
    if n > a + b - 1.0 { foot = v(hip, d, |h, d| h + d * (a + b - 1.0) / n); }
    let d = v(foot, hip, |f, h| f - h);
    let n = long(d);
    let u = d.map(|x| x / if n > 1e-6 { n } else { 1.0 });
    let n = n.clamp((a - b).abs() + 1.0, a + b - 1.0);
    let up = [-u[2] * u[0], -u[2] * u[1], 1.0 - u[2] * u[2]];
    let l = long(up);
    let up = if l < 1e-6 { [0.0, 0.0, 1.0] } else { up.map(|x| x / l) };
    let along = (a * a - b * b + n * n) / (2.0 * n);
    let high = (a * a - along * along).max(0.0).sqrt();
    let mut knee = project([hip[0] + u[0] * along + up[0] * high, hip[1] + u[1] * along + up[1] * high, hip[2] + u[2] * along + up[2] * high]);
    if knee.y < leg.knee_top { knee.y = leg.knee_top; }
    // not across the face
    if leg.near && (FACE[0]..=FACE[1]).contains(&knee.x) && knee.y < FACE[2] { knee.y = FACE[2]; }
    [project(hip), knee, project(foot)]
}

// ---------------------------------------------------------------------------------------------- walking

#[derive(Clone, Copy, Default, Debug)]
struct Swing { from: (f32, f32), to: (f32, f32), t: f32, long: f32, lift: f32 }
#[derive(Clone, Copy, Default, Debug)]
struct Foot { x: f32, y: f32, z: f32, swing: Option<Swing> }
struct Walk { x: f32, y: f32, vx: f32, vy: f32, facing: f32, second: bool, since_step: f32, stopped: f32, quiet: f32, fidget: f32, dice: u32, feet: [Foot; 8], ready: bool }
impl Walk {
    fn new(seed: u32) -> Walk {
        Walk { x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, facing: 1.0, second: false, since_step: 99.0, stopped: 99.0, quiet: 0.0, fidget: 0.0, dice: seed.wrapping_mul(2654435761).wrapping_add(12345), feet: [Foot::default(); 8], ready: false }
    }
    fn chance(&mut self) -> f32 { self.dice = self.dice.wrapping_mul(1664525).wrapping_add(1013904223); self.dice as f32 / 4294967296.0 }
    fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.chance() }
    fn world(&self, f: f32, u: f32) -> (f32, f32) { (self.x + self.facing * f, self.y + u) }
    /// Of a foot, seen from the body: forward and up.
    fn local(&self, i: usize) -> (f32, f32) { (self.facing * (self.feet[i].x - self.x), self.feet[i].y - self.y) }
    /// All feet where they belong.
    fn stand(&mut self, x: f32, y: f32, facing: f32) {
        *self = Walk { x, y, facing, dice: self.dice, ready: true, ..Walk::new(0) };
        for (i, leg) in LEGS.iter().enumerate() { let (x, y) = self.world(leg.rest[0], 0.0); self.feet[i] = Foot { x, y, ..Foot::default() }; }
        self.fidget = self.between(FIDGET_EVERY.0, FIDGET_EVERY.1);
    }
    fn turn(&mut self, facing: f32) {
        if self.facing == facing { return; }
        self.facing = facing;
        let m = 2.0 * self.x;
        for f in &mut self.feet { f.x = m - f.x; if let Some(s) = &mut f.swing { s.from.0 = m - s.from.0; s.to.0 = m - s.to.0; } }
    }
    fn go(&mut self, x: f32, y: f32, dt: f32) {
        let k = 1.0 - (-dt * 14.0).exp();
        self.vx += ((x - self.x) / dt - self.vx) * k;
        self.vy += ((y - self.y) / dt - self.vy) * k;
        (self.x, self.y) = (x, y);
        self.step(dt.min(0.1), self.vx, self.vy);
    }
    fn lift(&mut self, i: usize, to: (f32, f32), v: (f32, f32), how: Option<(f32, f32)>) {
        let at = self.local(i);
        let far = (to.0 - at.0).hypot(to.1 - at.1);
        let (long, lift) = how.unwrap_or_else(|| ((far / (2.6 * v.0.hypot(v.1)).max(170.0)).clamp(0.08, 0.3), LEGS[i].lift * (far / 70.0).clamp(0.6, 1.2)));
        let to = self.world(to.0, to.1);
        let f = &mut self.feet[i];
        f.swing = Some(Swing { from: (f.x, f.y), to: (to.0 + v.0 * long, to.1 + v.1 * long), t: 0.0, long, lift });
        self.since_step = 0.0;
        self.quiet = 0.0;
    }
    fn step(&mut self, dt: f32, vx: f32, vy: f32) {
        let speed = vx.hypot(vy);
        let moving = speed > 3.0;
        let dir = if moving { (self.facing * vx / speed, vy / speed) } else { (0.0, 0.0) };
        self.stopped = if moving { 0.0 } else { self.stopped + dt };
        for f in &mut self.feet {
            let Some(s) = &mut f.swing else { continue };
            s.t += dt;
            let u = (s.t / s.long).min(1.0);
            let e = u.powf(1.4);
            (f.x, f.y, f.z) = (s.from.0 + (s.to.0 - s.from.0) * e, s.from.1 + (s.to.1 - s.from.1) * e, s.lift * (PI * u).sin().max(0.0).powf(0.75));
            if u >= 1.0 { *f = Foot { x: s.to.0, y: s.to.1, z: 0.0, swing: None }; }
        }
        self.since_step += dt;
        // a leg is only so long: the foot is dragged along
        for (i, leg) in LEGS.iter().enumerate().filter(|_| true) {
            if self.feet[i].swing.is_some() { continue; }
            let (f, u) = self.local(i);
            let (df, d) = (f - leg.rest[0], away(f - leg.rest[0], u));
            if d > HARD_REACH { let k = HARD_REACH / d; (self.feet[i].x, self.feet[i].y) = self.world(leg.rest[0] + df * k, u * k); }
        }
        let mut need: Vec<(f32, usize)> = (0..8).filter(|i| self.feet[*i].swing.is_none()).filter_map(|i| {
            let (f, u) = self.local(i);
            let d = away(f - LEGS[i].rest[0], u);
            if moving { (d > REACH).then_some((d / REACH, i)) } else { (self.stopped > 0.15 && d > 5.0).then_some((d / REACH + 0.5, i)) }
        }).collect();
        need.sort_by(|a, b| b.0.total_cmp(&a.0));
        let swinging = self.feet.iter().filter(|f| f.swing.is_some()).count();
        if let Some(first) = need.first() {
            self.quiet = 0.0;
            let hurry = need.len() >= 4 || first.0 * REACH > EMERGENCY;
            // one group after the other, the next when the steps of this one are half done
            let half = !(0..8).any(|i| LEGS[i].second == self.second && self.feet[i].swing.is_some_and(|s| s.t / s.long < 0.5));
            if half && need.iter().all(|n| LEGS[n.1].second != self.second) { self.second = !self.second; }
            if swinging >= if hurry { 8 } else { 6 } || self.since_step < STAGGER * if hurry { 0.5 } else { 1.0 } { return; }
            let Some(&(_, i)) = need.iter().find(|n| LEGS[n.1].second == self.second || hurry || n.0 * REACH > EMERGENCY) else { return };
            let rest = LEGS[i].rest[0];
            if moving {
                let look = (speed * 0.16).min(70.0);
                let to = (rest + dir.0 * look + self.between(-3.0, 3.0), dir.1 * look * if dir.1 > 0.0 { REACH_UP } else { REACH_DOWN } / REACH + self.between(-3.0, 3.0));
                self.lift(i, to, (vx, vy), None);
            } else {
                let to = (rest + self.between(-1.5, 1.5), self.between(-1.5, 1.5));
                self.lift(i, to, (0.0, 0.0), None);
            }
        } else if swinging == 0 && !moving {
            self.quiet += dt;
            if self.quiet <= 2.0 { return; }
            self.fidget -= dt;
            if self.fidget > 0.0 { return; }
            self.fidget = self.between(FIDGET_EVERY.0, FIDGET_EVERY.1);
            let near = self.chance() < 0.8;
            let pool: Vec<usize> = (0..8).filter(|i| LEGS[*i].near == near).collect();
            let i = pool[(self.chance() * pool.len() as f32) as usize % pool.len()];
            let (turn, far) = (self.between(0.0, 2.0 * PI), self.between(0.3, 1.0) * 4.0);
            self.lift(i, (LEGS[i].rest[0] + turn.cos() * far, turn.sin() * far), (0.0, 0.0), Some((0.38, 10.0)));
        } else { self.quiet = if swinging > 0 { 0.0 } else { self.quiet + dt }; }
    }
}

// ---------------------------------------------------------------------------------------------- drawing

#[derive(Clone, Copy, PartialEq)]
struct Tone { material: usize, mask: i32, sorting: i32, order: i32, tint: Color }
struct Piece { r: Gc<SpriteRenderer>, t: Gc<Transform>, sprite: Cell<usize>, tone: Cell<Option<Tone>> }
struct Legs { walk: RefCell<Walk>, seen: Cell<f32>, roots: RefCell<Option<Roots>>, flip: Cell<f32> }
struct Roots { far: Gc<GameObject>, near: Gc<GameObject>, pieces: Vec<Vec<Piece>> }
impl Drop for Roots { fn drop(&mut self) { for r in [&self.far, &self.near] { if r.alive() { UObject::Destroy(***r); } } } }
static ALL: MainCell<RefCell<BTreeMap<usize, std::rc::Rc<Legs>>>> = MainCell::new(RefCell::new(BTreeMap::new()));

fn picture(leg: usize, part: usize) -> Sprite {
    static MADE: MainCell<RefCell<Vec<Held<Sprite>>>> = MainCell::new(RefCell::new(Vec::new()));
    static LATER: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
    if MADE.borrow().is_empty() { *MADE.borrow_mut() = (0..LEGS.len() * PARTS.len()).map(|_| Held::new(Sprite::NULL)).collect(); }
    let i = leg * PARTS.len() + part;
    if let Some(s) = MADE.borrow()[i].get().live() { return s; }
    if engine::time() < LATER.get() { return Sprite::NULL; }
    let file = format!("hats.hl_spider_{}_{}.png", LEGS[leg].id, PARTS[part]);
    let (x, y) = LEGS[leg].pivots[part];
    let s = SEASON.sprite_ppu(&file, 2.0 / TO_HAT, v2(x, y));
    if !s.alive() { LATER.set(engine::time() + 10.0); }
    MADE.borrow()[i].set(s);
    s
}
/// Size, pivot and pixels per unit of the picture of the body: a point of the drawing in units of the hat.
struct Paper { w: f32, h: f32, pivot: Vector2, ppu: f32 }
impl Paper {
    fn of(s: Sprite) -> Paper { let r = s.rect(); Paper { w: r.width, h: r.height, pivot: s.pivot(), ppu: s.pixelsPerUnit() } }
    fn at(&self, p: Vector2) -> Vector2 {
        let (x, y) = (OUT * (FIT * (p.x + SHIFT_X) + FIT_X), OUT * (FIT * p.y + FIT_Y));
        v2((x / 600.0 * self.w - self.pivot.x) / self.ppu, ((1.0 - y / 750.0) * self.h - self.pivot.y) / self.ppu)
    }
}
impl Piece {
    fn new(parent: GameObject, leg: &Leg, part: &str) -> Piece {
        let go = GameObject::named(&format!("{}_{part}", leg.id));
        go.set_layer(parent.layer());
        go.transform().SetParent_Transform_Boolean(parent.transform(), false);
        Piece { r: Gc::new(go.add::<SpriteRenderer>()), t: Gc::new(go.transform()), sprite: Cell::new(0), tone: Cell::new(None) }
    }
    fn put(&self, s: Sprite, at: Vector2, z: f32, angle: f32, stretch: f32, of: SpriteRenderer, tone: Tone) {
        if !self.r.alive() { return; }
        if self.sprite.replace(s.ptr() as usize) != s.ptr() as usize { self.r.set_sprite(s); }
        self.t.set_localPosition(v3(at.x, at.y, z));
        self.t.set_localRotation(Quaternion::euler_z(angle));
        self.t.set_localScale(v3(stretch, 1.0, 1.0));
        let old = self.tone.replace(Some(tone));
        if old == Some(tone) { return; }
        self.r.set_sharedMaterial(of.sharedMaterial());
        self.r.set_maskInteraction(SpriteMaskInteraction(tone.mask));
        self.r.set_sortingLayerID(tone.sorting);
        self.r.set_sortingOrder(tone.order);
        self.r.set_color(tone.tint);
    }
}
fn tone(of: SpriteRenderer, tint: Color) -> Tone { Tone { material: of.sharedMaterial().ptr() as usize, mask: of.maskInteraction().0, sorting: of.sortingLayerID(), order: of.sortingOrder(), tint } }
fn angle(a: Vector2, b: Vector2) -> f32 { (b.y - a.y).atan2(b.x - a.x).to_degrees() }
/// The picture whose length is nearest: which one, and how far it is stretched.
fn drawn(whole: f32, now: f32) -> (usize, f32) {
    let off = |d: &f32| (now.max(1e-3) / (whole * d)).ln().abs();
    let i = (0..DRAWN.len()).min_by(|a, b| off(&DRAWN[*a]).total_cmp(&off(&DRAWN[*b]))).unwrap_or(0);
    (i, now / (whole * DRAWN[i]))
}

pub struct Spider;
impl Special for Spider {
    fn moves(&self, w: &Worn, p: PlayerControl) -> bool {
        let (Some(front), Some(back)) = (w.front(), w.back()) else { return false };
        let key = w.hat.get().ptr() as usize;
        let had = ALL.borrow().get(&key).cloned();
        let legs = had.unwrap_or_else(|| {
            if ALL.borrow().len() > 64 { let old = ALL.take(); drop(old); }
            let l = std::rc::Rc::new(Legs { walk: RefCell::new(Walk::new(7 + p.PlayerId() as u32)), seen: Cell::new(-9.0), roots: RefCell::new(None), flip: Cell::new(0.0) });
            ALL.borrow_mut().insert(key, l.clone());
            l
        });
        legs.draw(p, front, back)
    }
    fn leaves(&self, w: &Worn) {
        let l = ALL.borrow().get(&(w.hat.get().ptr() as usize)).cloned();
        if let Some(l) = l { l.shown(false); }
    }
}
impl Legs {
    fn shown(&self, on: bool) { if let Some(r) = &*self.roots.borrow() { for o in [&r.far, &r.near] { if o.alive() && o.activeSelf() != on { o.SetActive(on); } } } }
    fn build(&self, front: SpriteRenderer, back: SpriteRenderer) {
        if self.roots.borrow().as_ref().is_some_and(|r| r.far.alive() && r.near.alive()) { return; }
        drop(self.roots.take());
        let root = |name, of: SpriteRenderer| { let go = GameObject::named(name); go.set_layer(of.gameObject().layer()); go.transform().SetParent_Transform_Boolean(of.transform(), false); go };
        let (far, near) = (root("SpiderLegsFar", back), root("SpiderLegsNear", front));
        self.flip.set(0.0);
        let pieces = LEGS.iter().map(|l| ["femur", "tibia", "knee", "foot", "cuff"].iter().filter(|p| l.near || **p != "cuff").map(|p| Piece::new(if l.near { near } else { far }, l, p)).collect()).collect();
        *self.roots.borrow_mut() = Some(Roots { far: Gc::new(far), near: Gc::new(near), pieces });
    }
    fn draw(&self, p: PlayerControl, front: SpriteRenderer, back: SpriteRenderer) -> bool {
        self.build(front, back);
        let size = front.transform().lossyScale();
        let scale = size.x.abs() * TO_HAT;
        if scale < 1e-6 { return false; }
        let at = p.transform().position();
        let (x, y, dt, now) = (at.x / scale, at.y / scale, engine::delta_time(), engine::time());
        let mirrored = front.flipX();
        let facing = if mirrored { -1.0 } else { 1.0 };
        let mut w = self.walk.borrow_mut();
        let jumped = dt > 0.0 && (x - w.x).hypot(y - w.y) > 80.0 + 1500.0 * dt;
        if !w.ready || jumped || now - self.seen.replace(now) > 0.5 { w.stand(x, y, facing); }
        if dt > 0.0 { w.turn(facing); w.go(x, y, dt); }
        let paper = Paper::of(front.sprite());
        let tint = Color::WHITE.alpha(front.color().a);
        let (near, far) = (tone(front, tint), tone(back, tint));
        let roots = self.roots.borrow();
        let Some(roots) = roots.as_ref() else { return false };
        if self.flip.replace(facing) != facing { for r in [&roots.far, &roots.near] { r.transform().set_localScale(v3(facing, 1.0, 1.0)); } }
        let mut order: Vec<(f32, usize)> = LEGS.iter().enumerate().map(|(i, l)| { let (f, u) = w.local(i); let g = on_ground(l, f, u, 0.0); (depth((l.hip[0] + g[0]) * 0.5, (l.hip[1] + g[1]) * 0.5), i) }).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut nears, mut fars) = (0, 0);
        let deep = if size.z.abs() > 1e-6 { size.z } else { 1.0 };
        for (_, i) in order {
            let leg = &LEGS[i];
            let (f, u) = w.local(i);
            let [hip, knee, tip] = joints(leg, on_ground(leg, f, u, w.feet[i].z));
            let rank = if leg.near { nears += 1; (nears - 1) * 5 } else { fars += 1; (fars - 1) * 4 };
            let z = |part: i32| if leg.near { -1e-6 - (rank + part) as f32 * 5e-8 } else { 1e-7 + (15 - rank - part) as f32 * 5e-8 } / deep;
            let (of, tone) = if leg.near { (front, near) } else { (back, far) };
            let (h, k, t) = (paper.at(hip), paper.at(knee), paper.at(tip));
            let pieces = &roots.pieces[i];
            let (thigh, a) = drawn(leg.femur, (knee - hip).magnitude());
            let (shin, b) = drawn(leg.tibia, (tip - knee).magnitude());
            pieces[0].put(picture(i, thigh), h, z(0), angle(h, k), a, of, tone);
            pieces[1].put(picture(i, 3 + shin), k, z(1), angle(k, t), b, of, tone);
            pieces[2].put(picture(i, 6), k, z(2), 0.0, 1.0, of, tone);
            pieces[3].put(picture(i, 7), t, z(3), angle(k, t), 1.0, of, tone);
            if let Some(cuff) = pieces.get(4) { cuff.put(picture(i, 8), h, z(4), angle(h, k), 1.0, of, tone); }
        }
        for r in [&roots.far, &roots.near] { if !r.activeSelf() { r.SetActive(true); } }
        true
    }
}
il2::on_test! {
    // spider <player>: where his feet are, seen from where they belong
    "spider" => |a| {
        let p = a.first().and_then(|p| p.parse().ok()).and_then(now::player);
        let Some(l) = p.and_then(|p| p.cosmetics().hat().live()).and_then(|h| ALL.borrow().get(&(h.ptr() as usize)).cloned()) else { return "no legs".into() };
        let w = l.walk.borrow();
        let on = l.roots.borrow().as_ref().is_some_and(|r| r.near.alive() && r.near.activeSelf());
        format!("shown {on} speed {:.0} feet {}", w.vx.hypot(w.vy), LEGS.iter().enumerate().map(|(i, l)| { let (f, u) = w.local(i); format!("{:.0}{}", away(f - l.rest[0], u), if w.feet[i].swing.is_some() { "^" } else { "" }) }).collect::<Vec<_>>().join(" "))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;
    fn far(w: &Walk) -> f32 { (0..8).filter(|i| w.feet[*i].swing.is_none()).map(|i| { let (f, u) = w.local(i); away(f - LEGS[i].rest[0], u) }).fold(0.0, f32::max) }
    #[test]
    fn feet_keep_up_with_the_body() {
        for (vx, vy) in [(300.0, 0.0), (-300.0, 0.0), (200.0, 200.0), (0.0, -300.0)] {
            let mut w = Walk::new(7);
            w.stand(0.0, 0.0, 1.0);
            if vx < 0.0 { w.turn(-1.0); }
            let (mut steps, mut worst) = ([false; 8], 0f32);
            for i in 1..240 {
                w.go(vx * DT * i as f32, vy * DT * i as f32, DT);
                for (s, f) in steps.iter_mut().zip(&w.feet) { *s |= f.swing.is_some(); }
                worst = worst.max(far(&w));
            }
            assert!(steps.iter().all(|s| *s), "{vx} {vy} {steps:?}");
            assert!(worst <= HARD_REACH + 0.1, "{vx} {vy} {worst}");
            // standing: every foot goes back to its place
            let (x, y) = (w.x, w.y);
            for _ in 0..90 { w.go(x, y, DT); }
            assert!(far(&w) <= 5.0 && w.feet.iter().all(|f| f.swing.is_none() && f.z == 0.0), "{}", far(&w));
        }
    }
    #[test]
    fn legs_reach_their_feet() {
        for l in &LEGS {
            let foot = on_ground(l, l.rest[0], 0.0, 0.0);
            assert!(foot[2].abs() < 0.01, "{} {foot:?}", l.id);
            let [hip, knee, tip] = joints(l, foot);
            let want = project(foot);
            assert!((tip - want).magnitude() < 25.0, "{} {tip:?} {want:?}", l.id);
            assert!(knee.x.is_finite() && hip.y < GROUND);
        }
    }
    #[test]
    fn nearest_picture() {
        assert_eq!(drawn(100.0, 66.0).0, 0);
        assert_eq!(drawn(100.0, 84.0).0, 1);
        let (i, s) = drawn(100.0, 200.0);
        assert!(i == 2 && (s - 200.0 / 105.0).abs() < 1e-4);
    }
}
