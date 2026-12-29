//! Places on the floor somebody can walk to, found out once per map. A free circle alone also accepts the hollow inside of a thick wall, which has
//! no collider of its own: only points count that hang together with a player or a vent through a chain of clear casts.
//! ```ignore
//! for (at, room) in spots::reachable(&SEASON) { .. }          // Host, or for the player alone: it is random, not the same everywhere
//! let l = spots::pick(&SEASON, 6);                            // spread over the rooms, 2.5 apart
//! ```
use crate::prelude::*;
use std::rc::Rc;

const REACH: f32 = 0.25;
const STEP: f32 = 6.5;
/// Nothing this close to a thing the use button also wants: that one would win.
const USABLE: f32 = 1.4;
type Found = Rc<Vec<(Vector2, usize)>>;
static FOUND: MainCell<RefCell<Option<(Gc<ShipStatus>, Found)>>> = MainCell::new(RefCell::new(None));

pub fn mask() -> i32 { Constants::ShipAndObjectsMask() }
/// Something solid within this distance.
pub fn blocked(at: Vector2, r: f32) -> bool { Physics2D::OverlapCircleAll(at, r, mask()).iter().any(|c| c.alive() && !c.isTrigger()) }
// `Physics2D.CircleCast` with a distance exists in the engine only
il2::icall! { fn cast(scene: *const i32, from: *const Vector2, r: f32, way: *const Vector2, len: f32, filter: *const ContactFilter2D, hit: *mut RaycastHit2D) = "UnityEngine.PhysicsScene2D::CircleCast_Internal_Injected" }
/// A player fits through from here to there.
pub fn clear(from: Vector2, to: Vector2) -> bool {
    let (d, len) = (to - from, (to - from).magnitude());
    if len < 0.01 { return true; }
    // solid things of these layers, in the usual scene
    let filter = ContactFilter2D { useTriggers: false, useLayerMask: true, useDepth: false, useOutsideDepth: false, useNormalAngle: false, useOutsideNormalAngle: false, layerMask: LayerMask { m_Mask: mask() }, minDepth: 0.0, maxDepth: 0.0, minNormalAngle: 0.0, maxNormalAngle: 0.0 };
    let mut hit = RaycastHit2D { m_Centroid: Vector2::ZERO, m_Point: Vector2::ZERO, m_Normal: Vector2::ZERO, m_Distance: 0.0, m_Fraction: 0.0, m_Collider: 0 };
    cast(&0, &from, REACH, &(d / len), len, &filter, &mut hit);
    hit.m_Collider == 0
}
/// Beside a vent.
fn around(v: Vent) -> [Vector2; 4] { let c = v.transform().position().xy(); [v2(0.7, 0.0), v2(-0.7, 0.0), v2(0.0, -0.6), v2(0.0, 0.6)].map(|o| c + o) }
fn vents(ship: ShipStatus) -> Vec<Vent> { ship.AllVents().iter().filter(|v| v.alive()).collect() }
fn random(a: f32, b: f32) -> f32 { a + (b - a) * Random::value() }
fn shuffle<T>(l: &mut [T]) { for i in (1..l.len()).rev() { l.swap(i, Random::Range_Int32_Int32(0, i as i32 + 1) as usize); } }

