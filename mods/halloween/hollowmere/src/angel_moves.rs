//! The breakout: the angels blink at those who watch them, too much looking away fills their wrath, two seals have to be held, else the angels
//! of the gallery walk. The host decides and moves, the clients follow (C# HollowmereWorld.AngelMove).
use crate::angels::{self, Angels, Sight, REACH, TICK};
use crate::sound::{CLICK, GRIND, WHOOSH};
use crate::{net, options};
use atlas_base::uses::{self, Spot};
use atlas_base::place;
use il2::host;
use atlas_base::prelude::*;
use il2::net_fn;
use std::collections::{BTreeMap, VecDeque};
use tor::{HudManagerStartPatch as Hud};

pub const SUB_MOVE: u8 = 11;
pub const SUB_BREAKOUT: u8 = 12;
pub const SUB_SEAL: u8 = 13;
pub const SUB_BLINK: u8 = 14;
const JUMP_MAX: f32 = 1.5;
const JUMP_KEEP: f32 = 0.8;
const RAMPAGE_EVERY: f32 = 0.6;
const BLINK_MIN: f32 = 8.0;
const BLINK_MAX: f32 = 14.0;
const WRATH_FULL: f32 = 100.0;
const WRATH_AWAY: f32 = 0.6;
const WRATH_NEAR: f32 = 0.4;
const WRATH_NEAR_DIST: f32 = 3.0;
const WRATH_CALM: f32 = 0.25;
const WRATH_REST: f32 = 60.0;
const BREAKOUT_SECS: f32 = 45.0;
const SEAL_REACH: f32 = 0.9;
const SEAL_HOST_REACH: f32 = 1.4;
const SEAL_HOLD: f32 = 1.0;
const CELL: f32 = 0.5;
const WALLS: i32 = (1 << 9) | (1 << 12);
const SEALS: [Vector2; 2] = [Vector2 { x: 41.3 - 17.0, y: 14.0 - 14.9 }, Vector2 { x: 41.3 - 17.0, y: 14.0 - 19.4 }];
const RED: Color = Color::rgb(1.0, 0.35, 0.35);
const HELD: Color = Color::rgb(0.6, 1.0, 0.7);
const LID_CLOSE: f32 = 0.07;
const LID_HOLD: f32 = 0.06;
const LID_OPEN: f32 = 0.09;

#[derive(Default)]
struct Grid { min: Vector2, w: usize, h: usize, walk: Vec<bool>, pass: Vec<u8> }
impl Grid {
    fn pos(&self, i: usize) -> Vector2 { self.min + v2((i % self.w) as f32 * CELL, (i / self.w) as f32 * CELL) }
    fn cell(&self, p: Vector2) -> Option<usize> {
        let (x, y) = (((p.x - self.min.x) / CELL).round_ties_even(), ((p.y - self.min.y) / CELL).round_ties_even());
        (x >= 0.0 && y >= 0.0 && (x as usize) < self.w && (y as usize) < self.h).then(|| y as usize * self.w + x as usize)
    }
    /// Breadth first from `from` to the cells next to a target.
    fn path(&self, from: Vector2, targets: &[Vector2]) -> Option<Vec<usize>> {
        let start = self.cell(from)?;
        let mut goal = vec![false; self.walk.len()];
        let mut any = false;
        for t in targets {
            let Some(c) = self.cell(*t) else { continue };
            let (cx, cy) = ((c % self.w) as i32, (c / self.w) as i32);
            for dy in -2..=2 {
                for dx in -2..=2 {
                    let (x, y) = (cx + dx, cy + dy);
                    if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { continue; }
                    let n = y as usize * self.w + x as usize;
                    if self.walk[n] && (self.pos(n) - *t).magnitude() <= 0.7 { goal[n] = true; any = true; }
                }
            }
        }
        if !any { return None; }
        let mut prev = vec![usize::MAX; self.walk.len()];
        let mut queue = VecDeque::from([start]);
        prev[start] = start;
        while let Some(c) = queue.pop_front() {
            if goal[c] {
                let mut path = vec![c];
                let mut at = c;
                while at != start { at = prev[at]; path.push(at); }
                path.reverse();
                return Some(path);
            }
            let (x, y) = (c % self.w, c / self.w);
            let first = c == start;
            let next = [
                (x + 1 < self.w).then(|| (c + 1, self.pass[c] & 1 != 0 || first)),
                (x > 0).then(|| (c - 1, self.pass[c - 1] & 1 != 0 || first)),
                (y + 1 < self.h).then(|| (c + self.w, self.pass[c] & 2 != 0 || first)),
                (y > 0).then(|| (c - self.w, self.pass[c - self.w] & 2 != 0 || first)),
            ];
            for (n, open) in next.into_iter().flatten() {
                if open && prev[n] == usize::MAX && self.walk[n] { prev[n] = c; queue.push_back(n); }
            }
        }
        None
    }
}

