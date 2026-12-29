//! The furniture of a map. High pieces let one look through while somebody stands behind them.
use crate::map::{Def, Poly, Prop};
use crate::place::{self, child, depth, SHORT};
use crate::{art, build, frame};
use common::now;
use game::*;
use il2::prelude::*;
use std::rc::Rc;

struct Fade { r: Gc<SpriteRenderer>, top_r: Gc<SpriteRenderer>, x: (f32, f32), base: f32, top: f32, alpha: Cell<f32>, others: Cell<bool> }
impl Fade { fn covers(&self, p: Vector2) -> bool { p.x > self.x.0 && p.x < self.x.1 && p.y > self.base + 0.1 && p.y < self.top - 0.15 } }
struct State { all: RefCell<Vec<Gc<SpriteRenderer>>>, fades: RefCell<Vec<Fade>>, last: Cell<f32>, turn: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { all: RefCell::new(Vec::new()), fades: RefCell::new(Vec::new()), last: Cell::new(0.0), turn: Cell::new(false) });
pub(crate) fn gone() { S.all.borrow_mut().clear(); S.fades.borrow_mut().clear(); }

/// The furniture of one kind: number, renderer, middle of its front edge.
pub fn of_kind(kind: &str) -> Vec<(usize, SpriteRenderer, Vector2)> {
    let all = S.all.borrow();
    place::map().props.iter().zip(all.iter()).enumerate().filter(|(_, (p, r))| p.kind == kind && r.alive()).map(|(i, (p, r))| (i, r.get(), v2((p.foot.0 + p.foot.1) / 2.0, p.base))).collect()
}
/// In the order of `Def::props`.
pub fn renderer(i: usize) -> SpriteRenderer { S.all.borrow().get(i).map_or(SpriteRenderer::NULL, |r| r.get()) }

fn part(d: &Def, p: &Prop, from: i32, rows: i32) -> Sprite {
    let t = art::picture(&art::props_name(d, p.cut.atlas));
    if t.alive() { place::keep(art::cut(t, Rect::new(p.cut.x as f32, (p.cut.y + from) as f32, p.cut.w as f32, rows as f32), Vector2::ZERO, d.prop_ppm)) } else { Sprite::NULL }
}
pub(crate) fn build(root: GameObject, d: &Rc<Def>) {
    let parent = child(root, "Atlas_Props", SHORT);
    for (n, p) in d.props.iter().enumerate() {
        let go = child(parent, &format!("Prop_{}_{n}", p.kind), SHORT);
        go.transform().set_position(v3(p.at.x, p.at.y, depth(line(d, p))));
        let r = go.add::<SpriteRenderer>();
        // the upper part of some lies above everybody
        let split = d.tops.get(&n).map(|y| (*y, (y - p.at.y) * d.prop_ppm)).filter(|(_, rows)| *rows > 1.0 && *rows < (p.cut.h - 2) as f32);
        let top = split.map_or(SpriteRenderer::NULL, |(y, _)| {
            let o = GameObject::named("PropTop");
            o.set_layer(SHORT);
            o.transform().SetParent_Transform_Boolean(go.transform(), false);
            o.transform().set_position(v3(p.at.x, y, above_all()));
            o.add::<SpriteRenderer>()
        });
        let low = split.map_or(p.cut.h, |(_, rows)| rows.round_ties_even() as i32);
        let fill = move |d: &Def, r: SpriteRenderer, top: SpriteRenderer| { let p = &d.props[n]; r.set_sprite(part(d, p, 0, low)); if top.alive() { top.set_sprite(part(d, p, low, p.cut.h - low)); } };
        fill(d, r, top);
        if !r.sprite().alive() { let (r, top, d2) = (Gc::new(r), Gc::new(top), d.clone()); build::later(art::props_name(d, p.cut.atlas), move || if r.alive() { fill(&d2, r.get(), top.get()) }); }
        place::mask(r);
        S.all.borrow_mut().push(Gc::new(r));
        let high = p.at.y + p.cut.h as f32 / d.prop_ppm;
        if high - p.base > 0.9 && !d.no_fade.contains(&p.kind) { S.fades.borrow_mut().push(Fade { r: Gc::new(r), top_r: Gc::new(top), x: p.foot, base: p.base, top: high, alpha: Cell::new(1.0), others: Cell::new(false) }); }
    }
}
fn above_all() -> f32 { UObject::find_all::<ShadowCollab>(false).iter().find(|s| s.alive() && s.ShadowQuad().alive()).map_or(-1.0, |s| s.ShadowQuad().transform().position().z - 0.05) }
fn ends(p: &Poly) -> (Vector2, Vector2) { p.iter().fold((v2(f32::MAX, f32::MAX), v2(f32::MIN, f32::MIN)), |(a, b), q| (v2(a.x.min(q.x), a.y.min(q.y)), v2(b.x.max(q.x), b.y.max(q.y)))) }
/// Where a piece is sorted: at the back of the block one bumps into, if that begins with its front edge.
fn line(d: &Def, p: &Prop) -> f32 {
    let near = |a: f32, b: f32| (a - b).abs() < 0.02;
    for poly in d.opaque.iter().chain(&d.glass).filter(|q| q.len() == 4) {
        if (0..4).any(|i| { let (a, b) = (poly[i], poly[(i + 1) % 4]); (a.x - b.x).abs() > 0.02 && (a.y - b.y).abs() > 0.02 }) { continue; }
        let (a, b) = ends(poly);
        if near(a.y, p.base) && near(a.x, p.foot.0) && near(b.x, p.foot.1) { return b.y; }
    }
    p.base
}
/// What throws a shadow is not hidden by its own.
pub(crate) fn unmask(d: &Def, casts: &[bool], plain: Material) {
    if !plain.alive() { return; }
    let m = place::keep(Material::new_Material(plain));
    m.set_name(Str::new("Atlas_UnmaskedProp"));
    let player = now::me().and_then(|p| p.cosmetics().live()).and_then(|c| c.currentBodySprite().some()).and_then(|b| b.BodySprite().live()).map(|r| r.sharedMaterial()).filter(|m| m.alive());
    m.set_renderQueue(player.or(place::masking().live()).unwrap_or(plain).renderQueue());
    for (i, poly) in d.opaque.iter().enumerate() {
        if !casts[i] { continue; }
        if let Some(r) = occluder(d, poly).map(renderer).filter(|r| r.alive()) { r.set_sharedMaterial(m); }
    }
}
/// The narrowest piece of furniture that stands on this block.
fn occluder(d: &Def, poly: &Poly) -> Option<usize> {
    if poly.is_empty() { return None; }
    let (a, b) = ends(poly);
    let fits = |p: &Prop| p.foot.0 <= a.x + 0.05 && p.foot.1 >= b.x - 0.05 && p.base <= a.y + 0.05 && p.at.y + p.cut.h as f32 / d.prop_ppm >= a.y && a.y - p.base <= 3.0;
    d.props.iter().enumerate().filter(|(_, p)| fits(p)).min_by(|x, y| (x.1.foot.1 - x.1.foot.0).total_cmp(&(y.1.foot.1 - y.1.foot.0))).map(|(i, _)| i)
}

