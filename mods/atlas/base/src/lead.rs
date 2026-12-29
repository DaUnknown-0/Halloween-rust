//! Atlas itself or a guest? This crate is also in the DLLs of the mods that bring maps of their own. There it builds and runs only those, and asks
//! Atlas for the rest: which map was chosen, corrections, settings, the pictures all maps share (`common::atlas`).
use crate::{choice, live, maps, peers};
use common::atlas::{self, guests, Card, Guest};
use il2::host::{Cfg, CfgValue, Setting};
use il2::prelude::*;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// This DLL is Atlas.
#[inline]
pub fn here() -> bool {
    static KNOWN: AtomicU8 = AtomicU8::new(0);
    match KNOWN.load(Relaxed) { 1 => true, 2 => false, _ => { let l = il2::mods::holds("UnknownsAtlas"); KNOWN.store(if l { 1 } else { 2 }, Relaxed); l } }
}

/// A setting of Atlas: read from its config here, asked for in the DLL of a guest.
pub struct Shared<T: CfgValue> { cfg: Cfg<T>, name: &'static str }
impl<T: CfgValue> Shared<T> {
    pub const fn new(cfg: Cfg<T>, name: &'static str) -> Self { Shared { cfg, name } }
    pub fn get(&self) -> T { if here() { self.cfg.get() } else { atlas::setting(self.name).and_then(|s| T::read(&s)).unwrap_or_else(|| T::of(self.cfg.default)) } }
    pub fn set(&self, v: T) { self.cfg.set(v) }
    pub fn setting(&self) -> &Setting<T> { self.cfg.setting() }
}
type Named = (&'static str, fn() -> String);
static NAMES: MainCell<RefCell<Vec<Named>>> = MainCell::new(RefCell::new(Vec::new()));
/// Guests may ask for it.
pub fn tell(name: &'static str, f: fn() -> String) { NAMES.borrow_mut().push((name, f)) }
/// `il2::cfg!` for what belongs to Atlas.
#[macro_export]
macro_rules! shared { ($($(#[$m:meta])* $v:vis $name:ident : $t:ty = ($section:literal, $key:literal, $default:expr, $about:expr $(,)?) $(in $range:expr)?;)*) => {$(
    $(#[$m])*
    $v static $name: $crate::lead::Shared<$t> = $crate::lead::Shared::new(il2::host::Cfg {
        module: module_path!(), section: $section, key: $key, default: $default, about: $about, range: il2::text_or_empty!($($range)?), cell: il2::MainCell::new(core::cell::OnceCell::new()) }, concat!($section, "/", $key));
    il2::on_load! { if $crate::lead::here() { $name.setting(); $crate::lead::tell(concat!($section, "/", $key), || il2::host::CfgValue::show(&$name.get())); } }
)*}; }

struct Ours;
fn own(key: &str) -> Option<std::rc::Rc<maps::Entry>> { maps::find(key).filter(|e| e.of.is_none()) }
impl Guest for Ours {
    fn cards(&self) -> Vec<Card> {
        maps::all().iter().map(|e| Card { key: e.key.into(), label: e.label.into(), button: e.button.map(String::from), icon: e.icon.map(String::from), corrections: live::source(e.key).unwrap_or_default() }).collect()
    }
    fn content(&self, key: &str) -> String { own(key).map_or(String::new(), |e| (e.content)()) }
    fn title(&self, key: &str) -> Option<String> { maps::def(maps::number(key)).map(|d| d.name.clone()) }
    fn picture(&self, key: &str, file: &str) -> Option<Vec<u8>> { own(key)?.files.open(file).and_then(|r| r()) }
    fn chosen(&self, key: &str) { choice::told(key) }
    fn corrected(&self, key: &str) { if own(key).is_some() { live::fetch(key) } }
    fn shape(&self, chosen: bool) -> Option<common::maps::Shape> { crate::place::shape(chosen) }
}

/// A guest comes in, before it adds its maps. False without an Atlas that takes guests: then nothing of this crate runs.
pub fn join() -> bool {
    if here() { return true; }
    if !atlas::leads() { il2::hook::without("atlas_"); return false; }
    il2::testing::only("atlas_", crate::place::active);
    true
}
pub(crate) fn start() {
    if !here() { return guests::add(&Ours); }
    atlas::slot::leads.set(Some(|| true));
    atlas::slot::cards_changed.set(Some(|| { maps::invite(); peers::again(); }));
    atlas::slot::chosen.set(Some(|| choice::key().unwrap_or_default().into()));
    atlas::slot::correction.set(Some(live::hand_out));
    atlas::slot::file.set(Some(|n| maps::STORE.path(n).map(|p| p.to_string_lossy().into_owned())));
    atlas::slot::file_waiting.set(Some(|n| maps::STORE.waiting(n)));
    atlas::slot::files_ready.set(Some(|n| maps::STORE.all_ready(n)));
    atlas::slot::setting.set(Some(|n| { let f = NAMES.borrow().iter().find(|x| x.0 == n).map(|x| x.1); f.map(|f| f()) }));
}
