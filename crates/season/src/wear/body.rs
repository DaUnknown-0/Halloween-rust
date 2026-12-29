//! Costumes that are the whole figure: body, skin and visor of the player get the size 0 and come back with the next hat, in vents, on platforms
//! and when he dies.
use super::Worn;
use crate::prelude::*;

/// What was hidden, with the size it had. The body comes first.
pub(super) type Hidden = Vec<(Gc<Transform>, Vector3)>;
fn body(co: CosmeticsLayer) -> Option<SpriteRenderer> { co.currentBodySprite().some()?.BodySprite().live() }

/// The body of a normal player, standing, walking or on a ladder. None: this costume leaves him alone right now.
pub fn normal(w: &Worn) -> Option<(CosmeticsLayer, SpriteRenderer)> {
    let co = w.layer()?;
    let away = w.player().is_some_and(|p| now::data(p).is_none_or(|d| d.IsDead()) || p.inVent() || p.inMovingPlat());
    body(co).filter(|_| !away && co.CurrentBodyType() == PlayerBodyTypes::Normal).map(|b| (co, b))
}
/// The size the body had. None when somebody else hides it already.
pub fn hide(w: &Worn, co: CosmeticsLayer, body: SpriteRenderer) -> Option<Vector3> {
    let mut h = w.hidden.borrow_mut();
    if h.is_empty() {
        let size = body.transform().localScale();
        if size == Vector3::ZERO { return None; }
        let more = [co.skin().live().map(|s| s.transform()), co.visor().live().map(|v| v.transform())];
        *h = std::iter::once((Gc::new(body.transform()), size)).chain(more.into_iter().flatten().map(|t| (Gc::new(t), t.localScale()))).collect();
    }
    for (t, _) in h.iter() { if t.alive() && t.localScale() != Vector3::ZERO { t.set_localScale(Vector3::ZERO); } }
    h.first().map(|b| b.1)
}
pub fn show(w: &Worn) { for (t, size) in w.hidden.take() { if t.alive() { t.set_localScale(size); } } }
pub(super) fn step(w: &Worn, bodyless: bool) {
    match if bodyless { normal(w) } else { None } { Some((co, b)) => { hide(w, co, b); } None => show(w) }
}