#[derive(Default)]
struct Moves {
    ready: Cell<bool>,
    failed: Cell<bool>,
    grid: RefCell<Grid>,
    colliders: RefCell<Vec<Option<Gc<Collider2D>>>>,
    next_jump: RefCell<Vec<f32>>,
    blink_at: RefCell<BTreeMap<u8, f32>>,
    blinking: RefCell<Vec<u8>>,
    wrath: Cell<f32>,
    rest: Cell<f32>,
    /// 0 quiet, 1 the seals have to be held, 2 the angels are loose.
    phase: Cell<u8>,
    since: Cell<f32>,
    both_since: Cell<Option<f32>>,
    holders: RefCell<Vec<(u8, usize)>>,
    mine: Cell<Option<usize>>,
    seals: RefCell<Vec<Gc<SpriteRenderer>>>,
    arrows: RefCell<Vec<tor::Arrow>>,
    spots: RefCell<Vec<Spot>>,
}
struct State { m: Moves, text: Held<TextMeshPro>, lids: RefCell<Vec<Gc<SpriteRenderer>>>, blink: Cell<Option<f32>> }
static S: MainCell<State> = MainCell::new(State { m: Moves { ready: Cell::new(false), failed: Cell::new(false), grid: RefCell::new(Grid { min: Vector2::ZERO, w: 0, h: 0, walk: Vec::new(), pass: Vec::new() }), colliders: RefCell::new(Vec::new()), next_jump: RefCell::new(Vec::new()), blink_at: RefCell::new(BTreeMap::new()), blinking: RefCell::new(Vec::new()), wrath: Cell::new(0.0), rest: Cell::new(0.0), phase: Cell::new(0), since: Cell::new(0.0), both_since: Cell::new(None), holders: RefCell::new(Vec::new()), mine: Cell::new(None), seals: RefCell::new(Vec::new()), arrows: RefCell::new(Vec::new()), spots: RefCell::new(Vec::new()) }, text: Held::new(TextMeshPro::NULL), lids: RefCell::new(Vec::new()), blink: Cell::new(None) });

fn m() -> &'static Moves { &S.m }
pub fn rampage() -> bool { m().phase.get() == 2 }
pub fn phase() -> u8 { m().phase.get() }
pub fn test_phase(p: u8) -> String { set_phase(p.min(2), true); format!("phase {p}, ready {}", m().ready.get()) }
/// No emergency meeting while the angels are up.
pub fn blocked() -> bool { m().phase.get() != 0 }
pub fn blinking(id: u8) -> bool { m().blinking.borrow().contains(&id) }
pub fn rampage_can_kill(p: PlayerControl, at: Vector2) -> bool {
    !p.inVent() && !p.onLadder() && (p.GetTruePosition() - at).magnitude() <= REACH && angels::point_in_sight(p.GetTruePosition(), at + v2(0.0, 0.3), 99.0, 99.0, 99.0)
}

pub fn start() {
    net::on(SUB_MOVE, moved_told);
    net::on(SUB_BREAKOUT, breakout_told);
    net::on(SUB_SEAL, seal_told);
    net::on(SUB_BLINK, blink_told);
    blink_toggle();
}
/// The switch for the eyelids in the Mod Options of Forgotten Fixes.
fn blink_toggle() {
    if host::api().is_none() { return; }
    let told = guard(|| season::ff::toggle(|| "Angel Blink Effect".into(), || hw_base::BLINK.get(), |v| hw_base::BLINK.set(v)));
    if let Err(e) = told { warning!("[Halloween/Villa] blink toggle not registered: {e}"); }
}

pub fn reset() {
    let s = m();
    s.ready.set(false);
    s.failed.set(false);
    *s.grid.borrow_mut() = Grid::default();
    s.colliders.borrow_mut().clear();
    s.next_jump.borrow_mut().clear();
    s.blink_at.borrow_mut().clear();
    s.blinking.borrow_mut().clear();
    s.wrath.set(0.0);
    s.rest.set(0.0);
    s.phase.set(0);
    s.both_since.set(None);
    s.holders.borrow_mut().clear();
    s.mine.set(None);
}
pub fn gone() {
    let s = m();
    remove_arrows();
    hide_hud();
    if let Some(t) = S.text.get().live() { UObject::Destroy(t.gameObject()); }
    S.text.set(TextMeshPro::NULL);
    for c in s.colliders.take().into_iter().flatten() { if c.alive() { UObject::Destroy(c.gameObject()); } }
    for r in s.seals.take() { if r.alive() { UObject::Destroy(r.gameObject()); } }
    for spot in s.spots.take() { spot.remove(); }
    s.phase.set(0);
}

