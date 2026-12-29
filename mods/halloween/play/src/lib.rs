//! Unknown's Halloween: the Xenomorph, the Banshee, the Scaredy-Cat, the two game modes, the Masquerade, the haunted killers and the games of the lobby.
//! The way in: `mods/halloween/play/NOTES.md`.
mod art;
mod banshee;
mod boo;
mod button;
mod haunt;
mod lobby;
mod masquerade;
mod rules;
mod scaredy;
mod spell;
mod survivor;
mod xeno;
mod zombie;

/// What the other parts need from here.
mod shared {
    pub(crate) use hw_base::prelude::*;
    pub(crate) use il2::patch_tor;
}

hw_base::provide! {
    give_xenomorph = crate::xeno::give;
    give_banshee = crate::banshee::give;
    give_scaredy = crate::scaredy::give;
    transformed = crate::xeno::transformed;
    masquerade_runs = crate::masquerade::runs;
    outbreak_runs = crate::zombie::runs;
    survivor_runs = crate::survivor::runs;
    may_vent = crate::rules::may_vent;
    carving_on = crate::lobby::carving_on;
    lobby_modded = crate::lobby::has_mod;
}

pub fn start() {
    xeno::start();
    banshee::start();
    scaredy::start();
    zombie::start();
    survivor::start();
    lobby::start();
    boo::start();
}
