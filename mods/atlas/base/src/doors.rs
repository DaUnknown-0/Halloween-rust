//! Doors and cameras of a map: the ones of the Skeld at other places, with our pictures.
use crate::map::{Def, Door};
use crate::place::{self, child, move_to};
use crate::blocks;
use game::*;
use il2::prelude::*;

struct Leaf { door: Gc<PlainDoor>, art: Gc<SpriteRenderer>, frames: Vec<Gc<Sprite>>, open: Cell<bool>, since: Cell<f32>, shown: Cell<usize> }
struct Eye { cam: Gc<SurvCamera>, art: Gc<SpriteRenderer>, off: Gc<Sprite>, on: Gc<Sprite> }
struct State { doors: RefCell<Vec<Leaf>>, eyes: RefCell<Vec<Eye>> }
static S: MainCell<State> = MainCell::new(State { doors: RefCell::new(Vec::new()), eyes: RefCell::new(Vec::new()) });
pub(crate) fn gone() { S.doors.borrow_mut().clear(); S.eyes.borrow_mut().clear(); }

fn collider(d: OpenableDoor) -> BoxCollider2D { d.cast::<PlainDoor>().some().and_then(|p| p.myCollider().live()).unwrap_or_else(|| d.get::<BoxCollider2D>()) }
pub(crate) fn place(d: &Def, all: &[OpenableDoor]) {
    let mut kinds: [Vec<OpenableDoor>; 2] = [Vec::new(), Vec::new()];
    for o in all.iter().filter(|o| o.alive()) {
        let Some(c) = collider(*o).live() else { warning!("[Atlas/Museum] door '{}' has no collider - skipped", o.name()); continue };
        let s = c.bounds().extents;
        kinds[if s.y > s.x { 0 } else { 1 }].push(*o);
    }
    for (k, slots) in [&d.doors_v, &d.doors_h].into_iter().enumerate() {
        kinds[k].sort_by_key(|o| o.Id());
        if kinds[k].len() != slots.len() { warning!("[Atlas/Museum] door count mismatch: skeld {}, {} {}", kinds[k].len(), d.key, slots.len()); }
        for (o, s) in kinds[k].iter().zip(slots) { set(d, *o, s, k == 0); }
    }
}
fn set(d: &Def, o: OpenableDoor, slot: &Door, vertical: bool) {
    let t = o.transform();
    move_to(t, slot.at);
    Physics2D::SyncTransforms();
    let c = collider(o);
    let size = c.bounds().extents * 2.0;
    let now = if vertical { size.y } else { size.x };
    if now > 0.01 { let (f, s) = ((slot.length + 0.1) / now, t.localScale()); t.set_localScale(if vertical { v3(s.x, s.y * f, s.z) } else { v3(s.x * f, s.y, s.z) }); }
    Physics2D::SyncTransforms();
    let (at, p) = (c.bounds().center, t.position());
    t.set_position(v3(p.x + slot.at.x - at.x, p.y + slot.at.y - at.y, p.z));
    o.set_Room(slot.group);
    let plain = o.cast::<PlainDoor>().some();
    dress(d, o, plain, slot);
    if let Some(s) = plain.filter(|_| slot.see_through).and_then(|p| p.shadowCollider().live()).filter(|s| !s.gameObject().same(o.gameObject())) { s.gameObject().SetActive(false); }
}
/// A renderer of ours on the object, sorted like the one that was there, which goes dark with all others.
fn over(o: GameObject, name: &str, s: Sprite) -> SpriteRenderer {
    let old = o.get_in_children::<SpriteRenderer>(true);
    for r in o.all_in_children::<SpriteRenderer>(true).iter() { r.set_enabled(false); }
    let go = child(o, name, o.layer());
    let ls = o.transform().lossyScale();
    go.transform().set_localScale(v3(1.0 / ls.x.max(0.0001), 1.0 / ls.y.max(0.0001), 1.0));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    if old.alive() { r.set_sortingLayerID(old.sortingLayerID()); r.set_sortingOrder(old.sortingOrder()); r.set_color(old.color()); }
    r
}
fn dress(d: &Def, o: OpenableDoor, plain: Option<PlainDoor>, slot: &Door) {
    let frames = blocks::pictures(d, &format!("Door/{}", slot.label), 1.0);
    if frames.is_empty() { return; }
    let open = plain.is_none_or(|p| p.Open());
    let shown = if open { frames.len() - 1 } else { 0 };
    let art = over(o.gameObject(), "AtlasDoorArt", frames[shown]);
    if let Some(p) = plain { S.doors.borrow_mut().push(Leaf { door: Gc::new(p), art: Gc::new(art), frames: frames.into_iter().map(Gc::new).collect(), open: Cell::new(open), since: Cell::new(-10.0), shown: Cell::new(shown) }); }
}
every_frame! { MOVE @2; while { place::active() } {
    for l in S.doors.borrow().iter() {
        let Some(d) = l.door.get().live() else { continue };
        let (open, n) = (d.Open(), l.frames.len() - 1);
        let now = engine::time();
        if open != l.open.replace(open) { l.since.set(now); }
        let k = (((now - l.since.get()) / 0.05) as usize).min(n);
        if k < n { il2::frame::stay(); }
        let at = if open { k } else { n - k };
        if l.shown.replace(at) != at && l.art.alive() { l.art.set_sprite(l.frames[at].get()); }
    }
} }

