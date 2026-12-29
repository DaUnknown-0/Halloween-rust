//! Cabinets on the themed maps: the host puts them against the walls, the sweets lie inside, searching takes two seconds.
//! Only a flavour with `Flavor::cabinets()` has them (the candies of Halloween; C# TrickOrTreatCabinets).
use super::{write_at, Treats};
use crate::canvas::Canvas;
use crate::prelude::*;
use crate::{hud, spots};
use common::ui::Kept;

pub const NONE: u8 = 255;
pub(crate) const WIDTH: f32 = 0.8;
pub(crate) const HEIGHT: f32 = 1.0;
const FLOOR: f32 = 22.0 / 200.0;
const DEPTH: f32 = 0.3;
const SEARCH_SECONDS: f32 = 2.0;

#[derive(Clone)]
struct Cabinet {
    index: u8,
    at: Vector2,
    open: bool,
    pending: bool,
    pending_at: f32,
    glow_until: f32,
    go: Gc<GameObject>,
    sr: Gc<SpriteRenderer>,
    glow: Gc<SpriteRenderer>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Source { Key, Mouse, Click, Test }

#[derive(Clone, Copy)]
struct Searching { cab: u8, source: Source, started: f32, from: Vector2 }

#[derive(Default)]
pub(crate) struct State {
    cabs: Vec<Cabinet>,
    placed_for: Gc<ShipStatus>,
    root: Gc<GameObject>,
    searching: Option<Searching>,
    mouse_down_at: Option<f32>,
    back: Gc<SpriteRenderer>,
    fill: Gc<SpriteRenderer>,
}
impl State {
    pub(crate) fn empty(&self) -> bool { self.cabs.is_empty() }
}

fn cab<R>(t: &Treats, f: impl FnOnce(&mut State) -> R) -> R { t.with(|s| f(&mut s.cabs)) }

pub(crate) fn read_list(r: MessageReader) -> Vec<Vector2> {
    let n = r.ReadByte();
    (0..n).map(|_| { let (x, y) = (r.ReadInt16(), r.ReadInt16()); v2(x as f32 / 100.0, y as f32 / 100.0) }).collect()
}

fn round2(v: Vector2) -> Vector2 { v2((v.x * 100.0).round() / 100.0, (v.y * 100.0).round() / 100.0) }

// ------------------------------------------------------------------------------------------------ places

/// Wall spot with its rank: 0 free wall, 2 side wall, 1 in front of furniture.
#[derive(Clone, Copy)]
struct Cand { foot: Vector2, room: usize, tier: u8 }

il2::icall! { fn ray(scene: *const i32, from: *const Vector2, way: *const Vector2, len: f32, filter: *const ContactFilter2D, hit: *mut RaycastHit2D) = "UnityEngine.PhysicsScene2D::Raycast_Internal_Injected" }

/// The nearest solid thing on the way, and whether it is a wall of the map.
fn first_hit(from: Vector2, way: Vector2, len: f32, mask: i32) -> Option<(RaycastHit2D, bool)> {
    let filter = ContactFilter2D { useTriggers: false, useLayerMask: true, useDepth: false, useOutsideDepth: false, useNormalAngle: false, useOutsideNormalAngle: false, layerMask: LayerMask { m_Mask: mask }, minDepth: 0.0, maxDepth: 0.0, minNormalAngle: 0.0, maxNormalAngle: 0.0 };
    let mut hit = RaycastHit2D { m_Centroid: Vector2::ZERO, m_Point: Vector2::ZERO, m_Normal: Vector2::ZERO, m_Distance: 0.0, m_Fraction: 0.0, m_Collider: 0 };
    ray(&0, &from, &way, len, &filter, &mut hit);
    if hit.m_Collider == 0 { return None; }
    let wall = Physics2D::OverlapCircleAll(hit.m_Point, 0.05, mask).iter().any(|c| c.alive() && c.GetInstanceID() == hit.m_Collider && c.gameObject().name().to_string().starts_with("Wall_"));
    Some((hit, wall))
}

fn props() -> Vec<SpriteRenderer> {
    let root = GameObject::Find("Atlas_Props");
    if !root.alive() { return Vec::new(); }
    root.all_in_children::<SpriteRenderer>(false).iter().filter(|r| r.alive()).collect()
}
const USABLE_PROPS: [&str; 6] = ["wandteppich", "drehregal", "speiseaufzug", "tunneleingang", "standuhr", "kandelaber"];

/// What a cabinet keeps away from: `near` closer things (consoles, vents), `far` what takes the use button.
struct Keep { near: Vec<Vector2>, far: Vec<Vector2>, doors: Vec<Vector2>, boxes: Vec<(Vector2, Vector2)> }

fn keep(t: &Treats, ship: ShipStatus) -> Keep {
    macro_rules! places { ($class:ty) => { UObject::find_all::<$class>(false).iter().filter(|c| c.alive()).map(|c| c.transform().position().xy()) } }
    let mut near: Vec<Vector2> = places!(Console).collect();
    near.extend(ship.AllVents().iter().filter(|v| v.alive()).map(|v| v.transform().position().xy()));
    let mut far: Vec<Vector2> = places!(SystemConsole).collect();
    far.extend(places!(MapConsole));
    far.extend(places!(OptionsConsole));
    far.extend(places!(DeconControl));
    far.extend(places!(PlatformConsole));
    far.extend(places!(ZiplineConsole));
    let mut boxes = Vec::new();
    for r in props() {
        let b = r.bounds();
        let name = r.gameObject().name().to_string().to_lowercase();
        if USABLE_PROPS.iter().any(|k| name.starts_with(&format!("prop_{k}"))) { far.push(v2(b.center.x, b.center.y - b.extents.y)); }
        if r.sprite().alive() && b.extents.x * 2.0 * (b.extents.y * 2.0) <= 10.0 { boxes.push((v2(b.center.x, b.center.y), v2(b.extents.x, b.extents.y))); }
    }
    far.extend(atlas_use_spots());
    if let Some(c) = t.flavor.cabinets() { far.extend(c.keep_free()); }
    let doors = ship.AllDoors().iter().filter(|d| d.alive()).map(|d| d.transform().position().xy()).collect();
    Keep { near, far, doors, boxes }
}

/// The use spots the maps publish, "x;y|x;y".
fn atlas_use_spots() -> Vec<Vector2> {
    let Some(text) = il2::host::data("UnknownsAtlas.UseSpots").as_text() else { return Vec::new() };
    text.split('|').filter_map(|p| { let (x, y) = p.split_once(';')?; Some(v2(x.parse().ok()?, y.parse().ok()?)) }).collect()
}

fn near_any(l: &[Vector2], p: Vector2, r: f32) -> bool { l.iter().any(|q| (*q - p).sqr_magnitude() < r * r) }
fn over_props(boxes: &[(Vector2, Vector2)], foot: Vector2) -> bool {
    let (c, e) = (v2(foot.x, foot.y + HEIGHT * 0.5), v2(WIDTH * 0.45, HEIGHT * 0.5));
    boxes.iter().any(|(bc, be)| (bc.x - c.x).abs() <= be.x + e.x && (bc.y - c.y).abs() <= be.y + e.y)
}

/// Against the wall above this point.
fn try_north(p: Vector2, room: usize, masks: (i32, i32), k: &Keep, strict: bool) -> Option<Cand> {
    let (mask, full) = masks;
    let (hit, wall) = first_hit(p, v2(0.0, 1.0), 7.0, mask)?;
    if !wall || hit.m_Normal.y > -0.8 { return None; }
    let wy = hit.m_Point.y;
    let foot = v2(p.x, wy - DEPTH);
    if foot.y - p.y < -0.05 { return None; }
    for dx in [-0.36, 0.36] {
        let (h, wall) = first_hit(v2(foot.x + dx, foot.y - 0.15), v2(0.0, 1.0), 1.2, mask)?;
        if !wall || (h.m_Point.y - wy).abs() > 0.08 { return None; }
    }
    let blocked = |at: Vector2, r: f32| Physics2D::OverlapCircleAll(at, r, full).iter().any(|c| c.alive() && !c.isTrigger());
    if blocked(foot, 0.2) || blocked(foot + v2(-0.3, 0.0), 0.2) || blocked(foot + v2(0.3, 0.0), 0.2) || blocked(foot + v2(0.0, -1.0), 0.32) { return None; }
    let front = foot + v2(0.0, -0.45);
    if blocked(front, 0.3) || !spots::clear(p, front) { return None; }
    if near_any(&k.near, foot, 1.3) || near_any(&k.near, front, 1.1) || near_any(&k.doors, foot, 1.6) || near_any(&k.far, foot, 2.4) || near_any(&k.far, front, 2.2) { return None; }
    let tier = if over_props(&k.boxes, foot) { 1 } else { 0 };
    if tier == 1 && strict { return None; }
    Some(Cand { foot, room, tier })
}

/// Against a wall beside this point.
fn try_side(p: Vector2, way: f32, room: usize, masks: (i32, i32), k: &Keep, strict: bool) -> Option<Cand> {
    let (mask, full) = masks;
    let dir = v2(way, 0.0);
    let (hit, wall) = first_hit(p, dir, 6.0, mask)?;
    if !wall || hit.m_Normal.x.abs() < 0.8 { return None; }
    let wx = hit.m_Point.x;
    let foot = v2(wx - way * (WIDTH * 0.5 + 0.08), p.y);
    for dy in [-0.3, 0.3] {
        let (h, wall) = first_hit(v2(foot.x, foot.y + dy), dir, 1.2, mask)?;
        if !wall || (h.m_Point.x - wx).abs() > 0.08 { return None; }
    }
    let blocked = |at: Vector2, r: f32| Physics2D::OverlapCircleAll(at, r, full).iter().any(|c| c.alive() && !c.isTrigger());
    if blocked(foot, 0.25) || blocked(foot + v2(0.0, 0.45), 0.2) || blocked(foot - dir * 1.0, 0.32) { return None; }
    let front = foot - dir * 0.5 + v2(0.0, -0.15);
    if !spots::clear(p, front) { return None; }
    if near_any(&k.near, foot, 1.3) || near_any(&k.doors, foot, 1.6) || near_any(&k.far, foot, 2.4) || near_any(&k.far, front, 2.2) { return None; }
    if strict && over_props(&k.boxes, foot) { return None; }
    Some(Cand { foot, room, tier: 2 })
}

fn shuffle<T>(l: &mut [T]) { for i in (1..l.len()).rev() { l.swap(i, super::random(i + 1)); } }

/// Spread over the rooms, the hallways last, at least 2.6 (then 1.5) apart.
fn place(t: &Treats, ship: ShipStatus, n: usize) -> Vec<(Vector2, String)> {
    let reach = spots::reachable(t.flavor.season());
    let masks = (Constants::ShipAndObjectsMask(), Constants::ShipAndAllObjectsMask());
    let k = keep(t, ship);
    let strict = t.flavor.cabinets().and_then(|c| c.style()) == Some("villa");
    let cands: Vec<Cand> = reach.iter().filter_map(|(p, room)| {
        try_north(*p, *room, masks, &k, strict).or_else(|| try_side(*p, if super::random(2) == 0 { -1.0 } else { 1.0 }, *room, masks, &k, strict))
    }).collect();
    // the same numbering of the rooms as `spots` uses
    let rooms: Vec<PlainShipRoom> = ship.AllRooms().iter().filter(|r| r.alive() && r.roomArea().alive() && r.RoomId() != SystemTypes::Outside).collect();
    let hall = |i: usize| rooms.get(i).is_some_and(|r| r.RoomId() == SystemTypes::Hallway);
    let mut grouped: std::collections::BTreeMap<usize, Vec<Cand>> = Default::default();
    for c in &cands { grouped.entry(c.room).or_default().push(*c); }
    let mut by_room: Vec<(usize, Vec<Cand>)> = grouped.into_iter().collect();
    for (_, l) in &mut by_room {
        shuffle(l);
        l.sort_by_key(|c| match c.tier { 0 => 0, 2 => 1, _ => 2 });
    }
    shuffle(&mut by_room);
    by_room.sort_by_key(|(i, _)| hall(*i) as u8);
    let mut picked: Vec<Cand> = Vec::new();
    let spread = |picked: &[Cand], p: Vector2, min: f32| picked.iter().all(|q| {
        let d = q.foot - p;
        if d.y.abs() < 0.5 { d.x.abs() >= min.max(WIDTH + 0.6) } else { d.sqr_magnitude() >= min * min }
    });
    for min in [2.6, 1.5] {
        for _ in 0..40 {
            if picked.len() >= n { break; }
            let mut any = false;
            for (_, l) in &mut by_room {
                if picked.len() >= n { break; }
                if let Some(i) = l.iter().position(|c| spread(&picked, c.foot, min)) { picked.push(l.remove(i)); any = true; }
            }
            if !any { break; }
        }
    }
    let used: std::collections::BTreeSet<usize> = picked.iter().map(|c| c.room).collect();
    t.info(format!("cabinets: {}/{n} placed in {} rooms from {} wall spots (tier {}/{}/{}).", picked.len(), used.len(), cands.len(),
        picked.iter().filter(|c| c.tier == 0).count(), picked.iter().filter(|c| c.tier == 1).count(), picked.iter().filter(|c| c.tier == 2).count()));
    picked.into_iter().map(|c| (c.foot, rooms.get(c.room).map_or_else(|| "?".into(), |r| format!("{:?}", r.RoomId())))).collect()
}

// ------------------------------------------------------------------------------------------------ the host and the messages

impl Treats {
    pub(crate) fn style(&self) -> Option<&'static str> { if ShipStatus::Instance().alive() { self.flavor.cabinets().and_then(|c| c.style()) } else { None } }
    pub(crate) fn search_range(&self) -> f32 { self.reach().max(0.95) }