/// The collision of the movable angels becomes their own (they move), and the grid they walk on is made.
pub fn ready(a: &Angels) {
    let s = m();
    if s.ready.get() || s.failed.get() || !a.slots.iter().any(|x| x.movable) { return; }
    if let Err(e) = guard(|| make_ready(a)) { s.failed.set(true); warning!("[Halloween/Villa] angel movement unavailable: {e}"); }
}
fn make_ready(a: &Angels) {
    Physics2D::SyncTransforms();
    let mut found = 0;
    let mut shapes: Vec<Option<(Option<Vec<Vector2>>, Vector2, Vector2)>> = Vec::new();
    for slot in &a.slots {
        if !slot.movable { shapes.push(None); continue; }
        let at = slot.pos.get();
        let (mut outline, mut size, mut area): (Option<Vec<Vector2>>, Option<(Vector2, Vector2)>, f32) = (None, None, -1.0);
        for c in Physics2D::OverlapCircleAll(at + v2(0.0, 0.12), 0.001, 1 << 12).iter().filter(|c| c.alive()) {
            if !c.transform().parent().live().is_some_and(|p| p.name().is("Atlas_Glass")) { continue; }
            let b = c.bounds();
            let box_size = b.extents * 2.0;
            if box_size.x * box_size.y > area {
                area = box_size.x * box_size.y;
                size = Some((b.center.xy(), box_size.xy()));
                outline = outline_of(c, at);
            }
            c.set_enabled(false);
            found += 1;
        }
        let (size, offset) = size.map_or((v2(0.7, 0.45), v2(0.0, 0.22)), |(center, size)| (size, center - at));
        shapes.push(Some((outline, size, offset)));
    }
    if found == 0 { return; }
    let grid = build_grid();
    let (w, h) = (grid.w, grid.h);
    *m().grid.borrow_mut() = grid;
    let mut colliders = Vec::new();
    let mut round = 0;
    for (slot, shape) in a.slots.iter().zip(shapes) {
        let Some((outline, size, offset)) = shape else { colliders.push(None); continue };
        // unit scale as C# (SetParent keeps the world size)
        let go = crate::ritual::unit_layer(place::world(), "AngelCollider", 12);
        let at = slot.pos.get();
        go.transform().set_position(v3(at.x, at.y, 0.0));
        let c: Collider2D = match outline {
            Some(points) => { let pc = go.add::<PolygonCollider2D>(); pc.set_points(vectors2(&points)); round += 1; pc.up() }
            None => { let bc = go.add::<BoxCollider2D>(); bc.set_size(size); bc.set_offset(offset); bc.up() }
        };
        colliders.push(Some(Gc::new(c)));
    }
    let s = m();
    *s.colliders.borrow_mut() = colliders;
    *s.next_jump.borrow_mut() = vec![0.0; a.slots.len()];
    s.ready.set(true);
    info!("[Halloween/Villa] angel movement ready: grid {w}x{h}, {found} static collider(s) swapped, {round} round");
}
/// The outline of a round footprint, around the foot of the angel.
fn outline_of(c: Collider2D, origin: Vector2) -> Option<Vec<Vector2>> {
    let poly = c.cast::<PolygonCollider2D>().some()?;
    let src = poly.points();
    if src.len() <= 4 { return None; }
    let offset = poly.offset();
    Some(src.iter().map(|p| poly.transform().TransformPoint((p + offset).xy0()).xy() - origin).collect())
}
fn build_grid() -> Grid {
    let d = place::map();
    let points = d.rooms.iter().flat_map(|r| r.area.iter().copied());
    let (mut min, mut max) = (v2(f32::MAX, f32::MAX), v2(f32::MIN, f32::MIN));
    for q in points { min = v2(min.x.min(q.x), min.y.min(q.y)); max = v2(max.x.max(q.x), max.y.max(q.y)); }
    assert!(min.x <= max.x, "no room areas");
    let (w, h) = (((max.x - min.x) / CELL).ceil() as usize + 1, ((max.y - min.y) / CELL).ceil() as usize + 1);
    let mut g = Grid { min, w, h, walk: Vec::new(), pass: vec![0; w * h] };
    // triggers do not count: the open doors have them, and nobody is stopped by them (C# counts them and keeps the angels out of the house)
    g.walk = (0..w * h).map(|i| Physics2D::OverlapCircleAll(g.pos(i), 0.28, WALLS).iter().all(|c| c.isTrigger())).collect();
    let open = |a: Vector2, b: Vector2| !PhysicsHelpers::AnythingBetween(a, b, WALLS, false);
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !g.walk[i] { continue; }
            let c = g.pos(i);
            if x + 1 < w && g.walk[i + 1] && open(c, c + v2(CELL, 0.0)) { g.pass[i] |= 1; }
            if y + 1 < h && g.walk[i + w] && open(c, c + v2(0.0, CELL)) { g.pass[i] |= 2; }
        }
    }
    g
}

