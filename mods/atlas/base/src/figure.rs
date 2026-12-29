//! Lifting, scaling and moving a player: attractions, dens, blocks that appear where somebody stands.
use crate::place;
use common::now;
use game::*;
use il2::prelude::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

const PARTS: [&str; 5] = ["BodyForms", "Cosmetics", "Names", "Hand", "Light(Clone)"];
#[derive(Default)]
struct Body { scale: f32, ours: f32, factor: f32, up: Vector2, parts: [Option<(Gc<Transform>, Vector3)>; 5], soft: bool }
static S: MainCell<RefCell<BTreeMap<u8, Body>>> = MainCell::new(RefCell::new(BTreeMap::new()));
/// Somebody is shown in another size: asked in every frame.
static POSED: AtomicBool = AtomicBool::new(false);
static FEATURE: place::Feature = place::Feature::new("figure", |_| true, || (), || { for p in now::players() { pose(p, Vector2::ZERO, 1.0, 0.0); solid(p, true); } S.borrow_mut().clear(); POSED.store(false, Relaxed); });
pub(crate) fn start() { place::add(&FEATURE) }

pub fn posed(id: u8) -> bool { S.borrow().get(&id).is_some_and(|b| b.ours > 0.0) }
/// How he is shown now: lifted by so much (in his own scale) and so many times as big. For what hangs on him and is none of his parts.
pub fn shown(id: u8) -> (Vector2, f32) { S.borrow().get(&id).filter(|b| b.ours > 0.0).map_or((Vector2::ZERO, 1.0), |b| (b.up, b.ours / b.scale)) }
/// Shows a player lifted by `by` and `factor` times as big; `(ZERO, 1.0)` as he is. His light moves by `light` of the way. The mini of The Other Roles keeps its size.
pub fn pose(p: PlayerControl, by: Vector2, factor: f32, light: f32) {
    let mut all = S.borrow_mut();
    let b = all.entry(p.PlayerId()).or_default();
    let root = p.transform();
    let now = root.localScale().y;
    if b.ours == 0.0 || (now - b.ours).abs() > 0.0005 { b.scale = now; }
    let plain = by.sqr_magnitude() < 1e-8 && (factor - 1.0).abs() < 1e-4;
    if plain && b.ours == 0.0 { return; }
    let (s, f) = if plain { (b.scale, 1.0) } else { (b.scale * factor, factor) };
    if (now - s).abs() > 1e-5 { root.set_localScale(v3(s, s, 1.0)); }
    let sized = b.factor == f;
    b.ours = if plain { 0.0 } else { s };
    b.factor = f;
    if !plain { POSED.store(true, Relaxed); }
    b.up = by * (1.0 / s);
    for (i, name) in PARTS.iter().enumerate() {
        // looked up once: this runs in every frame of a ride
        let known = b.parts[i].as_ref().map(|k| (k.0.get(), k.1)).filter(|k| k.0.alive());
        let Some((t, at)) = known.or_else(|| {
            let t = root.Find(Str::new(name)).live()?;
            let at = b.parts[i].as_ref().map_or_else(|| t.localPosition(), |k| k.1);
            b.parts[i] = Some((Gc::new(t), at));
            Some((t, at))
        }) else { continue };
        let by = if i == 4 { if plain { Vector2::ZERO } else { by * light } } else { by };
        t.set_localPosition(v3(at.x + by.x / s, at.y + by.y / s, at.z));
        if (i == 2 || i == 4) && !(sized && known.is_some()) { t.set_localScale(Vector3::ONE * (1.0 / f)); }
    }
}
// In a round The Other Roles gives everybody his usual size again in every physics step. The light looks where it is before
// `pose` comes again, and would stand far beside the player: it gets our size back first
patch! { LIGHT = LightSource::M_Update, (this: LightSource); while { POSED.load(Relaxed) } prefix {
    let Some(me) = now::me() else { return Run };
    let mut all = S.borrow_mut();
    let Some(b) = all.get_mut(&me.PlayerId()).filter(|b| b.ours > 0.0) else { POSED.store(all.values().any(|b| b.ours > 0.0), Relaxed); return Run };
    let root = me.transform();
    let now = root.localScale().y;
    if (now - b.ours).abs() > 0.0005 { b.scale = now; b.ours = now * b.factor; root.set_localScale(v3(b.ours, b.ours, 1.0)); }
    Run
} }
/// Others and walls stop him, or not.
pub fn solid(p: PlayerControl, on: bool) {
    let mut all = S.borrow_mut();
    let b = all.entry(p.PlayerId()).or_default();
    let Some(c) = p.Collider().live().filter(|_| on == b.soft) else { return };
    if !on && !c.enabled() { return; }
    c.set_enabled(on);
    b.soft = !on;
}
pub fn put(p: PlayerControl, at: Vector2) {
    let t = p.transform();
    t.set_position(at.xy0().with_z(t.position().z));
    if let Some(b) = p.MyPhysics().live().and_then(|m| m.body().live()) { b.set_position(at); b.set_velocity(Vector2::ZERO); }
}
pub fn stop(p: PlayerControl) { if let Some(b) = p.MyPhysics().live().and_then(|m| m.body().live()) { b.set_velocity(Vector2::ZERO); } }
/// One step towards a place. True when there.
pub fn walk(p: PlayerControl, to: Vector2, speed: f32, dt: f32) -> bool { let next = Vector2::move_towards(p.transform().position().xy(), to, speed * dt); put(p, next); (next - to).sqr_magnitude() < 0.0004 }
/// He cannot stay in an attraction: dead, or everybody is called together.
pub fn must_leave(p: PlayerControl) -> bool { now::data(p).is_none_or(|d| d.IsDead()) || now::meeting_or_exile() }
pub fn smooth(x: f32) -> f32 { x * x * (3.0 - 2.0 * x) }
