//! Unknown's Halloween: what every part of it stands on. The way in: `mods/halloween/base/NOTES.md`.
//! ```ignore
//! use hw_base::prelude::*;                         // game, il2, season::prelude, SEASON, options, ports
//! options::cobweb::ON.bool()
//! SEASON.sprite("hw2026.omens.bell.png", 1.2, v2(0.5, 0.5))     SEASON.cue("candy_pop").play_at(at, 0.7)
//! hw_base::MECHANICS.on(8, placed);  hw_base::MECHANICS.send(8, |w| ..)
//! ```
pub mod commands;
pub mod demon;
pub mod facade;
pub mod music;
pub mod options;
pub mod ports;
pub mod titles;

pub mod prelude {
    pub use crate::{options, ports, SEASON};
    pub use season::prelude::*;
}
pub use common::{collective, net, now, opt, people};
use common::store::{Setup as Files, Store};
use prelude::*;
use season::{net::Module, Setup};

pub const GUID: &str = "com.daunknown.unknownshalloween";
pub const NAME: &str = "Unknown's Halloween";
pub const VERSION: common::version::Version = common::version::Version(il2::version(include_str!("../../version.txt")));
pub const REPO_NAME: &str = "UnknownsHalloween";
/// `<color=#FF7518>`
pub const ORANGE: Color = Color::rgb(1.0, 0.46, 0.09);

il2::cfg! {
    pub ENABLED: bool = ("General", "Enabled", true, "Master switch of Unknown's Halloween.");
    /// For `hw-hollowmere`: the eyelids of the Weeping Angels.
    pub BLINK: bool = ("Weeping Angels", "BlinkEffect", true, "Show the eyelid blink on your screen when the Weeping Angels make you blink. Off = no visual effect; you still blink (the host decides it).");
    /// Nobody asks this one: `season::calm::on()` is the switch for all mods.
    REDUCE_FLASHES: bool = ("Accessibility", "ReduceFlashes", false, "Damp all screen flashes and switch camera shaking off (kill-scene band, thunder, shield and alarm flashes, eject scenes). One switch for all of these mods. Only affects you.");
    /// For the Guesser spell: also needs `options::look::SPELL`.
    pub SPELL_SOUND: bool = ("Sounds", "GuesserSpellSound", true, "Play \"Avada Kedavra ... Kurwa!\" at every Guesser shot (contains a swear word). The host can switch it off for everyone (option 2102).");
}
/// Bound only when the mod is switched on, like in C#.
mod later {
    il2::cfg! {
        pub SOURCE: String = ("Assets", "DownloadSource", "", "Leave empty. Test override for the asset download (only the asset repository or http://127.0.0.1:<port>/).");
        pub PAUSED: String = ("Lobby", "PausedFeatures", "", "Written by the mod: features the host switched off for one round, they come back in the next lobby.");
    }
}

/// The packages of the asset repository. Through `SEASON` a picture that lies in the DLL is found under the same kind of name.
pub static STORE: Store = Store::new(Files {
    name: NAME, tag: "Halloween/Assets", folder: "halloween-assets", repo: "UnknownsHalloween-Assets", agent: "UnknownsHalloween",
    catalog: include_str!("../../../halloween_res/catalog.txt"), rank, packed: true, quiet,
});
/// Nobody waits for them: scenes, figures, films.
fn quiet(n: &str) -> bool { n.starts_with("hats_hk_") || n.starts_with("fig_") || n.starts_with("cine_") || n.ends_with("_eject.hwp") }
/// The map the host has chosen goes first, then what a round can begin with.
fn rank(n: &str) -> u8 { rank_for(&season::place::asked_map(), n) }
fn rank_for(map: &str, n: &str) -> u8 {
    if !map.is_empty() && n.strip_prefix(map).is_some_and(|r| r.starts_with('_')) { 0 } else if n.starts_with("hw2026_") || n.starts_with("treats") { 1 } else if !quiet(n) { 2 } else { 3 }
}

pub static SEASON: Season = Season::new(Setup {
    name: NAME, short: "Halloween", path: module_path!(), color: "#FF7518FF", version: VERSION, store: &STORE, module: 244, no_packs: ", no costume packages", names_features: false, paused: || later::PAUSED.setting(),
});