// ---------------------------------------------------------------------------------------------- the host

/// Those who see an angel blink now and then: for that moment their eyes do not count.
pub fn blink_tick(players: &[PlayerControl], sights: &[Vec<Sight>]) {
    let s = m();
    s.blinking.borrow_mut().clear();
    if !now::am_host() || s.phase.get() == 0 { return; }
    let now = engine::time();
    for (n, p) in players.iter().enumerate() {
        if !sights[n].iter().any(|v| *v != Sight::Hidden) { continue; }
        let id = p.PlayerId();
        let at = s.blink_at.borrow().get(&id).copied();
        let next = now + Random::Range(BLINK_MIN, BLINK_MAX);
        let Some(at) = at else { s.blink_at.borrow_mut().insert(id, next); continue };
        if now < at { continue; }
        s.blinking.borrow_mut().push(id);
        s.blink_at.borrow_mut().insert(id, next);
        net::tell(SUB_BLINK, |w| w.Write_Byte(id));
        show_blink(id);
    }
}

/// The turn of the walking angels, the wrath and the seals. `players` are the living, `sights` theirs.
pub fn host(a: &Angels, players: &[PlayerControl], sights: &[Vec<Sight>]) {
    if !now::am_host() { return; }
    walk(a, players);
    wrath(a, players, sights);
    seals_tick();
}
fn walk(a: &Angels, players: &[PlayerControl]) {
    let s = m();
    if !s.ready.get() || s.phase.get() != 2 { return; }
    let now = engine::time();
    for (i, slot) in a.slots.iter().enumerate() {
        if !slot.movable || slot.watched.get() || now < s.next_jump.borrow().get(i).copied().unwrap_or(f32::MAX) { continue; }
        let targets: Vec<Vector2> = players.iter().filter(|p| !p.inVent() && !p.onLadder()).map(|p| p.GetTruePosition()).collect();
        if targets.is_empty() { continue; }
        s.next_jump.borrow_mut()[i] = now + RAMPAGE_EVERY;
        let Some(path) = s.grid.borrow().path(slot.pos.get(), &targets).filter(|p| p.len() >= 2) else { continue };
        let Some(to) = pick_jump(a, i, &path, &targets, players) else { continue };
        move_angel(a, i, to);
        net::tell(SUB_MOVE, |w| { w.Write_Byte(i as u8); w.Write_Single(to.x); w.Write_Single(to.y); });
    }
}
fn pick_jump(a: &Angels, i: usize, path: &[usize], targets: &[Vector2], players: &[PlayerControl]) -> Option<Vector2> {
    let s = m();
    let from = a.slots[i].pos.get();
    let mut points = Vec::new();
    let (mut walked, mut last) = (0.0, from);
    for c in &path[1..] {
        let c = s.grid.borrow().pos(*c);
        walked += (c - last).magnitude();
        last = c;
        if walked > JUMP_MAX || targets.iter().any(|t| (*t - c).magnitude() < JUMP_KEEP) { break; }
        points.push(c);
    }
    let own = s.colliders.borrow().get(i).and_then(|c| c.as_ref().map(|c| c.get())).filter(|c| c.alive());
    if let Some(c) = own { c.set_enabled(false); }
    let found = points.iter().rev().copied().find(|c| {
        !(c.x >= 12.4 && c.x <= 15.1 && c.y >= 9.3 && c.y <= 10.5)
            && !players.iter().any(|p| (p.GetTruePosition() - *c).magnitude() < 0.55)
            && !a.slots.iter().enumerate().any(|(k, o)| k != i && (o.pos.get() - *c).magnitude() < 0.75)
            && !PhysicsHelpers::AnythingBetween(from + v2(0.0, 0.1), *c + v2(0.0, 0.1), WALLS, false)
    });
    if let Some(c) = own { c.set_enabled(true); }
    found
}
fn shift(a: &Angels, i: usize, delta: Vector2, to: Vector2) {
    let slot = &a.slots[i];
    slot.pos.set(to);
    for p in &slot.pics {
        if !p.r.alive() { continue; }
        let t = p.r.transform();
        t.set_position(t.position() + v3(delta.x, delta.y, delta.y / 1000.0));
        p.at.set(to);
    }
    if let Some(c) = m().colliders.borrow().get(i).and_then(|c| c.as_ref().map(|c| c.get())).filter(|c| c.alive()) { c.transform().set_position(v3(to.x, to.y, 0.0)); }
}
fn move_angel(a: &Angels, i: usize, to: Vector2) {
    let delta = to - a.slots[i].pos.get();
    if delta.sqr_magnitude() < 0.0001 { return; }
    shift(a, i, delta, to);
    let Some(me) = now::me() else { return };
    let vol = (1.0 - (me.GetTruePosition() - to).magnitude() / 8.0).clamp(0.0, 1.0);
    if vol > 0.05 { GRIND.play(0.35 * vol); }
}
fn home(a: &Angels) {
    for (i, slot) in a.slots.iter().enumerate() {
        let delta = slot.home - slot.pos.get();
        if !slot.movable || delta.sqr_magnitude() < 0.0001 { continue; }
        shift(a, i, delta, slot.home);
        if let Some(j) = m().next_jump.borrow_mut().get_mut(i) { *j = 0.0; }
    }
}