    /// Once per map: places the cabinets and tells everybody.
    pub(crate) fn host_cabinets(&'static self, n: usize) {
        let Some(ship) = ShipStatus::Instance().live() else { return };
        if cab(self, |s| !s.cabs.is_empty() && s.placed_for.live().is_some_and(|p| p.same(ship))) { return; }
        let picked = place(self, ship, n.min(200));
        let list: Vec<Vector2> = picked.iter().map(|(p, _)| round2(*p)).collect();
        self.send(6, |w| { w.Write_Byte(list.len() as u8); for p in &list { write_at(w, *p); } });
        self.apply_cabinets(list);
    }
    /// So many places of cabinets, in random order.
    pub(crate) fn host_fill(&self, want: usize) -> Vec<Vector2> {
        let mut l: Vec<Vector2> = cab(self, |s| s.cabs.iter().map(|c| c.at).collect());
        shuffle(&mut l);
        l.truncate(want);
        l
    }
    pub(crate) fn apply_cabinets(&'static self, list: Vec<Vector2>) {
        drop_objects(self);
        let ship = ShipStatus::Instance().live();
        cab(self, |s| {
            s.cabs = list.iter().enumerate().map(|(i, p)| Cabinet { index: i as u8, at: *p, open: false, pending: false, pending_at: 0.0, glow_until: 0.0, go: Gc::default(), sr: Gc::default(), glow: Gc::default() }).collect();
            s.placed_for = ship.map(Gc::new).unwrap_or_default();
        });
        self.step("Treats", || rebuild(self));
        self.info(format!("cabinets of the round ({}): {} {}", self.style().unwrap_or("?"), list.len(), list.iter().enumerate().map(|(i, p)| format!("[{i} {:.1},{:.1}]", p.x, p.y)).collect::<Vec<_>>().join(" ")));
    }
    /// The cabinet a sweet at this place lies in.
    pub(crate) fn cabinet_of(&self, at: Vector2) -> u8 { cab(self, |s| s.cabs.iter().find(|c| (c.at - at).sqr_magnitude() < 0.0004).map_or(NONE, |c| c.index)) }
    pub(crate) fn cabinets_spawned(&'static self) {
        self.cancel_search();
        cab(self, |s| for c in &mut s.cabs { c.open = false; c.pending = false; });
        refresh(self, None);
        let n = cab(self, |s| s.cabs.len());
        if n == 0 { return; }
        let inside: Vec<(u8, u8)> = self.candies().iter().filter(|c| c.cab != NONE).map(|c| (c.cab, c.kind)).collect();
        let names = self.flavor.kind_names();
        self.info(format!("part {}: {} of {} in {n} cabinets: {}", self.phase(), inside.len(), self.candies().len(), inside.iter().map(|(c, k)| format!("{c}={}", names[*k as usize])).collect::<Vec<_>>().join(" ")));
    }

