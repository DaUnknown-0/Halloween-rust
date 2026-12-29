//! Amberhive: a bridge turns over the honey well, honey floods the halls, one slides down from the crown. The host keeps the clock and says what comes.
mod chute;
mod life;
mod moves;
mod sound;
mod steps;
use crate::air;
use atlas_base::{map::{inside, Hive}, prelude::*};
use std::collections::BTreeMap;

const OP: u8 = 24;
const TURN: u8 = 0;
const FLOOD: u8 = 1;
const SYNC: u8 = 2;
const SLIDE: u8 = 3;
const ASK: u8 = 4;
const BODY: u8 = 5;
/// Corners of the pit.
const CORNERS: usize = 40;
const OPAQUE: f32 = 0.82;
/// `phase`: 0 the bridge lies north-south, 1 it turns, 2 west-east, 3 it turns back. `entry`: from which side one came onto it, in which phase.
struct State {
    root: Held<GameObject>, clock: Cell<f32>, phase: Cell<u8>, since: Cell<f32>, next: Cell<f32>, sync: Cell<f32>, entry: Cell<Option<(u8, f32)>>,
    pit: Held<PolygonCollider2D>, bridge: Held<SpriteRenderer>, angle: Cell<f32>, open: Cell<bool>, lit: Cell<bool>,
    zone: Cell<Option<usize>>, last: Cell<Option<usize>>, flood_since: Cell<f32>, flood_next: Cell<f32>, floods: RefCell<Vec<(Gc<SpriteRenderer>, Cell<i32>)>>, slow: Cell<f32>,
    bodies: RefCell<BTreeMap<u8, Vector2>>, bodies_next: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State {
    root: Held::new(GameObject::NULL), clock: Cell::new(0.0), phase: Cell::new(0), since: Cell::new(0.0), next: Cell::new(0.0), sync: Cell::new(0.0), entry: Cell::new(None),
    pit: Held::new(PolygonCollider2D::NULL), bridge: Held::new(SpriteRenderer::NULL), angle: Cell::new(90.0), open: Cell::new(true), lit: Cell::new(false),
    zone: Cell::new(None), last: Cell::new(None), flood_since: Cell::new(0.0), flood_next: Cell::new(0.0), floods: RefCell::new(Vec::new()), slow: Cell::new(1.0),
    bodies: RefCell::new(BTreeMap::new()), bodies_next: Cell::new(0.0),
});
static F: Feature = Feature::new("hive", |d| d.hive.is_some(), built, || {
    S.root.set(GameObject::NULL);
    S.pit.set(PolygonCollider2D::NULL);
    S.bridge.set(SpriteRenderer::NULL);
    S.floods.borrow_mut().clear();
    S.bodies.borrow_mut().clear();
    S.zone.set(None);
    S.slow.set(1.0);
});
pub fn start() {
    place::add(&F);
    chute::start();
    life::start();
    steps::start();
    moves::start();
    sound::start();
    rpc::register(OP, |r, from| {
        if !F.live() { return; }
        let what = r.ReadByte();
        if what == ASK { if rpc::to_host() { chute::asked(from); } return; }
        if !rpc::from_host(from) { return; }
        match what {
            TURN | FLOOD => apply(what, r.ReadByte()),
            SYNC => { let (phase, age, zone) = (r.ReadByte(), r.ReadSingle(), r.ReadByte()); synced(phase, age, zone, r.ReadSingle(), r.ReadSingle()); }
            SLIDE => chute::allowed(r.ReadByte()),
            BODY => { let (id, x, y) = (r.ReadByte(), r.ReadSingle(), r.ReadSingle()); S.bodies.borrow_mut().insert(id, v2(x, y)); put_bodies(); }
            _ => life::receive(what, r),
        }
    });
}
/// Seconds of this round without the meetings.
fn clock() -> f32 { S.clock.get() }
fn turning() -> bool { S.phase.get() % 2 == 1 }
/// Which halls are flooded now, and how high, 0 to 1.
fn flood_now() -> Option<(usize, f32)> { let d = place::map(); let (z, h) = (S.zone.get()?, d.hive.as_ref()?); Some((z, level(h, clock() - S.flood_since.get())?)) }
/// Stands this place in honey?
fn wet(p: Vector2) -> bool { flood_now().is_some_and(|(z, l)| l > 0.35 && place::map().hive.as_ref().is_some_and(|h| inside(&h.zones[z], p))) }