/// The place and the number of its room.
pub fn reachable(s: &Season) -> Found {
    let Some(ship) = ShipStatus::Instance().live() else { return Rc::default() };
    if let Some((of, l)) = &*FOUND.borrow() { if of.get().live().is_some_and(|o| o.same(ship)) && !l.is_empty() { return l.clone(); } }
    let l = Rc::new(find(s, ship));
    *FOUND.borrow_mut() = Some((Gc::new(ship), l.clone()));
    l
}
fn find(s: &Season, ship: ShipStatus) -> Vec<(Vector2, usize)> {
    let mut known: Vec<Vector2> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).map(|p| p.GetTruePosition()).collect();
    for v in vents(ship) { let c = v.transform().position().xy(); known.extend(around(v).into_iter().filter(|p| !blocked(*p, 0.3) && clear(c, *p))); }
    let rooms: Vec<Collider2D> = ship.AllRooms().iter().filter(|r| r.alive() && r.roomArea().alive() && r.RoomId() != SystemTypes::Outside).map(|r| r.roomArea()).collect();
    let mut open = Vec::new();
    for (i, area) in rooms.iter().enumerate() {
        let b = area.bounds();
        let (low, high) = (b.center - b.extents, b.center + b.extents);
        let want = (((high.x - low.x) * (high.y - low.y) / 3.0).round() as i32).clamp(8, 60);
        let (mut left, mut tries) = (want, 0);
        while left > 0 && tries < left * 4 {
            tries += 1;
            let p = v2(random(low.x, high.x), random(low.y, high.y));
            if area.OverlapPoint(p) && !blocked(p, 0.42) { open.push((p, i)); left -= 1; }
        }
    }
    let mut usable: Vec<Vector2> = UObject::find_all::<Console>(false).iter().filter(|c| c.alive()).map(|c| c.transform().position().xy()).collect();
    usable.extend(UObject::find_all::<SystemConsole>(false).iter().filter(|c| c.alive()).map(|c| c.transform().position().xy()));
    usable.extend(vents(ship).into_iter().map(|v| v.transform().position().xy()));
    let before = open.len();
    open.retain(|(p, _)| !usable.iter().any(|u| (*u - *p).magnitude() < USABLE));
    let samples = open.len();
    let mut found = Vec::new();
    for _ in 0..8 {
        let mut added = false;
        let mut i = open.len();
        while i > 0 {
            i -= 1;
            let p = open[i].0;
            let mut near: Vec<(f32, Vector2)> = known.iter().map(|k| ((*k - p).magnitude(), *k)).filter(|k| k.0 < STEP).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            if !near.iter().take(6).any(|k| clear(k.1, p)) { continue; }
            known.push(p);
            found.push(open.swap_remove(i));
            added = true;
        }
        if !added || open.is_empty() { break; }
    }
    s.info(format!("[Spots] {} reachable of {samples} sampled points in {} rooms, {} dropped next to {} usables", found.len(), rooms.len(), before - samples, usable.len()));
    found
}
/// `n` of them, one room after the other in random order, 2.5 apart; beside the vents when there are too few.
pub fn pick(s: &Season, n: usize) -> Vec<Vector2> {
    let mut l: Vec<Vector2> = Vec::new();
    let Some(ship) = ShipStatus::Instance().live() else { return l };
    let far = |l: &[Vector2], p: Vector2| !l.iter().any(|x| (*x - p).magnitude() < 2.5);
    let mut rooms: std::collections::BTreeMap<usize, Vec<Vector2>> = Default::default();
    for (p, r) in reachable(s).iter() { rooms.entry(*r).or_default().push(*p); }
    let mut rooms: Vec<Vec<Vector2>> = rooms.into_values().collect();
    for r in &mut rooms { shuffle(r); }
    shuffle(&mut rooms);
    for _ in 0..6 {
        for r in &mut rooms {
            if l.len() >= n { return l; }
            if let Some(i) = r.iter().position(|p| far(&l, *p)) { l.push(r.remove(i)); }
        }
    }
    let mut v = vents(ship);
    shuffle(&mut v);
    for v in v {
        if l.len() >= n { break; }
        let c = v.transform().position().xy();
        if let Some(p) = around(v).into_iter().find(|p| !blocked(*p, 0.42) && clear(c, *p) && far(&l, *p)) { l.push(p); }
    }
    l
}
il2::on_test! {
    // spots <Halloween|ColdCase> [n]
    "spots" => |a| {
        let Some(s) = crate::all().into_iter().find(|s| Some(&s.is.short.replace(' ', "").as_str()) == a.first()) else { return "no such mod".into() };
        let n = a.get(1).and_then(|n| n.parse().ok()).unwrap_or(6);
        format!("{} reachable, {:?}", reachable(s).len(), pick(s, n).iter().map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect::<Vec<_>>())
    };
}