    fn request_search(&'static self, idx: u8) {
        let Some(me) = now::me().filter(|p| common::net::alive(*p)) else { return };
        if !cab(self, |s| s.cabs.iter().any(|c| c.index == idx && !c.open && !c.pending)) { return; }
        let phase = self.phase();
        if now::am_host() { return self.host_search(me, phase, idx); }
        let t = engine::time();
        cab(self, |s| if let Some(c) = s.cabs.iter_mut().find(|c| c.index == idx) { c.pending = true; c.pending_at = t; });
        self.send(7, |w| { w.Write_Byte(phase); w.Write_Byte(idx); });
    }
    pub(crate) fn host_search(&'static self, p: PlayerControl, ph: u8, idx: u8) {
        if !now::am_host() || !p.alive() || !common::net::alive(p) || Self::in_meeting() || ph != self.phase() { return; }
        let Some(at) = cab(self, |s| s.cabs.iter().find(|c| c.index == idx && !c.open).map(|c| c.at)) else { return };
        let d = (p.GetTruePosition() - at).magnitude();
        if d > self.search_range() + 0.9 { return self.info(format!("search of cabinet {idx} by {} refused: {d:.2} away", common::people::name(p))); }
        let candy = self.candies().into_iter().find(|c| c.cab == idx && !c.eaten);
        let ci = candy.map_or(NONE, |c| c.index);
        let pid = p.PlayerId();
        self.send(8, |w| { w.Write_Byte(ph); w.Write_Byte(idx); w.Write_Byte(pid); w.Write_Byte(ci); });
        self.apply_searched(ph, idx, pid, ci);
        if let Some(c) = candy { self.take_or_eat(p, ph, c.index); }
    }
    pub(crate) fn apply_searched(&'static self, ph: u8, idx: u8, pid: u8, ci: u8) {
        if ph != self.phase() { return; }
        let now = engine::time();
        let was_mine = cab(self, |s| {
            let Some(c) = s.cabs.iter_mut().find(|c| c.index == idx) else { return None };
            c.open = true;
            c.pending = false;
            c.glow_until = now + 1.2;
            Some(s.searching.is_some_and(|q| q.cab == idx))
        });
        let Some(was_mine) = was_mine else { return };
        if was_mine { self.cancel_search(); }
        refresh(self, Some(idx));
        if ci == NONE && now::me().is_some_and(|m| m.PlayerId() == pid) { super::fx::hint(self, say("Leer.", "Empty."), false); }
        let who = now::player(pid).map_or_else(|| pid.to_string(), common::people::name);
        self.info(format!("{who} searched cabinet {idx}: {}.", if ci == NONE { "empty".to_string() } else { format!("{} {ci}", self.flavor.word(false).to_lowercase()) }));
    }
}

// ------------------------------------------------------------------------------------------------ searching

fn start_search(t: &Treats, idx: u8, source: Source) {
    let Some(me) = now::me().filter(|p| common::net::alive(*p)) else { return };
    let from = me.GetTruePosition();
    let now = engine::time();
    let ok = cab(t, |s| {
        if !s.cabs.iter().any(|c| c.index == idx && !c.open && !c.pending) { return false; }
        s.searching = Some(Searching { cab: idx, source, started: now, from });
        true
    });
    if ok { t.info(format!("searching cabinet {idx} ({source:?}).")); }
}
impl Treats {
    pub(crate) fn cancel_search(&self) { self.cancel_because(None) }
    fn cancel_because(&self, why: Option<&str>) {
        let was = cab(self, |s| s.searching.take());
        if let (Some(s), Some(why)) = (was, why) { self.info(format!("search of cabinet {} broken off: {why}.", s.cab)); }
        show_bar(self, false);
    }
}

/// The closed cabinet in reach, the one being searched as long as it is in reach.
pub(crate) fn target(t: &Treats, me: Vector2) -> Option<u8> {
    let range = t.search_range();
    cab(t, |s| {
        if let Some(q) = s.searching {
            if s.cabs.iter().any(|c| c.index == q.cab && !c.open && (c.at - me).magnitude() <= range) { return Some(q.cab); }
        }
        s.cabs.iter().filter(|c| !c.open && !c.pending).map(|c| (c.index, (c.at - me).magnitude())).filter(|c| c.1 <= range).min_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0)
    })
}
pub(crate) fn progress(t: &Treats) -> Option<f32> {
    let now = engine::time();
    cab(t, |s| s.searching.map(|q| ((now - q.started) / SEARCH_SECONDS).clamp(0.0, 1.0)))
}
/// The click on the use button. A held mouse button searches as long as it is held, a touch searches on its own.
pub(crate) fn clicked(t: &'static Treats, idx: u8) {
    if cab(t, |s| s.searching.is_some()) { return; }
    let now = engine::time();
    if Input::GetMouseButton(0) {
        cab(t, |s| s.mouse_down_at = Some(now));
        return start_search(t, idx, Source::Mouse);
    }
    if cab(t, |s| s.mouse_down_at.is_some_and(|d| now - d < 10.0)) { return; }
    start_search(t, idx, Source::Click);
}