every_frame! { FADE @4; while { place::active() && !S.fades.borrow().is_empty() } {
    let Some(me) = frame::me() else { return };
    let now = engine::time();
    let step = ((now - S.last.replace(now)) * 8.0).clamp(0.0, 1.0);
    // the others every second time: they cost ten times as much as I do
    let look = !S.turn.get();
    S.turn.set(look);
    let all = if look { Some(frame::all()) } else { None };
    let mut radius = -1.0;
    let mut seen = |p: &frame::Someone| {
        if radius < 0.0 { radius = ShipStatus::Instance().live().filter(|_| now::my_data().is_some()).map_or(5.0, |s| s.CalculateLightRadius(me.who.Data())); }
        (p.at - me.at).sqr_magnitude() <= radius * radius && p.who.Visible() && (!p.dead || me.dead) && place::in_view(me.at, p.at)
    };
    for f in S.fades.borrow().iter() {
        if let Some(all) = &all { f.others.set(all.iter().any(|p| !p.me && f.covers(p.at) && seen(p))); }
        let to = if f.others.get() || f.covers(me.at) { 0.4 } else { 1.0 };
        let old = f.alpha.get();
        if old == to || !f.r.alive() { continue; }
        let new = if old < to { (old + step).min(to) } else { (old - step).max(to) };
        f.alpha.set(new);
        if new != to { il2::frame::stay(); }
        let c = f.r.color().alpha(new);
        f.r.set_color(c);
        if f.top_r.alive() { f.top_r.set_color(c); }
    }
} }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Cut;
    fn def() -> Def {
        let p = |x: (f32, f32), base: f32, h: i32| Prop { kind: "shelf".into(), cut: Cut { h, w: 100, ..Cut::default() }, at: v2(x.0, base), base, foot: x };
        Def { prop_ppm: 100.0, props: vec![p((0.0, 2.0), 1.0, 200), p((0.0, 3.0), 1.0, 200)], opaque: vec![vec![v2(0.0, 1.0), v2(2.0, 1.0), v2(2.0, 1.6), v2(0.0, 1.6)]], ..Def::default() }
    }
    #[test]
    fn sorted_at_the_back_of_its_block() { let d = def(); assert_eq!((line(&d, &d.props[0]), line(&d, &d.props[1])), (1.6, 1.0)); }
    #[test]
    fn the_narrowest_one_throws_the_shadow() { let d = def(); assert_eq!(occluder(&d, &d.opaque[0]), Some(0)); assert_eq!(occluder(&d, &vec![v2(9.0, 0.0)]), None); }
}