fn built() {
    let d = place::map();
    let Some(h) = &d.hive else { return };
    let root = air::group("Atlas_Amberhive", 0);
    S.root.set(root);
    for c in [&S.clock, &S.since, &S.sync, &S.bodies_next] { c.set(0.0); }
    S.phase.set(0);
    S.next.set(h.open);
    S.flood_next.set(h.first);
    S.entry.set(None);
    S.last.set(None);
    S.lit.set(false);
    let pit = place::child(root, "Atlas_HivePit", place::SHIP);
    pit.transform().set_position(h.pit.xy0());
    S.pit.set(pit.add::<PolygonCollider2D>());
    let bridge = place::sprite(root, "Atlas_HiveBridge", 0, art::task("task_hive_bridge.png", 100.0, v2(0.5, 0.5)), h.pit.xy0().with_z(place::FLOOR_Z - 0.6));
    if bridge.sprite().alive() { bridge.transform().set_localScale(Vector3::ONE * (h.length / (bridge.sprite().bounds().extents.x * 2.0))); }
    place::mask(bridge);
    S.bridge.set(bridge);
    S.angle.set(90.0);
    bridge.transform().set_rotation(Quaternion::euler_z(90.0));
    shape(h, true);
    *S.floods.borrow_mut() = h.zones.iter().enumerate().map(|(i, z)| {
        let (min, max) = z.iter().fold((z[0], z[0]), |(l, h), p| (v2(l.x.min(p.x), l.y.min(p.y)), v2(h.x.max(p.x), h.y.max(p.y))));
        let s = art::task(&format!("task_hive_flood_{i}.png"), 60.0, v2(0.5, 0.5));
        let r = place::sprite(root, "Atlas_HiveFlood", 0, s, ((min + max) * 0.5).xy0().with_z(place::FLOOR_Z - 0.5));
        if s.alive() { let e = s.bounds().extents; r.transform().set_localScale(v3((max.x - min.x) / (e.x * 2.0), (max.y - min.y) / (e.y * 2.0), 1.0)); }
        place::mask(r);
        r.set_enabled(false);
        (Gc::new(r), Cell::new(0))
    }).collect();
    info!("[Atlas/Amberhive] bridge, {} flood zones, slide {}", h.zones.len(), if h.chute.is_some() { "on" } else { "off" });
}

every_frame! { TICK @8; while { F.live() } {
    stay();
    let d = place::map();
    let Some(h) = &d.hive else { return };
    let (meeting, host) = (frame::meeting(), now::am_host());
    if !meeting { S.clock.set(clock() + engine::delta_time().max(0.0)); }
    if host { lead(h); }
    if meeting { S.bodies.borrow_mut().clear(); }
    else if engine::time() >= S.bodies_next.get() && (!S.bodies.borrow().is_empty() || (host && turning())) { S.bodies_next.set(engine::time() + 0.25); if host { clear_bodies(h); } else { put_bodies(); } }
    turn(h);
    flow(h);
} }

// ---------------------------------------------------------------------------------------------- the host

fn lead(h: &Hive) {
    let now = clock();
    if now >= S.next.get() {
        let next = (S.phase.get() + 1) % 4;
        S.next.set(now + if next % 2 == 0 { h.open } else { h.turn });
        say(TURN, next);
    }
    if now >= S.flood_next.get() && !h.zones.is_empty() {
        let zone = other(h.zones.len(), S.last.get(), |n| Random::Range_Int32_Int32(0, n as i32) as usize);
        S.flood_next.set(now + air::any(h.gap.0, h.gap.1));
        say(FLOOD, zone as u8);
    }
    if engine::time() < S.sync.get() { return; }
    S.sync.set(engine::time() + 2.0);
    rpc::send(OP, |w| {
        w.Write_Byte(SYNC); w.Write_Byte(S.phase.get()); w.Write_Single(now - S.since.get());
        w.Write_Byte(S.zone.get().map_or(255, |z| z as u8)); w.Write_Single(now - S.flood_since.get()); w.Write_Single((S.flood_next.get() - now).max(0.0));
    });
}
/// One of `n`, but not the last one again.
fn other(n: usize, last: Option<usize>, pick: impl Fn(usize) -> usize) -> usize { match last.filter(|_| n > 1) { None => pick(n), Some(l) => { let i = pick(n - 1); if i >= l { i + 1 } else { i } } } }
fn say(what: u8, arg: u8) { apply(what, arg); rpc::send(OP, |w| { w.Write_Byte(what); w.Write_Byte(arg); }); }

