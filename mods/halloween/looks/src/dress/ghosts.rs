//! Who died in a costume carries a part of it as a ghost, seen by the dead.
use super::plain_material;
use hw_base::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

const PARTS: [&str; 9] = ["pumpkin", "reaper", "vampire", "medusa", "spider", "freddy", "jason", "ghostface", "xenomorph"];
struct Ghost { key: String, r: Gc<SpriteRenderer> }
#[derive(Default)]
struct State { ghosts: BTreeMap<u8, Ghost>, alive: BTreeSet<u8> }
static S: MainCell<RefCell<State>> = MainCell::new(RefCell::new(State { ghosts: BTreeMap::new(), alive: BTreeSet::new() }));

pub fn reset() { let old = S.take(); for g in old.ghosts.into_values() { drop_it(g); } }
fn drop_it(g: Ghost) { if g.r.alive() { UObject::Destroy(g.r.gameObject()); } }

fn hat_of(p: PlayerControl) -> String {
    let drawn = p.cosmetics().live().and_then(|c| c.hat().live()).and_then(|h| h.Hat().live()).map(|h| h.ProductId());
    drawn.or_else(|| Some(now::data(p)?.DefaultOutfit().some()?.HatId())).filter(|s| !s.is_null()).map_or(String::new(), |s| s.to_string())
}
/// Notes who lives, and who has died in what since.
fn look() {
    for p in now::players() {
        let Some(d) = now::data(p) else { continue };
        let id = p.PlayerId();
        if !d.IsDead() {
            let back = { let mut s = S.borrow_mut(); s.alive.insert(id); s.ghosts.remove(&id) };
            if let Some(g) = back { drop_it(g); }
            continue;
        }
        { let mut s = S.borrow_mut(); if !s.alive.remove(&id) || s.ghosts.contains_key(&id) { continue; } }
        let Some(key) = ports::costume_of(&hat_of(p)).filter(|k| PARTS.contains(&&k[..])) else { continue };
        SEASON.info(format!("[Halloween/Look] player {id} died as {key}"));
        S.borrow_mut().ghosts.insert(id, Ghost { key, r: Gc::default() });
    }
}
every_frame! { TICK @8; {
    if !season::place::in_round() { if !S.borrow().alive.is_empty() || !S.borrow().ghosts.is_empty() { reset(); } return; }
    let ids: Vec<u8> = S.borrow().ghosts.keys().copied().collect();
    static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
    if ids.is_empty() || engine::time() >= NEXT.get() { NEXT.set(engine::time() + 0.2); look(); }
    if ids.is_empty() { return; }
    let on = options::look::GHOSTS.bool() && SEASON.host_has() && now::i_am_dead() && !now::meeting();
    for id in ids {
        let p = if on { now::player(id).filter(|p| now::dead(*p) && p.Visible() && !p.inVent()) } else { None };
        let r = S.borrow().ghosts.get(&id).and_then(|g| g.r.live());
        let r = match p { Some(p) => r.or_else(|| make(p, id)), None => r };
        let Some(r) = r else { continue };
        if r.enabled() != p.is_some() { r.set_enabled(p.is_some()); }
        if let Some(p) = p { stay(); follow(p, r); }
    }
} }
fn make(p: PlayerControl, id: u8) -> Option<SpriteRenderer> {
    let hat = p.cosmetics().live()?.hat().live()?;
    let key = S.borrow().ghosts.get(&id)?.key.clone();
    let file = format!("hw2026.ghosts.ghostprop_{key}.png");
    let wide = SEASON.texture(&file).live()?.width() as f32;
    let s = SEASON.sprite_ppu(&file, wide * 0.375, v2(0.53, 0.575)).live()?;
    let r = super::renderer(&format!("HwGhostProp_{key}"), hat.transform(), s, v3(0.0, 0.0, -0.0003), hat.gameObject().layer());
    r.set_sharedMaterial(plain_material());
    if let Some(g) = S.borrow_mut().ghosts.get_mut(&id) { g.r = Gc::new(r); }
    Some(r)
}
fn follow(p: PlayerControl, r: SpriteRenderer) {
    let Some(co) = p.cosmetics().live() else { return };
    let body = co.currentBodySprite().some().and_then(|b| b.BodySprite().live());
    let front = co.hat().live().and_then(|h| h.FrontLayer().live()).filter(|f| f.gameObject().activeInHierarchy());
    let Some(of) = front.or(body) else { return };
    let layer = of.gameObject().layer();
    if r.gameObject().layer() != layer { r.gameObject().set_layer(layer); }
    if r.sortingLayerID() != of.sortingLayerID() { r.set_sortingLayerID(of.sortingLayerID()); }
    if r.sortingOrder() != of.sortingOrder() + 1 { r.set_sortingOrder(of.sortingOrder() + 1); }
    let left = body.unwrap_or(of).flipX();
    if r.flipX() != left { r.set_flipX(left); }
}
il2::on_test! {
    // ghosts: who died as what
    "ghosts" => |_| { let s = S.borrow(); format!("alive {:?} ghosts {}", s.alive, s.ghosts.iter().map(|(i, g)| format!("{i}={}{}", g.key, if g.r.alive() && g.r.enabled() { " (shown)" } else { "" })).collect::<Vec<_>>().join(", ")) };
}