fn over_button(b: UseButton) -> bool {
    let Some(cam) = hud::camera() else { return false };
    let w = cam.ScreenToWorldPoint(Input::mousePosition()).xy();
    b.gameObject().all_in_children::<Collider2D>(false).iter().any(|c| c.alive() && c.OverlapPoint(w))
}

/// Every frame: the held search, the start of a search by key or mouse, glow and bar. `button` is the use button when it can be used.
pub(crate) fn tick(t: &'static Treats, button: Option<UseButton>, target: Option<u8>, keys_free: bool) {
    if cab(t, |s| s.cabs.is_empty()) { return; }
    let now = engine::time();
    cab(t, |s| for c in &mut s.cabs { if c.pending && now - c.pending_at > 3.0 { c.pending = false; } });
    if let Some(q) = cab(t, |s| s.searching) {
        let me = now::me().filter(|p| common::net::alive(*p));
        let held = match q.source { Source::Key => Input::GetKey(KeyCode::E), Source::Mouse => Input::GetMouseButton(0), _ => true };
        let why = if me.is_none() { Some("death") }
            else if Treats::in_meeting() { Some("meeting") }
            else if !cab(t, |s| s.cabs.iter().any(|c| c.index == q.cab && !c.open)) { Some("opened by someone else") }
            else if (me.unwrap().GetTruePosition() - q.from).magnitude() > 0.1 { Some("moved") }
            else if target != Some(q.cab) { Some("out of reach") }
            else if !held { Some("released") }
            else { None };
        if why.is_some() { t.cancel_because(why); }
        else if now - q.started >= SEARCH_SECONDS { t.cancel_search(); t.request_search(q.cab); }
    }
    if cab(t, |s| s.searching.is_none()) {
        if let (Some(idx), Some(b)) = (target, button) {
            if Input::GetKeyDown(KeyCode::E) && keys_free { start_search(t, idx, Source::Key); }
            else if Input::GetMouseButtonDown(0) && over_button(b) { cab(t, |s| s.mouse_down_at = Some(now)); start_search(t, idx, Source::Mouse); }
        }
    }
    let p = progress(t).unwrap_or(0.0);
    let (searching, glows) = cab(t, |s| (s.searching.map(|q| q.cab), s.cabs.iter().map(|c| (c.index, c.glow_until, c.glow.clone())).collect::<Vec<_>>()));
    for (idx, until, glow) in glows {
        let Some(g) = glow.live() else { continue };
        let a = if searching == Some(idx) { (0.35 + 0.65 * p) * (0.85 + 0.15 * (now * 9.0).sin()) } else if now < until { ((until - now) / 1.2).clamp(0.0, 1.0) } else { 0.0 };
        g.set_enabled(a > 0.01);
        if a > 0.01 { g.set_color(Color::new(1.0, 1.0, 1.0, a)); }
    }
    bar(t);
}

