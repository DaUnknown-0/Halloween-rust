//! Unknown's Halloween: spooks, omens, carving, haunted tasks. The way in: `mods/halloween/spooks/NOTES.md`.
#![allow(clippy::type_complexity)]
mod art;
mod button;
mod carving;
mod carving_art;
mod carving_ui;
mod cobweb;
mod coldspot;
mod haunted;
mod mirrors;
mod omens;
mod omens_fx;
mod omens_menu;
mod parade;
mod rays;
mod skins;
mod spooks;

/// What the other parts need from here.
mod shared {
    pub(crate) use hw_base::prelude::*;
    pub(crate) use il2::patch_tor;
}
use shared::*;

/// Every body on the map as (player, place). A physics query over the whole map instead of the search through the scene (as `coldcase/extras`).
pub(crate) fn bodies() -> Vec<(u8, Vector2)> {
    Physics2D::OverlapCircleAll(v2(0.0, 0.0), 1000.0, Constants::PlayersOnlyMask()).iter().filter(|c| c.alive())
        .filter_map(|c| c.gameObject().get::<DeadBody>().live()).map(|b| (b.ParentId(), b.TruePosition())).collect()
}

hw_base::provide! {
    omens_on = || crate::omens::rules().enabled;
    set_omens = |on| crate::omens::change(|r| r.enabled = on);
    spooks_on = || crate::omens::rules().spooks;
    set_spooks = |on| crate::omens::change(|r| r.spooks = on);
    candy_factor = crate::omens::candy_factor;
    mirrors = crate::mirrors::feet;
    carving_state = crate::carving::state;
    carving_click = crate::carving::click;
    carving_lantern = |parent, player, at, size| if let Some(f) = crate::carving::face_of(player) {
        crate::carving_ui::lantern_picture(parent, &f, at, size, crate::carving::winner().is_some_and(|w| w.0 == player));
    };
    carving_open = crate::carving_ui::carve_open;
}

pub fn start() {
    omens::start();
    cobweb::start();
    coldspot::start();
    parade::start();
    carving::start();
}