// ---------------------------------------------------------------------------------------------- everybody

fn apply(what: u8, arg: u8) {
    if what == TURN {
        S.phase.set(arg % 4);
        S.since.set(clock());
        if turning() { clear(); }
        return info!("[Atlas/Amberhive] bridge: {}", ["north-south", "turns", "west-east", "turns back"][S.phase.get() as usize]);
    }
    if (arg as usize) < S.floods.borrow().len() { S.zone.set(Some(arg as usize)); S.last.set(S.zone.get()); S.flood_since.set(clock()); info!("[Atlas/Amberhive] honey flood in zone {arg}"); }
}
fn synced(phase: u8, age: f32, zone: u8, flood_age: f32, next: f32) {
    let d = place::map();
    let Some(h) = d.hive.as_ref().filter(|_| phase < 4 && age.is_finite() && flood_age.is_finite() && next.is_finite()) else { return };
    if S.phase.replace(phase) != phase && turning() { clear(); }
    S.since.set(clock() - age.max(0.0));
    S.next.set(S.since.get() + if phase % 2 == 0 { h.open } else { h.turn });
    S.zone.set(Some(zone as usize).filter(|z| *z < h.zones.len()));
    if S.zone.get().is_some() { S.last.set(S.zone.get()); }
    S.flood_since.set(clock() - flood_age.max(0.0));
    S.flood_next.set(clock() + next.max(0.0));
}

/// How the bridge lies, `k` of the way through its turn.
fn angle(phase: u8, k: f32) -> f32 { match phase { 0 => 90.0, 1 => 90.0 - 90.0 * k, 2 => 0.0, _ => 90.0 * k } }
fn turn(h: &Hive) {
    let (r, phase, age) = (S.bridge.get(), S.phase.get(), clock() - S.since.get());
    if !r.alive() { return; }
    let a = angle(phase, atlas_base::figure::smooth((age / h.turn.max(0.1)).clamp(0.0, 1.0)));
    let (turned, open) = (S.angle.replace(a) != a, !turning());
    if turned { r.transform().set_rotation(Quaternion::euler_z(a)); }
    // who missed a turn finds the bridge the other way round from one frame to the next
    if S.open.get() != open || (open && turned) { shape(h, open); }
    if !open { if S.lit.replace(false) { r.set_color(Color::WHITE); } return; }
    if let Some(m) = frame::me().filter(|m| !m.dead) {
        let d = m.at - h.pit;
        let (along, across) = if phase == 0 { (d.y, d.x.abs()) } else { (d.x, d.y.abs()) };
        if along.abs() >= h.radius + 0.35 && across < h.width / 2.0 + 0.4 { S.entry.set(Some((phase, if along >= 0.0 { 1.0 } else { -1.0 }))); }
    }
    let lit = h.open - age <= h.warning && (clock() * 10.0).sin() > 0.0;
    if S.lit.replace(lit) != lit { r.set_color(if lit { Color::rgb(1.0, 0.65, 0.3) } else { Color::WHITE }); }
}
/// Nobody walks through the pit: a whole circle while the bridge turns, two halves beside it otherwise.
fn shape(h: &Hive, open: bool) {
    S.open.set(open);
    let c = S.pit.get();
    if !c.alive() { return; }
    let paths = if open { halves(h.radius, h.width / 2.0, S.angle.get()).to_vec() } else { vec![arc(h.radius, 0.0, core::f32::consts::TAU * (CORNERS - 1) as f32 / CORNERS as f32, CORNERS)] };
    c.set_pathCount(paths.len() as i32);
    for (i, p) in paths.iter().enumerate() { c.SetPath(i as i32, vectors2(p)); }
}
fn arc(r: f32, from: f32, to: f32, n: usize) -> Vec<Vector2> { (0..n).map(|i| { let (s, c) = (from + (to - from) * i as f32 / (n - 1) as f32).sin_cos(); v2(r * c, r * s) }).collect() }
fn halves(r: f32, half_width: f32, angle: f32) -> [Vec<Vector2>; 2] {
    let half = core::f32::consts::FRAC_PI_2 - (half_width / r).clamp(0.0, 0.99).asin();
    [90.0, 270.0].map(|side: f32| { let mid = (angle + side).to_radians(); arc(r, mid - half, mid + half, CORNERS / 2 + 1) })
}