// ---- the modules on channel 230. Every byte that goes over the net is the one of C#: `X.on(sub, f)`, `X.send(sub, |w| ..)`.
/// 0 who is it (host), 1 transforms (he himself): bool, float
pub static XENOMORPH: Module = Module::new(&SEASON, 235, "Xenomorph");
/// Hollowmere Manor, Ravenhollow (20 to 22, the pentagram) and 15: a scene for another player.
pub static MANOR: Module = Module::new(&SEASON, 236, "Villa");
/// 0 who is it (host), 1 screams (he himself): float
pub static BANSHEE: Module = Module::new(&SEASON, 237, "Banshee");
pub static TREATS: Module = Module::new(&SEASON, 238, "TrickOrTreat");
pub static OMENS: Module = Module::new(&SEASON, 239, "Omens");
/// 0 to 9 Zombie Outbreak, 10 to 19 Sole Survivor
pub static MODES: Module = Module::new(&SEASON, 240, "Modes");
/// 0 to 2 Scaredy-Cat, 3 to 7 Phantom Parade, 8 and 9 Cobweb, 10 Cold Spots
pub static MECHANICS: Module = Module::new(&SEASON, 241, "Mechanics");
/// Boo! and the pumpkins in the lobby
pub static LOBBY: Module = Module::new(&SEASON, 242, "LobbyGames");
/// Sub byte of `MANOR`: `hw-looks` plays a scene on the screen of one player.
pub const SUB_SCENE: u8 = 15;

/// First of all when the mod loads: everything the other parts ask for.
pub fn start() {
    for bind in [|| { BLINK.setting(); }, || { REDUCE_FLASHES.setting(); }, || { SPELL_SOUND.setting(); }] { bind(); }
    season::calm::join(REDUCE_FLASHES.setting());
    SEASON.open();
    SEASON.embed(&[("hats.hw_xenomorph_icon.png", include_bytes!("../../../halloween_res/hats.hw_xenomorph_icon.png")), ("hats.hw_banshee_icon.png", include_bytes!("../../../halloween_res/hats.hw_banshee_icon.png"))]);
    STORE.load_from(&later::SOURCE.get());
    STORE.open();
    for m in [&XENOMORPH, &MANOR, &BANSHEE, &TREATS, &OMENS, &MODES, &MECHANICS, &LOBBY] { m.open(); }
    options::create();
    features();
    demon::start();
    titles::start();
    facade::start();
}

/// What every client has to carry out, in the order in which the button "Play without Halloween" switches it off.
fn features() {
    use season::pause::Switch::{Option, Own};
    for (name, o) in [("Xenomorph", &options::xenomorph::RATE), ("Banshee", &options::banshee::RATE), ("Scaredy-Cat", &options::scaredy::RATE), ("Haunted Mirrors", &options::mirrors::ON), ("Phantom Parade", &options::parade::ON), ("Cobweb Trap", &options::cobweb::ON),
        ("Ghost Cold Spots", &options::cold_spot::ON), ("Zombie Outbreak", &options::outbreak::ON), ("Sole Survivor", &options::survivor::ON), ("Masquerade Ball", &options::masquerade::ON)] { SEASON.feature(name, Option(o)); }
    SEASON.feature("Trick or Treat", Own("treats", ports::treats_on, ports::set_treats));
    SEASON.feature("Omens", Own("omens", ports::omens_on, ports::set_omens));
    SEASON.feature("Spook Moments", Own("spooks", ports::spooks_on, ports::set_spooks));
    SEASON.needs_packs(|| options::masquerade::ON.bool());
    SEASON.open_pause();
}

il2::on_test! {
    // hw: what the base has
    "hw" => |_| {
        let (have, all) = STORE.count();
        format!("files {have}/{all} modules 235..244 holders {:?} scenes {} treats {} omens {} spooks {} asked map '{}'", facade::holders(), ports::scene_list().len(), ports::treats_on(), ports::omens_on(), ports::spooks_on(), season::place::asked_map())
    };
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order_of_the_downloads() {
        let l = ["sfx.hwp", "hats_hk_xeno.hwp", "treats.hwp", "cine_villa.hwp", "hw2026_art.hwp", "villa_eject.hwp", "hats_hw_xenomorph.hwp"].map(|n| (n, rank_for("", n)));
        assert_eq!(l.map(|x| x.1), [2, 3, 1, 3, 1, 3, 2]);
        assert_eq!((rank_for("villa", "villa_eject.hwp"), rank_for("villa", "sfx.hwp")), (0, 2));
        assert_eq!(l.map(|x| quiet(x.0)), [false, true, false, true, false, true, false]);
    }
}
