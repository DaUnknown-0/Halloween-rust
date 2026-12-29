//! Unknown's Atlas: what every part of it stands on. `use atlas_base::prelude::*;`, then read `place.rs`, `games.rs`, `sabotage.rs`, `uses.rs`.
#![allow(clippy::type_complexity)]
pub mod alarm;
pub mod art;
pub mod blocks;
pub mod build;
pub mod calm;
pub mod choice;
mod defer;
mod doors;
pub mod figure;
mod foreign;
pub mod frame;
pub mod games;
pub mod guard;
pub mod kit;
pub mod lead;
pub mod link;
pub mod live;
pub mod map;
pub mod maps;
mod marks;
mod mini;
pub mod names;
pub mod options;
pub mod peers;
pub mod place;
pub mod props;
pub mod rex;
pub mod rooms;
pub mod sabotage;
pub mod stairs;
mod state;
pub mod uses;
mod vents;
pub mod view;
/// Channel 237, one byte says what (see AUFTRAG_ATLAS.md). In Freeplay nothing is sent.
pub mod rpc {
    use common::{net, now};
    use game::PlayerControl;
    common::channel! { 237, "AtlasRpc" }
    /// One of our maps stands and the host said it.
    pub fn from_host(from: PlayerControl) -> bool { crate::place::active() && net::is_host(from) }
    /// One of our maps stands and I am the host.
    pub fn to_host() -> bool { crate::place::active() && now::am_host() }
}
pub use common::{assets, collective, net, now, opt, people};

pub const GUID: &str = "com.daunknown0.atlas";
pub const NAME: &str = "Unknown's Atlas";
pub const VERSION: common::version::Version = common::version::Version(il2::version(include_str!("../../version.txt")));
pub const REPO_NAME: &str = "UnknownsAtlas";

crate::shared! {
    pub ENABLED: bool = ("General", "Enabled", true, "Master switch of Unknown's Atlas.");
    BUILD: bool = ("PoC", "BuildPocMap", true, "Replace the loaded vanilla ship with the selected custom map on round start.");
}
/// Both switches. Whoever turns one off cannot play our maps.
pub fn on() -> bool { ENABLED.get() && BUILD.get() }

/// First of all when the mod loads. A guest begins with `lead::join`.
pub fn start() {
    lead::start();
    live::start();
    maps::start();
    if lead::here() { options::create(); }
    calm::start();
    choice::start();
    peers::start();
    defer::start();
    sabotage::start();
    uses::start();
    stairs::start();
    figure::start();
    view::start();
    alarm::start();
    games::start();
}

/// A file from `mods/atlas_res`: `asset!("name.png")`.
#[macro_export]
macro_rules! asset { ($name:expr) => { include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../atlas_res/", $name)) as &'static [u8] }; }
pub mod prelude {
    pub use crate::games::{self, Game, Mechanic};
    pub use crate::kit::{self, Kit};
    pub use crate::map::Def;
    pub use crate::place::{self, Feature};
    pub use crate::{alarm, art, asset, calm, frame, link, maps, options, rex, rpc, sabotage, uses};
    pub use common::assets::Cue;
    pub use common::now;
    pub use game::*;
    pub use il2::prelude::*;
}