/// The bridge begins to turn: who stands on it is put back to the bank he came from.
fn clear() {
    let d = place::map();
    let Some(h) = &d.hive else { return };
    if now::am_host() { clear_bodies(h); S.bodies_next.set(engine::time() + 0.25); }
    let Some(me) = now::me().filter(|m| now::data(*m).is_some_and(|d| !d.IsDead()) && !m.inVent()) else { return };
    let by = me.GetTruePosition() - h.pit;
    let margin = me.Collider().live().map_or(0.3, |c| c.bounds().extents.x + 0.06);
    if by.magnitude() >= h.radius + margin { return; }
    let axis = bank();
    let side = S.entry.get().filter(|e| e.0 == (S.phase.get() + 3) % 4).map_or(sign(dot(by, axis)), |e| e.1);
    let to = h.pit + axis * (side * (h.radius + margin + 0.15));
    me.NetTransform().RpcSnapTo(to + v2(0.0, place::feet()));
    info!("[Atlas/Amberhive] the bridge turns: off it to {:.1} {:.1}", to.x, to.y);
}
/// The way the bridge lay before it began to turn.
fn bank() -> Vector2 { if S.phase.get() == 1 { v2(0.0, 1.0) } else { v2(1.0, 0.0) } }
fn dot(a: Vector2, b: Vector2) -> f32 { a.x * b.x + a.y * b.y }
fn sign(v: f32) -> f32 { if v >= 0.0 { 1.0 } else { -1.0 } }
fn move_body(b: DeadBody, to: Vector2) { let (t, by) = (b.transform(), to - b.TruePosition()); let p = t.position(); t.set_position(v3(p.x + by.x, p.y + by.y, (p.y + by.y) / 1000.0)); }
fn put_bodies() { for b in UObject::find_all::<DeadBody>(false).iter() { let to = S.bodies.borrow_mut().remove(&b.ParentId()); if let Some(to) = to { move_body(b, to); } } }
/// Host: no body lies in the pit, everybody could report it from any side.
fn clear_bodies(h: &Hive) {
    let axis = bank();
    // as the report button looks for them: a search through the whole scene costs a hundred times as much
    let near = Physics2D::OverlapCircleAll(h.pit, h.radius + 1.0, Constants::PlayersOnlyMask());
    if near.is_null() { return; }
    for b in near.iter().filter(|c| c.alive()).map(|c| c.gameObject().get::<DeadBody>()).filter(|b| b.alive()) {
        let by = b.TruePosition() - h.pit;
        if by.magnitude() >= h.radius + 0.25 { continue; }
        let to = h.pit + axis * (sign(dot(by, axis)) * (h.radius + 0.5));
        move_body(b, to);
        rpc::send(OP, |w| { w.Write_Byte(BODY); w.Write_Byte(b.ParentId()); w.Write_Single(to.x); w.Write_Single(to.y); });
    }
}

