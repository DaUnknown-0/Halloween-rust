//! What Unknown's Halloween and Unknown's Cold Case share. Every mod hands in one `Season`: its name, its artwork, its texts in the log; the parts
//! in here work through the list of them, so each patch exists once however many of the two are installed.
//! ```ignore
//! pub static SEASON: Season = Season::new(Setup { name: "Unknown's Halloween", short: "Halloween", path: module_path!(), .. });
//! SEASON.open();                                   // first line of the base crate
//! SEASON.info("[Omens] the bell tolls");           // the line stands under Unknown's Halloween, whoever called
//! ```
//! Lines in the log: `info!` in here would speak for whichever mod loaded first, so everything goes through `SEASON.info/warn/error`.
#![allow(clippy::type_complexity)]
pub mod art;
pub mod calm;
pub mod canvas;
pub mod cause;
pub mod dice;
pub mod dress;
pub mod dxt;
pub mod ff;
pub mod handshake;
pub mod hud;
pub mod kill_gate;
pub mod net;
pub mod pause;
pub mod place;
pub mod png;
pub mod scene;
pub mod sfx;
pub mod sdf;
pub mod slots;
pub mod spots;
pub mod titles;
pub mod toast;
pub mod treats;
pub mod uc;
pub mod wear;
pub mod winners;

pub mod prelude {
    pub use crate::{de, say, Season};
    pub use common::now;
    pub use common::opt::{Kind, Opt, With};
    pub use game::*;
    pub use il2::prelude::*;
    pub use il2::{cfg, host, net_fn, on_load, task};
}
use common::store::Store;
use common::version::Version;
use il2::prelude::*;

pub struct Setup {
    /// "Unknown's Halloween", and "Halloween" where a player reads it in a sentence.
    pub name: &'static str, pub short: &'static str,
    /// A module path of the mod: its lines in the log go by it.
    pub path: &'static str,
    /// Of its warnings in the lobby: "#FF7518FF".
    pub color: &'static str,
    pub version: Version,
    pub store: &'static Store,
    /// Its handshake on channel 230, and what stands in the log when a guest has no costumes.
    pub module: u8, pub no_packs: &'static str,
    /// The warning in the lobby says what the mod is needed for.
    pub names_features: bool,
    /// The file of the memory of `pause`.
    pub paused: fn() -> &'static il2::host::Setting<String>,
}
pub struct Season { pub is: Setup, pub(crate) lobby: handshake::State, pub(crate) pause: pause::State, pub(crate) art: MainCell<art::State>, pub(crate) cues: sfx::State }
static ALL: MainCell<RefCell<Vec<&'static Season>>> = MainCell::new(RefCell::new(Vec::new()));
/// Those that are switched on, Halloween first.
pub fn all() -> Vec<&'static Season> { ALL.borrow().clone() }
/// For `when { season::any() }`: one of the two is here.
pub fn any() -> bool { !ALL.borrow().is_empty() }

impl Season {
    pub const fn new(is: Setup) -> Self { Season { is, lobby: handshake::State::new(), pause: pause::State::new(), art: art::State::new(), cues: MainCell::new(RefCell::new(std::collections::BTreeMap::new())) } }
    /// First of all when the mod loads.
    pub fn open(&'static self) {
        ALL.borrow_mut().push(self);
        handshake::open(self);
    }
    pub fn info(&self, text: impl AsRef<str>) { il2::log::from(self.is.path, il2::log::INFO, text.as_ref()) }
    pub fn warn(&self, text: impl AsRef<str>) { il2::log::from(self.is.path, il2::log::WARNING, text.as_ref()) }
    pub fn error(&self, text: impl AsRef<str>) { il2::log::from(self.is.path, il2::log::ERROR, text.as_ref()) }
    pub fn store(&self) -> &'static Store { self.is.store }
    /// Runs it, an error becomes a line of this mod.
    pub fn step(&self, what: &str, f: impl FnOnce()) { if let Err(e) = guard(std::panic::AssertUnwindSafe(f)) { self.error(format!("[{what}] {e}")); } }
}

/// The game speaks German. The texts of these two mods exist in German and English only.
pub fn de() -> bool { FORCED.get().unwrap_or_else(|| common::loc::code() == "german") }
/// `say("Kürbis", "Pumpkin")`
pub fn say<'a>(german: &'a str, english: &'a str) -> &'a str { if de() { german } else { english } }
static FORCED: MainCell<Cell<Option<bool>>> = MainCell::new(Cell::new(None));
/// For tests: German, English, or as the game says.
pub fn force_language(german: Option<bool>) { FORCED.set(german) }