/// Where the cabinets stand, and which are open.
pub(crate) fn list(t: &Treats) -> Vec<(u8, Vector2, bool)> { cab(t, |s| s.cabs.iter().map(|c| (c.index, c.at, c.open)).collect()) }
/// The test run presses the search without keys.
pub(crate) fn test_search(t: &'static Treats, idx: u8) { start_search(t, idx, Source::Test) }

fn show_bar(t: &Treats, on: bool) {
    let (back, fill) = cab(t, |s| (s.back.clone(), s.fill.clone()));
    for r in [back, fill] { if let Some(r) = r.live() { r.set_enabled(on); } }
}
fn bar(t: &Treats) {
    let q = cab(t, |s| s.searching.and_then(|q| s.cabs.iter().find(|c| c.index == q.cab).map(|c| c.at)));
    let Some(at) = q else { return show_bar(t, false) };
    let (back, fill) = cab(t, |s| (s.back.live(), s.fill.live()));
    let (back, fill) = match (back, fill) {
        (Some(b), Some(f)) => (b, f),
        _ => {
            let b = hud::picture("TreatSearchBarBack", hud::pixel(), 310);
            let f = hud::picture("TreatSearchBarFill", hud::pixel(), 311);
            b.set_color(Color::new(0.06, 0.04, 0.08, 0.85));
            f.set_color(t.flavor.color());
            cab(t, |s| { s.back = Gc::new(b); s.fill = Gc::new(f); });
            (b, f)
        }
    };
    let Some((ui, _)) = hud::on_screen(v3(at.x, at.y + HEIGHT + 0.18, 0.0)) else { return show_bar(t, false) };
    let u = hud::per_world();
    let (w, h, p) = (0.78 * u, 0.11 * u, progress(t).unwrap_or(0.0));
    back.transform().set_position(v3(ui.x, ui.y, -55.0));
    back.transform().set_localScale(v3(w + 0.04 * u, h + 0.04 * u, 1.0));
    fill.transform().set_position(v3(ui.x - w * 0.5 + w * p * 0.5, ui.y, -56.0));
    fill.transform().set_localScale(v3((w * p).max(0.0001), h, 1.0));
    show_bar(t, true);
}

// ------------------------------------------------------------------------------------------------ the objects

fn feet_offset() -> f32 {
    now::me().map(|m| m.transform().position().y - m.GetTruePosition().y).filter(|f| (0.0..=1.0).contains(f)).unwrap_or(0.36)
}
fn rebuild(t: &Treats) {
    drop_objects(t);
    let list: Vec<(u8, Vector2, bool)> = cab(t, |s| s.cabs.iter().map(|c| (c.index, c.at, c.open)).collect());
    if list.is_empty() || !ShipStatus::Instance().alive() { return; }
    let root = cab(t, |s| s.root.live()).unwrap_or_else(|| {
        let g = GameObject::named("TrickOrTreatCabinets");
        g.set_layer(11);
        cab(t, |s| s.root = Gc::new(g));
        g
    });
    let feet = feet_offset();
    let style = t.style().unwrap_or("museum");
    for (idx, at, open) in list {
        let go = GameObject::named(&format!("cabinet{idx}"));
        go.set_layer(11);
        go.transform().SetParent_Transform_Boolean(root.transform(), false);
        go.transform().set_position(v3(at.x, at.y, (at.y + feet) / 1000.0));
        let sr = go.add::<SpriteRenderer>();
        sr.set_sprite(cabinet_sprite(t, style, open as u8));
        let g = GameObject::named("glow");
        g.set_layer(11);
        g.transform().SetParent_Transform_Boolean(go.transform(), false);
        g.transform().set_localPosition(v3(0.0, 0.0, -0.0002));
        let glow = g.add::<SpriteRenderer>();
        glow.set_sprite(cabinet_sprite(t, style, 2));
        glow.set_enabled(false);
        cab(t, |s| if let Some(c) = s.cabs.iter_mut().find(|c| c.index == idx) { c.go = Gc::new(go); c.sr = Gc::new(sr); c.glow = Gc::new(glow); });
    }
}
fn refresh(t: &Treats, only: Option<u8>) {
    let style = t.style().unwrap_or("museum");
    let list: Vec<(bool, Gc<SpriteRenderer>)> = cab(t, |s| s.cabs.iter().filter(|c| only.is_none_or(|i| c.index == i)).map(|c| (c.open, c.sr.clone())).collect());
    for (open, sr) in list { if let Some(sr) = sr.live() { sr.set_sprite(cabinet_sprite(t, style, open as u8)); } }
}
fn drop_objects(t: &Treats) {
    let l: Vec<Gc<GameObject>> = cab(t, |s| s.cabs.iter_mut().map(|c| { c.sr = Gc::default(); c.glow = Gc::default(); std::mem::take(&mut c.go) }).collect());
    for g in l { if let Some(g) = g.live() { UObject::Destroy(g); } }
}
pub(crate) fn clear(t: &Treats) {
    t.cancel_search();
    drop_objects(t);
    let (root, back, fill) = cab(t, |s| {
        s.cabs.clear();
        s.placed_for = Gc::default();
        (std::mem::take(&mut s.root), std::mem::take(&mut s.back), std::mem::take(&mut s.fill))
    });
    if let Some(g) = root.live() { UObject::Destroy(g); }
    for r in [back, fill] { if let Some(r) = r.live() { UObject::Destroy(r.gameObject()); } }
}
impl Treats {
    pub(crate) fn cabinets_clear(&self) { clear(self) }
}

// ------------------------------------------------------------------------------------------------ pictures

static DRAWN: Kept = Kept::new();
const STYLES: [&str; 6] = ["museum", "wald", "park", "train", "villa", "graveyard"];
const STATES: [&str; 3] = ["closed", "open", "glow"];

fn cabinet_sprite(t: &Treats, style: &str, state: u8) -> Sprite {
    let s = t.flavor.season();
    let file = format!("treats.cabinet_{style}_{}.png", STATES[state as usize]);
    if s.has(&file) {
        let sprite = s.sprite(&file, WIDTH, v2(0.5, FLOOR));
        if sprite.alive() { return sprite; }
    }
    let i = STYLES.iter().position(|x| *x == style).unwrap_or(0);
    DRAWN.or((i * 3) as i32 + state as i32, || {
        let mut c = Canvas::new(160, 200);
        if state == 2 { draw_glow(&mut c); } else { draw_cabinet(&mut c, style, state == 1); }
        let tex = c.texture();
        crate::art::cut(tex, crate::art::whole(tex), v2(0.5, FLOOR), 160.0 / WIDTH)
    })
}
static ICON: Kept = Kept::new();
/// The picture of the use button while there is a cabinet to search.
pub(crate) fn search_icon(t: &Treats, width: f32) -> Sprite {
    let s = t.flavor.season();
    let file = "treats.cabinet_search_icon.png";
    if s.has(file) {
        let sprite = s.sprite(file, width, v2(0.5, 0.5));
        if sprite.alive() { return sprite; }
    }
    ICON.or(0, || {
        let mut c = Canvas::new(128, 128);
        draw_search_icon(&mut c);
        c.sprite(width)
    })
}

#[derive(Clone, Copy)]
struct Pal { body: Color, dark: Color, light: Color, trim: Color, inside: Color, handle: Color }
fn rgb(r: f32, g: f32, b: f32) -> Color { Color::new(r, g, b, 1.0) }
fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color { Color::new(r, g, b, a) }
fn palette(style: &str) -> Pal {
    let p = |body, dark, light, trim, inside, handle| Pal { body, dark, light, trim, inside, handle };
    match style {
        "museum" => p(rgb(0.50, 0.32, 0.18), rgb(0.30, 0.18, 0.10), rgb(0.66, 0.46, 0.28), rgb(0.80, 0.64, 0.30), rgb(0.12, 0.10, 0.12), rgb(0.92, 0.78, 0.38)),
        "wald" => p(rgb(0.47, 0.33, 0.19), rgb(0.28, 0.19, 0.10), rgb(0.60, 0.45, 0.27), rgb(0.32, 0.45, 0.20), rgb(0.10, 0.08, 0.06), rgb(0.35, 0.35, 0.36)),
        "park" => p(rgb(0.82, 0.16, 0.18), rgb(0.52, 0.08, 0.12), rgb(0.98, 0.94, 0.88), rgb(0.98, 0.78, 0.22), rgb(0.16, 0.06, 0.14), rgb(0.98, 0.84, 0.30)),
        "train" => p(rgb(0.38, 0.45, 0.52), rgb(0.22, 0.27, 0.32), rgb(0.56, 0.63, 0.70), rgb(0.66, 0.54, 0.30), rgb(0.08, 0.09, 0.11), rgb(0.82, 0.84, 0.86)),
        "villa" => p(rgb(0.32, 0.13, 0.11), rgb(0.18, 0.07, 0.07), rgb(0.44, 0.20, 0.16), rgb(0.78, 0.60, 0.26), rgb(0.07, 0.04, 0.06), rgb(0.90, 0.74, 0.34)),
        _ => p(rgb(0.40, 0.42, 0.38), rgb(0.24, 0.26, 0.24), rgb(0.54, 0.56, 0.50), rgb(0.46, 0.52, 0.40), rgb(0.06, 0.07, 0.06), rgb(0.62, 0.60, 0.52)),
    }
}
fn draw_cabinet(c: &mut Canvas, style: &str, open: bool) {
    let p = palette(style);
    c.ellipse(80.0, 12.0, 72.0, 9.0, rgba(0.0, 0.0, 0.0, 0.45));
    c.rect(14.0, 12.0, 146.0, 26.0, p.dark);
    c.rect(18.0, 24.0, 142.0, 184.0, p.body);
    c.rect(18.0, 24.0, 24.0, 184.0, p.dark);
    c.rect(136.0, 24.0, 142.0, 184.0, p.dark);
    match style {
        "villa" => {
            c.rect(10.0, 180.0, 150.0, 190.0, p.trim);
            c.ellipse(80.0, 188.0, 40.0, 11.0, p.body);
            c.ring(80.0, 188.0, 40.0, 11.0, 2.5, p.trim);
            c.disc(80.0, 196.0, 3.5, p.trim);
        }
        "park" => {
            c.rect(10.0, 180.0, 150.0, 192.0, p.trim);
            for i in 0..7 { let x = i as f32 * 20.0; c.tri(12.0 + x, 192.0, 32.0 + x, 192.0, 22.0 + x, 199.0, if i % 2 == 0 { p.body } else { p.light }); }
        }
        "train" => {
            c.rect(12.0, 182.0, 148.0, 192.0, p.dark);
            for i in 0..6 { c.disc(22.0 + i as f32 * 23.0, 187.0, 2.2, p.handle); }
        }
        "wald" => {
            c.rect(10.0, 180.0, 150.0, 192.0, p.dark);
            c.ellipse(40.0, 193.0, 22.0, 5.0, p.trim);
            c.ellipse(112.0, 194.0, 18.0, 4.0, p.trim);
        }
        "graveyard" => {
            c.rect(12.0, 180.0, 148.0, 190.0, p.dark);
            c.tri(12.0, 190.0, 148.0, 190.0, 80.0, 199.0, p.dark);
        }
        _ => {
            c.rect(10.0, 180.0, 150.0, 192.0, p.trim);
            c.rect(56.0, 183.0, 104.0, 189.0, p.dark);
        }
    }
    let (x0, xm, x1, y0, y1) = (26.0, 80.0, 134.0, 32.0, 174.0);
    if open {
        c.rect(x0, y0, x1, y1, p.inside);
        for i in 1..3 { let y = y0 + i as f32 * 47.0; c.rect(x0, y - 2.0, x1, y + 2.0, p.dark); }
        c.tri(x0, y0, x0, y1, 3.0, y1 - 8.0, p.light);
        c.tri(x0, y0, 3.0, y1 - 8.0, 3.0, y0 + 8.0, p.light);
        c.line(x0 - 2.0, y0 + 2.0, x0 - 2.0, y1 - 2.0, 2.0, p.dark);
        c.tri(x1, y0, x1, y1, 157.0, y1 - 8.0, p.light);
        c.tri(x1, y0, 157.0, y1 - 8.0, 157.0, y0 + 8.0, p.light);
        c.line(x1 + 2.0, y0 + 2.0, x1 + 2.0, y1 - 2.0, 2.0, p.dark);
        c.disc(8.0, (y0 + y1) / 2.0, 3.0, p.handle);
        c.disc(152.0, (y0 + y1) / 2.0, 3.0, p.handle);
        c.line(x0, y1 - 14.0, x0 + 14.0, y1, 1.0, rgba(0.8, 0.8, 0.85, 0.35));
        c.line(x0, y1 - 24.0, x0 + 24.0, y1, 1.0, rgba(0.8, 0.8, 0.85, 0.25));
    } else {
        for (a, b) in [(x0, xm - 2.0), (xm + 2.0, x1)] {
            c.rect(a, y0, b, y1, p.light);
            c.rect(a + 5.0, y0 + 6.0, b - 5.0, y1 - 6.0, p.body);
            draw_door(c, style, p, a + 5.0, y0 + 6.0, b - 5.0, y1 - 6.0);
        }
        c.rect(xm - 2.0, y0, xm + 2.0, y1, p.dark);
        c.disc(xm - 8.0, (y0 + y1) / 2.0, 4.0, p.handle);
        c.disc(xm + 8.0, (y0 + y1) / 2.0, 4.0, p.handle);
        if style == "train" { c.rect(xm - 14.0, y1 - 26.0, xm + 14.0, y1 - 14.0, p.trim); }
    }
    c.outline(rgb(0.06, 0.04, 0.06), 2);
}
fn draw_door(c: &mut Canvas, style: &str, p: Pal, a: f32, b0: f32, b: f32, t: f32) {
    let (w, h, cx) = (b - a, t - b0, (a + b) / 2.0);
    match style {
        "museum" => {
            c.rect(a + 3.0, b0 + h * 0.45, b - 3.0, t - 3.0, rgba(0.55, 0.74, 0.84, 0.75));
            c.line(a + 8.0, t - 10.0, a + w * 0.6, b0 + h * 0.55, 2.0, rgba(1.0, 1.0, 1.0, 0.5));
            c.rect(a + 3.0, b0 + 4.0, b - 3.0, b0 + h * 0.38, p.dark);
        }
        "wald" => {
            for i in 1..5 { let y = b0 + h * i as f32 / 5.0; c.line(a, y, b, y, 1.5, p.dark); }
            c.rect(a, b0 + h * 0.7, b, b0 + h * 0.7 + 5.0, p.handle);
        }
        "park" => {
            for i in 0..4 { let x = a + i as f32 * w / 4.0; c.rect(x, b0, x + w / 8.0, t, p.light); }
            c.disc(cx, t - 16.0, 7.0, p.trim);
        }
        "train" => {
            for i in 0..6 { let y = i as f32 * 7.0; c.rect(a + 4.0, t - 16.0 - y, b - 4.0, t - 13.0 - y, p.dark); }
            c.disc(a + 4.0, b0 + 4.0, 1.8, p.handle);
            c.disc(b - 4.0, b0 + 4.0, 1.8, p.handle);
        }
        "villa" => {
            c.rect(a + 5.0, b0 + 6.0, b - 5.0, t - 18.0, p.dark);
            c.ellipse(cx, t - 18.0, w / 2.0 - 5.0, 10.0, p.dark);
            c.rect(a + 8.0, b0 + 9.0, b - 8.0, t - 20.0, p.light);
            c.ellipse(cx, t - 20.0, w / 2.0 - 8.0, 8.0, p.light);
        }
        _ => {
            c.rect(cx - 2.5, b0 + h * 0.35, cx + 2.5, t - 10.0, p.dark);
            c.rect(cx - 10.0, t - 30.0, cx + 10.0, t - 25.0, p.dark);
            c.line(a + 4.0, b0 + 10.0, a + 14.0, b0 + 30.0, 1.2, rgba(0.1, 0.1, 0.1, 0.7));
        }
    }
}
/// An orange rim around the outline of the cabinet.
fn draw_glow(c: &mut Canvas) {
    let mut sil = Canvas::new(160, 200);
    sil.rect(14.0, 12.0, 146.0, 192.0, Color::new(1.0, 1.0, 1.0, 1.0));
    let mut rim = sil.clone();
    rim.outline(rgb(1.0, 0.72, 0.25), 6);
    for y in 0..200 {
        for x in 0..160 {
            if sil.at(x, y).a > 0.01 { continue; }
            let q = rim.at(x, y);
            if q.a > 0.0 { c.rect(x as f32, y as f32, x as f32 + 1.0, y as f32 + 1.0, rgba(q.r, q.g, q.b, q.a * 0.9)); }
        }
    }
}
fn draw_search_icon(c: &mut Canvas) {
    let p = palette("villa");
    c.rect(18.0, 14.0, 78.0, 104.0, p.body);
    c.rect(22.0, 20.0, 47.0, 98.0, p.light);
    c.rect(49.0, 20.0, 74.0, 98.0, p.light);
    c.disc(44.0, 58.0, 3.0, p.handle);
    c.disc(52.0, 58.0, 3.0, p.handle);
    c.line(86.0, 46.0, 114.0, 16.0, 11.0, rgb(0.30, 0.20, 0.12));
    c.disc(78.0, 60.0, 26.0, rgba(0.70, 0.86, 0.95, 0.55));
    c.ring(78.0, 60.0, 26.0, 26.0, 7.0, rgb(0.92, 0.92, 0.95));
    c.line(66.0, 74.0, 74.0, 80.0, 3.0, rgba(1.0, 1.0, 1.0, 0.8));
    c.outline(rgb(0.06, 0.04, 0.06), 3);
}