fn wrath(a: &Angels, players: &[PlayerControl], sights: &[Vec<Sight>]) {
    let s = m();
    if s.phase.get() != 0 || !options::ANGEL_BREAKOUT.bool() || !options::ANGEL_ATTACK.bool() || !s.ready.get() { return; }
    if engine::time() < s.rest.get() { return; }
    let mut rate = -WRATH_CALM;
    for (n, p) in players.iter().enumerate() {
        let at = p.GetTruePosition();
        let (mut away, mut near) = (false, false);
        for (i, slot) in a.slots.iter().enumerate().filter(|(_, x)| x.movable) {
            away |= sights[n][i] == Sight::Away;
            near |= (at - slot.pos.get()).magnitude() < WRATH_NEAR_DIST;
        }
        if away { rate += WRATH_AWAY; }
        if near { rate += WRATH_NEAR; }
    }
    s.wrath.set((s.wrath.get() + rate * TICK).clamp(0.0, WRATH_FULL));
    if s.wrath.get() < WRATH_FULL || critical() { return; }
    s.wrath.set(0.0);
    set_phase(1, true);
    info!("[Halloween/Villa] angel breakout: wrath full, seals needed");
}
fn critical() -> bool {
    ShipStatus::Instance().live().is_some_and(|ship| ship.Systems().iter()
        .filter(|(k, _)| [SystemTypes::Reactor, SystemTypes::Laboratory, SystemTypes::LifeSupp, SystemTypes::HeliSabotage].contains(k))
        .any(|(_, v)| v.obj().cast::<ICriticalSabotage>().some().is_some_and(|c| c.IsActive())))
}
fn seals_tick() {
    let s = m();
    if s.phase.get() != 1 { return; }
    let now = engine::time();
    let players = now::players();
    s.holders.borrow_mut().retain(|(id, k)| players.iter().any(|p| p.PlayerId() == *id && now::data(*p).is_some_and(|d| !d.IsDead() && !d.Disconnected()) && (p.GetTruePosition() - SEALS[*k]).magnitude() <= SEAL_HOST_REACH));
    let both = (0..SEALS.len()).all(|k| s.holders.borrow().iter().any(|h| h.1 == k));
    if both {
        let since = s.both_since.get().unwrap_or(now);
        s.both_since.set(Some(since));
        if now - since >= SEAL_HOLD {
            set_phase(0, true);
            s.rest.set(now + WRATH_REST);
            info!("[Halloween/Villa] angel breakout: sealed");
            return;
        }
    } else { s.both_since.set(None); }
    if now - s.since.get() >= BREAKOUT_SECS {
        set_phase(2, true);
        info!("[Halloween/Villa] angel breakout: the angels are loose");
    }
}

fn set_phase(phase: u8, send: bool) {
    if send { net::tell(SUB_BREAKOUT, |w| w.Write_Byte(phase)); }
    let s = m();
    s.phase.set(phase);
    if phase == 1 {
        s.since.set(engine::time());
        s.both_since.set(None);
        s.holders.borrow_mut().clear();
        WHOOSH.play(0.8);
        hw_base::SEASON.cue("knell").play(0.9);
    }
    if phase == 2 { hw_base::SEASON.cue("knell").play(0.9); }
    if phase != 1 { s.mine.set(None); }
    if phase == 0 { s.wrath.set(0.0); }
    seal_art();
}
pub fn meeting(a: &Angels) {
    let s = m();
    if s.phase.get() != 0 { set_phase(0, false); }
    let soon = engine::time() + 10.0;
    if now::am_host() && s.rest.get() < soon { s.rest.set(soon); }
    s.wrath.set(0.0);
    home(a);
    hide_hud();
}

