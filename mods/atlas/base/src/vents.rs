//! The vents of a map: where they are, where they lead, how they look. A sealed one shows what the sealing mod put there.
use crate::map::Def;
use crate::place::{self, move_to};
use crate::{blocks, build};
use game::*;
use il2::prelude::*;
use std::rc::Rc;

const STEP: f32 = 0.05;
const HOLD: f32 = 0.35;
struct Art { vent: Gc<Vent>, old: Gc<SpriteRenderer>, new: Gc<SpriteRenderer>, frames: Vec<Gc<Sprite>>, start: Cell<f32>, sealed: Cell<bool> }
impl Art { fn up(&self) -> f32 { (self.frames.len() - 1) as f32 * STEP } }
struct State { all: RefCell<Vec<Art>>, moving: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { all: RefCell::new(Vec::new()), moving: Cell::new(false) });
pub(crate) fn gone() { S.all.borrow_mut().clear(); S.moving.set(false); }

pub(crate) fn place(ship: ShipStatus, d: &Rc<Def>, all: &[Vent]) {
    let ours: Vec<Vent> = all.iter().copied().filter(|v| v.alive() && d.vents.has(&v.Id())).collect();
    for v in &ours { move_to(v.transform(), *d.vents.get(&v.Id()).unwrap()); dress(d, *v, false); }
    let by = |id: i32| ours.iter().copied().find(|v| v.Id() == id).unwrap_or(Vent::NULL);
    for ring in &d.vent_rings {
        for (i, id) in ring.iter().enumerate() {
            let v = by(*id);
            if !v.alive() { continue; }
            v.set_Left(by(ring[(i + ring.len() - 1) % ring.len()]));
            v.set_Right(by(ring[(i + 1) % ring.len()]));
            v.set_Center(Vent::NULL);
        }
    }
    for b in d.vent_bridges.iter().filter(|b| b.len() > 1) { let (x, y) = (by(b[0]), by(b[1])); if x.alive() && y.alive() { x.set_Center(y); y.set_Center(x); } }
    ship.set_AllVents(Arr::refs(&ship.AllVents().iter().filter(|v| v.alive()).collect::<Vec<_>>()));
}
fn dress(d: &Rc<Def>, v: Vent, late: bool) {
    let key = format!("Vent/{}", v.Id());
    if !d.blocks.has(&*key) { return; }
    let Some(old) = v.myRend().live().or_else(|| v.get_in_children::<SpriteRenderer>(true).live()) else { return };
    let frames = blocks::pictures(d, &key, v.transform().lossyScale().x.abs());
    if frames.is_empty() {
        if let (false, Some(name)) = (late, blocks::missing(d, &key)) { let (v, d) = (Gc::new(v), d.clone()); build::later(name, move || if v.alive() { dress(&d, v.get(), true) }); }
        return;
    }
    let r = place::child(old.gameObject(), "AtlasVentArt", old.gameObject().layer()).add::<SpriteRenderer>();
    r.set_sprite(frames[0]);
    r.set_sortingLayerID(old.sortingLayerID());
    r.set_sortingOrder(old.sortingOrder());
    r.set_color(old.color());
    r.set_sharedMaterial(old.material());
    old.set_enabled(false);
    for a in v.all_in_children::<Animator>(true).iter() { a.set_enabled(false); }
    if let Some(a) = v.myAnim().live() { a.set_enabled(false); }
    S.all.borrow_mut().push(Art { vent: Gc::new(v), old: Gc::new(old), new: Gc::new(r), frames: frames.into_iter().map(Gc::new).collect(), start: Cell::new(-10.0), sealed: Cell::new(false) });
}

fn begin(v: Vent) {
    for a in S.all.borrow().iter().filter(|a| a.frames.len() > 1 && a.vent.get().same(v)) {
        let (now, up) = (engine::time(), a.up());
        // still open: stays open
        a.start.set(if now - a.start.get() < up + HOLD + up { now - up } else { now });
        S.moving.set(true);
    }
}
patch! { ENTER = Vent::M_EnterVent, (this: Vent, who: PlayerControl); while { place::active() } postfix { begin(this) } }
patch! { EXIT = Vent::M_ExitVent, (this: Vent, who: PlayerControl) -> (r: Obj); while { place::active() } postfix { begin(this) } }
fn picture(n: usize, t: f32) -> usize {
    let up = n as f32 * STEP;
    if t < 0.0 { 0 } else if t < up { ((t / STEP) as usize + 1).min(n) } else if t < up + HOLD { n } else { n.saturating_sub(((t - up - HOLD) / STEP) as usize + 1) }
}
every_frame! { MOVE; while { S.moving.get() } {
    if !place::active() { S.moving.set(false); return; }
    let mut on = false;
    for a in S.all.borrow().iter().filter(|a| a.frames.len() > 1 && a.new.alive()) {
        let k = picture(a.frames.len() - 1, engine::time() - a.start.get());
        on |= k > 0;
        if !a.new.sprite().same(a.frames[k].get()) { a.new.set_sprite(a.frames[k].get()); }
    }
    S.moving.set(on);
} }
every_frame! { SEALED @16; while { place::active() } {
    for a in S.all.borrow().iter().filter(|a| a.vent.alive() && a.new.alive()) {
        let n = a.vent.name().to_string();
        let sealed = n.starts_with("SealedVent_") || n.starts_with("FutureSealedVent_");
        if a.old.alive() && a.old.enabled() != sealed { a.old.set_enabled(sealed); }
        if a.sealed.replace(sealed) != sealed { a.new.set_enabled(!sealed); }
    }
} }

#[cfg(test)]
#[test]
fn opens_holds_and_closes() {
    let at = |t: f32| picture(4, t);
    assert_eq!([at(-1.0), at(0.01), at(0.12), at(0.3), at(0.54), at(0.56), at(0.71), at(0.76), at(9.0)], [0, 1, 3, 4, 4, 3, 0, 0, 0]);
}
