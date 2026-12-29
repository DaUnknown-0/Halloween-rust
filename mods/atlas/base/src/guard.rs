//! Something closes where the local player stands (a tree falls, a hatch shuts): he goes back to where he came from.
use crate::{figure, frame, place};
use common::now;
use game::*;
use il2::prelude::*;
use std::collections::VecDeque;

/// Where he was during the last five seconds.
static TRAIL: MainCell<RefCell<VecDeque<(f32, Vector2)>>> = MainCell::new(RefCell::new(VecDeque::new()));
every_frame! { TRACK @2; while { place::active() } {
    let (now, Some(me)) = (engine::time(), frame::me()) else { return };
    let mut l = TRAIL.borrow_mut();
    if l.back().is_some_and(|b| now < b.0 + 0.05 && now >= b.0) { return; }
    l.push_back((now, me.at));
    while l.front().is_some_and(|f| !(0.0..=5.0).contains(&(now - f.0))) { l.pop_front(); }
} }
/// Call it before the collider is switched on.
pub fn clear(c: BoxCollider2D, what: &str) {
    let t = c.transform();
    let part = |v: Vector2| { let w = t.TransformVector(v.xy0()); v2(w.x.abs(), w.y.abs()) };
    let s = c.size();
    clear_area(t.TransformPoint(c.offset().xy0()).xy(), part(v2(s.x, 0.0)) + part(v2(0.0, s.y)), what);
}
pub fn clear_area(center: Vector2, size: Vector2, what: &str) {
    let Some(me) = now::me().filter(|m| !now::dead(*m) && !m.inVent()) else { return };
    let Some(body) = me.Collider().live().filter(|c| c.enabled()) else { return };
    let feet = me.GetTruePosition();
    let half = size * 0.5 + Vector2::ONE * (body.bounds().extents.x + 0.06);
    let trail = TRAIL.borrow();
    let Some(to) = way_out(feet, center, half, size, trail.iter().rev().map(|t| t.1)) else { return };
    drop(trail);
    let at = me.transform().position().xy() - feet + to;
    if guard(|| me.NetTransform().RpcSnapTo(at)).is_err() { figure::put(me, at); }
    figure::stop(me);
    info!("[Atlas/Block] {what} closed on the local player: moved from ({:.2},{:.2}) to ({:.2},{:.2})", feet.x, feet.y, to.x, to.y);
}
fn way_out(feet: Vector2, center: Vector2, half: Vector2, size: Vector2, mut trail: impl Iterator<Item = Vector2>) -> Option<Vector2> {
    let (min, max) = (center - half, center + half);
    let inside = |p: Vector2| p.x > min.x && p.x < max.x && p.y > min.y && p.y < max.y;
    if !inside(feet) { return None; }
    let side = |low: bool, a: f32, b: f32| if low { a } else { b };
    Some(match trail.find(|p| !inside(*p)) {
        Some(f) => {
            let out = |v: f32, a: f32, b: f32| (a - v).max(v - b).max(0.0);
            if out(f.x, min.x, max.x) >= out(f.y, min.y, max.y) { v2(side(f.x < min.x, min.x, max.x), feet.y.clamp(min.y, max.y)) } else { v2(feet.x.clamp(min.x, max.x), side(f.y < min.y, min.y, max.y)) }
        }
        None if size.x < size.y => v2(side(feet.x < center.x, min.x, max.x), feet.y),
        None => v2(feet.x, side(feet.y < center.y, min.y, max.y)),
    })
}

#[cfg(test)]
#[test]
fn back_where_he_came_from() {
    let out = |feet: Vector2, trail: &[Vector2]| way_out(feet, Vector2::ZERO, v2(2.0, 0.5), v2(4.0, 1.0), trail.iter().copied());
    assert_eq!(out(v2(0.5, 0.1), &[v2(0.5, -0.2), v2(0.4, -0.9)]), Some(v2(0.5, -0.5)));
    assert_eq!(out(v2(0.5, 0.1), &[]), Some(v2(0.5, 0.5)));
    assert_eq!(out(v2(1.5, 0.1), &[v2(3.0, 0.2)]), Some(v2(2.0, 0.1)));
    assert_eq!(out(v2(0.5, 0.6), &[]), None);
}