// ---------------------------------------------------------------------------------------------- the seals on the screen

fn seal_art() {
    let s = m();
    let show = s.phase.get() == 1;
    if show && s.seals.borrow().is_empty() && place::world().alive() {
        let sprite = seal_sprite();
        let root = place::world();
        let holder = crate::ritual::unit_layer(root, "Hollowmere_Seals", root.layer());
        let made: Vec<Gc<SpriteRenderer>> = SEALS.iter().enumerate().map(|(k, at)| {
            let go = place::child(holder, &format!("Seal_{k}"), root.layer());
            go.transform().set_localPosition(v3(at.x, at.y, place::FLOOR_Z - 1.3));
            let r = go.add::<SpriteRenderer>();
            r.set_sprite(sprite);
            Gc::new(r)
        }).collect();
        *s.seals.borrow_mut() = made;
    }
    for r in s.seals.borrow().iter() { if r.alive() { r.gameObject().SetActive(show); } }
    if !show { remove_arrows(); }
}
/// A ring with a star, drawn in code.
fn seal_sprite() -> Sprite {
    const N: i32 = 160;
    let c = (N - 1) as f32 / 2.0;
    let band = |v: f32, at: f32, w: f32| (1.0 - (v - at).abs() / w).clamp(0.0, 1.0);
    let t = common::ui::paint_colors(N, N, move |x, y| {
        let (dx, dy) = ((x - c) / c, (y - c) / c / 0.62);
        let (r, a) = ((dx * dx + dy * dy).sqrt(), dy.atan2(dx));
        let mut v = band(r, 0.93, 0.035).max(band(r, 0.78, 0.022)).max(band(r, 0.22, 0.05));
        if r < 0.78 && r > 0.26 { v = v.max(band((a * 4.0).sin().abs() * r, 0.0, 0.03)); }
        if r > 0.79 && r < 0.92 { v = v.max(0.55 * band((a * 12.0).sin().abs(), 0.0, 0.18)); }
        Color::new(1.0, 1.0, 1.0, (v * 235.0).clamp(0.0, 255.0) / 255.0)
    });
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single(t, Rect::new(0.0, 0.0, N as f32, N as f32), v2(0.5, 0.5), N as f32 / 1.5);
    game::keep(s);
    s
}

fn hold_seal(k: usize) {
    let s = m();
    let Some(me) = now::me() else { return };
    if s.phase.get() != 1 { return; }
    if let Some(old) = s.mine.get().filter(|o| *o != k) { release(old); }
    s.mine.set(Some(k));
    let id = me.PlayerId();
    if now::am_host() {
        let mut h = s.holders.borrow_mut();
        h.retain(|e| e.0 != id);
        h.push((id, k));
    } else { net::tell(SUB_SEAL, |w| { w.Write_Byte(k as u8); w.Write_Byte(1); }); }
    CLICK.play(0.7);
}
fn release(k: usize) {
    let Some(me) = now::me() else { return };
    if now::am_host() { let id = me.PlayerId(); m().holders.borrow_mut().retain(|e| !(e.0 == id && e.1 == k)); }
    else { net::tell(SUB_SEAL, |w| { w.Write_Byte(k as u8); w.Write_Byte(0); }); }
}

/// Every frame while the angels are there.
pub fn frame(a: &Angels) {
    blink_frame();
    let s = m();
    if a.slots.iter().any(|x| x.movable) && s.spots.borrow().is_empty() {
        let spots = (0..SEALS.len()).map(|k| uses::spot(SEALS[k], SEAL_REACH, "HOLD", "task_villa_btn_candle.png", move || hold_seal(k))).collect();
        *s.spots.borrow_mut() = spots;
    }
    let phase = s.phase.get();
    let me = now::me().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead()));
    for (k, spot) in s.spots.borrow().iter().enumerate() {
        spot.on(phase == 1 && me.is_some() && !now::meeting());
        let held = s.mine.get() == Some(k);
        spot.ready(!held);
        spot.label(if held { "HOLDING" } else { "HOLD" });
    }
    if phase == 0 || !a.slots.iter().any(|x| x.movable) || MeetingHud::Instance().alive() || ExileController::Instance().alive() { hide_hud(); return; }
    if phase == 1 {
        let left = (BREAKOUT_SECS - (engine::time() - s.since.get())).max(0.0);
        show_text(&format!("ANGEL BREAKOUT  {}s  -  hold both seals", left.ceil() as i32), RED);
        if let Some(k) = s.mine.get() {
            if !me.is_some_and(|p| (p.GetTruePosition() - SEALS[k]).magnitude() <= SEAL_REACH + 0.3) { release(k); s.mine.set(None); }
        }
        arrows(me.map(|p| p.GetTruePosition()));
    } else {
        show_text("THE ANGELS ARE LOOSE", Color::rgb(0.75, 0.85, 1.0));
        arrows(None);
    }
    let pulse = 0.65 + 0.35 * (engine::time() * 4.0).sin();
    for (k, r) in s.seals.borrow().iter().enumerate() {
        if r.alive() { r.set_color(if s.mine.get() == Some(k) { HELD } else { Color::new(1.0, 0.45 + 0.2 * pulse, 0.45, pulse) }); }
    }
}