/// How high the honey stands `t` seconds after it was announced. None when it has run off.
fn level(h: &Hive, t: f32) -> Option<f32> {
    let t = t - h.flood_warning;
    if t < 0.0 { return Some(0.0); }
    if t < h.rise { return Some(t / h.rise); }
    let t = t - h.rise - h.hold;
    if t < 0.0 { return Some(1.0); }
    (t < h.drain).then(|| 1.0 - t / h.drain)
}
fn flow(h: &Hive) {
    let now = flood_now();
    if now.is_none() { S.zone.set(None); }
    let warns = clock() - S.flood_since.get() < h.flood_warning;
    for (i, (r, shown)) in S.floods.borrow().iter().enumerate() {
        let a = now.filter(|n| n.0 == i).map_or(0.0, |n| if warns { 0.15 + 0.15 * (0.5 + 0.5 * (clock() * 8.0).sin()) } else { n.1 }) * OPAQUE;
        let step = (a * 255.0).round() as i32;
        if shown.replace(step) == step || !r.alive() { continue; }
        r.set_enabled(step > 0);
        r.set_color(Color::WHITE.alpha(a));
    }
    let deep = now.filter(|n| n.1 >= 0.4 && !chute::slides());
    let sticks = deep.zip(frame::me()).filter(|((z, _), m)| !m.dead && inside(&h.zones[*z], m.at) && !m.who.inVent() && m.who.CanMove());
    S.slow.set(sticks.map_or(1.0, |((_, l), _)| air::lerp(1.0, h.slow, l)));
}
patch! { WADE = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { S.slow.get() < 0.999 } postfix {
    if this.AmOwner() { if let Some(b) = this.body().live() { b.set_velocity(b.velocity() * S.slow.get()); } }
} }

il2::on_test! {
    // `do tormods hive turn|flood 2|slide|body|bodies`
    "hive" => |a| {
        match a.first().copied().unwrap_or("") {
            "turn" => S.next.set(clock()),
            "flood" => say(FLOOD, a.get(1).and_then(|n| n.parse().ok()).unwrap_or(0)),
            "slide" => chute::ask(),
            // somebody dies on the bridge
            "body" => if let (Some(me), Some(h), Some(p)) = (now::me(), &place::map().hive, frame::all().iter().find(|p| !p.me && !p.dead)) { p.who.transform().set_position((h.pit + v2(0.1, 0.4)).xy0()); me.RpcMurderPlayer(p.who, true); },
            "bodies" => return match &place::map().hive { Some(h) => UObject::find_all::<DeadBody>(false).iter().map(|b| format!("{:.2}", (b.TruePosition() - h.pit).magnitude())).collect::<Vec<_>>().join(" "), None => String::new() },
            _ => (),
        }
        format!("clock {:.1}, bridge {} at {:.0}, flood {:?}, slow {:.2}, slides {}; {}; {}; {}", clock(), S.phase.get(), S.angle.get(), flood_now(), S.slow.get(), chute::slides(), life::state(), steps::state(), sound::state())
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hive() -> Hive { Hive { pit: Vector2::ZERO, radius: 2.55, width: 1.7, length: 6.5, open: 22.0, turn: 2.5, warning: 3.0, zones: Vec::new(), first: 40.0, gap: (45.0, 65.0), flood_warning: 2.5, rise: 2.0, hold: 10.0, drain: 2.5, slow: 0.7, chute: None, moving: Default::default() } }
    #[test]
    fn honey_rises_and_runs_off() {
        let h = hive();
        assert_eq!([1.0, 3.5, 6.0, 14.4, 15.75, 17.1].map(|t| level(&h, t)), [Some(0.0), Some(0.5), Some(1.0), Some(1.0), Some(0.5), None]);
    }
    #[test]
    fn the_bridge_leaves_a_gap() {
        assert_eq!([angle(0, 0.3), angle(1, 0.5), angle(2, 0.5), angle(3, 1.0)], [90.0, 45.0, 0.0, 90.0]);
        // north-south: nothing of the two halves is nearer to the middle line than half the width
        let h = halves(2.55, 0.85, 90.0);
        assert!(h.iter().flatten().all(|p| p.x.abs() > 0.849) && h[0].iter().all(|p| p.x < 0.0) && h[1].iter().all(|p| p.x > 0.0));
        assert_eq!(h[0].len(), 21);
        let c = arc(2.0, 0.0, core::f32::consts::TAU * 39.0 / 40.0, 40);
        assert!((c[10] - v2(0.0, 2.0)).magnitude() < 1e-5);
    }
    #[test]
    fn never_the_same_zone_twice() { for last in 0..4 { for r in 0..3 { let z = other(4, Some(last), |n| { assert_eq!(n, 3); r }); assert!(z != last && z < 4); } } assert_eq!(other(4, None, |n| n - 1), 3); assert_eq!(other(1, Some(0), |n| n - 1), 0); }
}
