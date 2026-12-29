//! The use button while a sweet or a cabinet is in reach: eat, take or search. The pet button steps aside (C# TreatUse, PetYield).
use super::{cabinets, plus, Candy, Treats};
use crate::prelude::*;
use common::ui::Kept;

#[derive(Default)]
pub(crate) struct State {
    owned: bool,
    candy: Option<Candy>,
    cab: Option<u8>,
    /// Width of the picture the game had on the button.
    width: f32,
}

fn st<R>(t: &Treats, f: impl FnOnce(&mut State) -> R) -> R { t.with(|s| f(&mut s.touch)) }

pub(crate) fn owned(t: &Treats) -> bool { st(t, |s| s.owned) }

/// No chat, no map, no minigame: E means the button.
pub(crate) fn keyboard_free() -> bool {
    !(now::hud().is_some_and(|h| h.Chat().live().is_some_and(|c| c.IsOpenOrOpening()))
        || MapBehaviour::Instance().live().is_some_and(|m| m.IsOpen())
        || Minigame::Instance().alive())
}

/// The use button on, the pet button off.
pub(crate) fn yield_pet(hud: HudManager) {
    if let Some(u) = hud.UseButton().live() { if !u.gameObject().activeSelf() { u.gameObject().SetActive(true); } }
    if let Some(p) = hud.PetButton().live() { if p.gameObject().activeSelf() { p.gameObject().SetActive(false); } }
}

pub(crate) fn release(t: &Treats) {
    let (owned, had_cab) = st(t, |s| {
        let r = (s.owned, s.cab.is_some());
        s.candy = None;
        s.cab = None;
        s.owned = false;
        r
    });
    if !owned { return; }
    let Some(b) = now::hud().and_then(|h| h.UseButton().live()) else { return };
    if had_cab { b.SetCooldownFill(0.0); }
    b.SetTarget(IUsable::NULL);
}

pub(crate) fn tick(t: &'static Treats) {
    let hud = now::hud();
    let button = hud.and_then(|h| h.UseButton().live());
    let me = now::me().filter(|p| common::net::alive(*p));
    let (mut candy, mut cab) = (None, None);
    if let (Some(b), Some(me)) = (button, me) {
        let at = me.GetTruePosition();
        candy = t.nearest(at).filter(|(_, d)| *d <= t.reach()).map(|c| c.0);
        if candy.is_none() { cab = cabinets::target(t, at); }
        if (candy.is_some() || cab.is_some()) && (me.inVent() || Minigame::Instance().alive() || !b.currentTarget().is_null() || !me.CanMove() || t.flavor.use_taken()) {
            candy = None;
            cab = None;
        }
    }
    cabinets::tick(t, button, cab, keyboard_free());
    let (Some(hud), Some(b)) = (hud, button) else { return release(t) };
    if candy.is_none() && cab.is_none() { return release(t); }
    if t.hooked.replace(b.0 as usize) != b.0 as usize {
        if let Some(k) = b.get::<PassiveButton>().live() { k.OnClick().AddListener(unity_action(move || t.step("Treats", || pressed(t)))); }
    }
    yield_pet(hud);
    let g = b.graphic();
    if st(t, |s| s.width) <= 0.0 && g.alive() && g.sprite().alive() {
        let w = g.sprite().bounds().extents.x * 2.0;
        st(t, |s| s.width = w);
    }
    b.SetEnabled();
    st(t, |s| { s.owned = true; s.candy = candy; s.cab = cab; });
    paint(t, b);
    if candy.is_some() && Input::GetKeyDown(KeyCode::E) && keyboard_free() { pressed(t); }
}

fn paint(t: &Treats, b: UseButton) {
    let (cab, candy, width) = st(t, |s| (s.cab, s.candy, if s.width > 0.0 { s.width } else { 1.0 }));
    let g = b.graphic();
    let label = b.buttonLabelText().live();
    let write = |word: &str| if let Some(l) = label { if !l.text().is(word) { l.set_text(Str::new(word)); } };
    if cab.is_some() {
        if g.alive() { let s = cabinets::search_icon(t, width); if s.alive() { g.set_sprite(s); } }
        write(say("DURCHSUCHEN", "SEARCH"));
        b.SetCooldownFill(cabinets::progress(t).map_or(0.0, |p| 1.0 - p));
        return;
    }
    let Some(c) = candy else { return };
    if g.alive() { let s = icon(t, c.kind, width); if s.alive() { g.set_sprite(s); } }
    let take = t.bag_on() && now::me().is_some_and(|m| common::net::alive(m) && t.bag_count(m.PlayerId()) < plus::BAG_SIZE);
    write(if take { say("NEHMEN", "TAKE") } else { say("ESSEN", "EAT") });
}

static ICONS: Kept = Kept::new();
/// The picture of the sweet, in the size of the button.
fn icon(t: &Treats, kind: u8, width: f32) -> Sprite {
    let picture = super::fx::is_picture(t, kind);
    let key = kind as i32 + if t.flavor.sweet() == super::Sweet::Cookie { 100 } else { 0 } + if picture { 1000 } else { 0 };
    ICONS.or(key, || {
        let source = super::fx::kind_sprite(t, kind);
        let tex = source.texture();
        let fill = if picture { 1.05 } else { 0.85 };
        crate::art::cut(tex, crate::art::whole(tex), v2(0.5, 0.5), tex.width() as f32 / (width * fill))
    })
}

pub(crate) fn pressed(t: &'static Treats) {
    let (owned, cab, candy) = st(t, |s| (s.owned, s.cab, s.candy));
    if !owned { return; }
    if let Some(idx) = cab { return cabinets::clicked(t, idx); }
    let Some(c) = candy else { return };
    st(t, |s| s.candy = None);
    let room = t.bag_on() && now::me().is_some_and(|m| t.bag_count(m.PlayerId()) < plus::BAG_SIZE);
    if room { t.request_take(c); } else { t.request_eat(c); }
}

/// After the game has painted its own buttons (HudManager.Update).
pub(crate) fn late_paint(t: &'static Treats) {
    let (owned, has) = st(t, |s| (s.owned, s.candy.is_some() || s.cab.is_some()));
    if !owned || !has { return; }
    let Some(hud) = now::hud() else { return };
    let Some(b) = hud.UseButton().live() else { return };
    if !b.currentTarget().is_null() { st(t, |s| { s.owned = false; s.candy = None; s.cab = None; }); return; }
    paint(t, b);
    yield_pet(hud);
}