/// Arrows to the seals for the living, while they have to be held.
fn arrows(me: Option<Vector2>) {
    let Some(me) = me else { remove_arrows(); return };
    let s = m();
    if s.arrows.borrow().iter().any(|a| !a.arrow().alive()) { s.arrows.borrow_mut().clear(); }
    if s.arrows.borrow().is_empty() {
        let made = (0..SEALS.len()).map(|_| { let a = tor::Arrow::new(RED); common::stream::hide(a.arrow()); a }).collect();
        *s.arrows.borrow_mut() = made;
    }
    for (k, a) in s.arrows.borrow().iter().enumerate() {
        let near = (me - SEALS[k]).magnitude() < 2.0;
        a.arrow().SetActive(!near);
        if near { continue; }
        let b = a.arrow().get::<ArrowBehaviour>();
        b.set_target(SEALS[k].xy0());
        b.Update();
        if let Some(r) = a.arrow().get::<SpriteRenderer>().live() { r.set_color(if s.mine.get() == Some(k) { HELD } else { RED }); }
    }
}
fn remove_arrows() { for a in m().arrows.take() { if a.arrow().alive() { UObject::Destroy(a.arrow()); } } }

fn show_text(line: &str, color: Color) {
    let Some(hud) = now::hud() else { return };
    let text = match S.text.get().live() {
        Some(t) => t,
        None => {
            let Some(model) = hud.roomTracker().live().and_then(|r| r.text().live()) else { return };
            let t = instantiate(model, hud.transform());
            t.gameObject().set_name(Str::new("Hollowmere_BreakoutHud"));
            for c in [t.gameObject().get::<RoomTracker>().up(), t.gameObject().get::<AspectPosition>().up()] { let c: UObject = c; if c.alive() { UObject::DestroyImmediate(c); } }
            t.transform().set_localPosition(v3(0.0, 2.25, -5.0));
            t.transform().set_localScale(Vector3::ONE);
            t.set_enableAutoSizing(false);
            t.set_fontSize(2.0);
            t.rectTransform().set_sizeDelta(v2(10.0, 1.0));
            t.set_alignment(TextAlignmentOptions::Center);
            t.set_enableWordWrapping(false);
            common::stream::hide(t.gameObject());
            S.text.set(t);
            t
        }
    };
    if !text.text().is(line) { text.set_text(line); }
    text.set_color(color);
    text.gameObject().SetActive(true);
}
fn hide_hud() {
    if let Some(t) = S.text.get().live() { t.gameObject().SetActive(false); }
    if m().phase.get() == 0 { remove_arrows(); }
}

// ---------------------------------------------------------------------------------------------- the eyelids