pub(crate) fn cameras(ship: ShipStatus, d: &Def, all: &[SurvCamera]) {
    Physics2D::SyncTransforms();
    let order: Vec<SurvCamera> = if ship.AllCameras().is_null() { all.to_vec() } else { ship.AllCameras().iter().collect() };
    for (i, (c, at)) in order.into_iter().filter(|c| c.alive()).zip(&d.cameras).enumerate() {
        move_to(c.transform(), *at);
        link(ship, c, *at, d.views.get(&(i as i32)).copied());
        let off = blocks::picture(d, &format!("Camera/{i}"), 1.0);
        if !off.alive() { continue; }
        let on = blocks::picture(d, &format!("Camera/{i}/on"), 1.0);
        let art = over(c.gameObject(), "AtlasCameraArt", off);
        art.set_color(Color::WHITE);
        S.eyes.borrow_mut().push(Eye { cam: Gc::new(c), art: Gc::new(art), off: Gc::new(off), on: Gc::new(if on.alive() { on } else { off }) });
    }
}
/// The screens show the room a camera belongs to: the one it hangs in, else the nearest.
fn link(ship: ShipStatus, cam: SurvCamera, at: Vector2, view: Option<Vector2>) {
    let free: Vec<PlainShipRoom> = ship.AllRooms().iter().filter(|r| r.alive() && r.roomArea().alive() && r.RoomId() != SystemTypes::Hallway && !r.survCamera().alive()).collect();
    let far = |r: &PlainShipRoom| (r.roomArea().bounds().center.xy() - at).sqr_magnitude();
    let Some(room) = free.iter().copied().find(|r| r.roomArea().OverlapPoint(at)).or_else(|| free.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b)))) else { warning!("[Atlas/Museum] camera '{}' has no room", cam.name()); return };
    room.set_survCamera(cam);
    let z = cam.Offset().z;
    let to = view.map_or(Vector2::ZERO, |v| room.transform().parent().TransformPoint(v.xy0()).xy() - room.transform().position().xy());
    cam.set_Offset(to.xy0().with_z(z));
}
patch! { LAMP = SurvCamera::M_SetAnimation, (this: SurvCamera, on: bool); while { place::active() } postfix {
    for e in S.eyes.borrow().iter().filter(|e| e.cam.get().same(this) && e.art.alive()) {
        for r in this.all_in_children::<SpriteRenderer>(true).iter() { if !r.same(e.art.get()) && r.enabled() { r.set_enabled(false); } }
        e.art.set_sprite(if on { e.on.get() } else { e.off.get() });
    }
} }