fn show_blink(id: u8) {
    if hw_base::BLINK.get() && now::me().is_some_and(|p| p.PlayerId() == id && now::data(p).is_some_and(|d| !d.IsDead())) { S.blink.set(Some(engine::time())); }
}
pub fn blink_frame() {
    let Some(since) = S.blink.get() else { return };
    let t = engine::time() - since;
    if t > LID_CLOSE + LID_HOLD + LID_OPEN || MeetingHud::Instance().alive() {
        S.blink.set(None);
        for l in S.lids.borrow().iter() { if l.alive() { l.gameObject().SetActive(false); } }
        return;
    }
    let (Some(hud), Some(cam)) = (now::hud(), Camera::main().live()) else { return };
    if !S.lids.borrow().first().is_some_and(|l| l.alive()) {
        let made: Vec<Gc<SpriteRenderer>> = ["AngelLidTop", "AngelLidBottom"].iter().map(|name| Gc::new(lid(hud.transform(), name))).collect();
        *S.lids.borrow_mut() = made;
    }
    let (half_h, half_w) = (cam.orthographicSize(), cam.orthographicSize() * cam.aspect());
    let close = if t < LID_CLOSE { t / LID_CLOSE } else if t < LID_CLOSE + LID_HOLD { 1.0 } else { 1.0 - (t - LID_CLOSE - LID_HOLD) / LID_OPEN };
    let close = close.clamp(0.0, 1.0);
    let close = close * close * (3.0 - 2.0 * close);
    let lid_h = half_h * 1.15;
    for (l, sign) in S.lids.borrow().iter().zip([1.0f32, -1.0]) {
        if !l.alive() { continue; }
        l.gameObject().SetActive(true);
        l.transform().set_localScale(v3(half_w * 2.4, lid_h / 8.0, 1.0));
        l.transform().set_localPosition(v3(0.0, sign * (half_h + lid_h / 2.0 - close * (half_h + 0.06)), -400.0));
    }
}
fn lid(parent: Transform, name: &str) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(5);
    go.transform().SetParent_Transform_Boolean(parent, false);
    let r = go.add::<SpriteRenderer>();
    let t = common::ui::paint_colors(1, 8, |_, y| Color::new(6.0 / 255.0, 4.0 / 255.0, 8.0 / 255.0, if y < 1.0 || y > 6.0 { 200.0 / 255.0 } else { 1.0 }));
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single(t, Rect::new(0.0, 0.0, 1.0, 8.0), v2(0.5, 0.5), 1.0);
    game::keep(s);
    r.set_sprite(s);
    r.set_sortingOrder(1000);
    go.SetActive(false);
    r
}

// ---------------------------------------------------------------------------------------------- what the others tell

fn moved_told(_: u8, r: MessageReader, from: PlayerControl) {
    let (i, x, y) = (r.ReadByte() as usize, r.ReadSingle(), r.ReadSingle());
    let Some(a) = angels::now_here() else { return };
    if !net::require_host(from, "Hollowmere.AngelMove") { return; }
    if m().phase.get() == 2 && a.slots.get(i).is_some_and(|s| s.movable) { move_angel(&a, i, v2(x, y)); }
}
fn breakout_told(_: u8, r: MessageReader, from: PlayerControl) {
    let phase = r.ReadByte();
    if angels::now_here().is_some() && net::require_host(from, "Hollowmere.Breakout") && phase <= 2 { set_phase(phase, false); }
}
fn blink_told(_: u8, r: MessageReader, from: PlayerControl) {
    let id = r.ReadByte();
    if net::require_host(from, "Hollowmere.Blink") { show_blink(id); }
}
fn seal_told(_: u8, r: MessageReader, from: PlayerControl) {
    let (k, on) = (r.ReadByte() as usize, r.ReadBoolean());
    let s = m();
    if !now::am_host() || !from.alive() || k >= SEALS.len() || s.phase.get() != 1 { return; }
    let id = from.PlayerId();
    let mut h = s.holders.borrow_mut();
    if !on { h.retain(|e| !(e.0 == id && e.1 == k)); return; }
    if now::data(from).is_none_or(|d| d.IsDead()) || (from.GetTruePosition() - SEALS[k]).magnitude() > SEAL_HOST_REACH { return; }
    h.retain(|e| e.0 != id);
    h.push((id, k));
}

// ---------------------------------------------------------------------------------------------- no meeting past the angels

patch! { EMERGENCY = EmergencyMinigame::M_Update, (this: EmergencyMinigame); while { blocked() } postfix @LAST {
    if let Some(tc) = TranslationController::Instance().live() { this.StatusText().set_text(tc.GetString_StringNames_Array(StringNames::EmergencyDuringCrisis, Arr::NULL)); }
    this.NumberText().set_text("");
    this.ClosedLid().gameObject().SetActive(true);
    this.OpenLid().gameObject().SetActive(false);
    this.set_ButtonActive(false);
} }
patch! { COMMAND = PlayerControl::M_CmdReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { blocked() } prefix @FIRST { if target.is_null() { Skip } else { Run } } }
patch! { REPORT = PlayerControl::M_ReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { blocked() } prefix @FIRST { if target.is_null() { Skip } else { Run } } }
// the Mayor calls his meeting past all of that
patch! { MAYOR = HudManager::M_Start, (this: HudManager); postfix @LAST {
    let b = Hud::mayorMeetingButton();
    if b.is_null() { return; }
    let usable = b.CouldUse();
    b.set_CouldUse(&net_fn!("ask", | | -> bool { !blocked() && (usable.is_null() || il2::own::ask(&usable)) }));
} }
