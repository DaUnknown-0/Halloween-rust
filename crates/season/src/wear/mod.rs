//! Costumes: hats that are a loop of pictures, walk in step with the player, may stand in for the whole body and bring their own kill scenes.
//! Each of the two mods hands in one `Wardrobe`; the patches in here exist once and serve both.
//! ```ignore
//! static WARDROBE: Wardrobe = Wardrobe::new(wear::Setup { of: &SEASON, own: &[Def::new("elf", "Winter Elf").look(Look { accent: true, ..Look::PLAIN })], .. });
//! WARDROBE.open();                         // once, after `SEASON.open()`: the hats are in the shop as soon as their packages are here
//! wear::shown(player)                      // the costume everybody sees on him
//! ```
//! Pictures of a costume `key` in the packages, all of one size: `hats.hw_<key>_<n>.png` the loop (up to 16), `_walk_<n>` (12, up to 96 when it
//! walks by its own clock), `_acc_<n>`, `_walk_acc_<n>`, `_climb_acc` the parts in the colour of the player, `_main` (else the first of the loop),
//! `_back`, `_climb` for The Other Roles, `_body_<n>`, `_body_acc_<n>` without the legs that a `Special` moves.
mod body;
pub mod frames;
mod moving;
pub mod online;
mod shop;
pub use body::{hide as hide_body, normal as normal_body, show as show_body};
pub use moving::{camouflaged, game_step, owner_layer, shown, Worn};
pub use shop::refresh as renew;

use crate::prelude::*;
use crate::scene::Scene;

/// How a costume behaves on a player.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    /// It has parts in the colour of the player.
    pub accent: bool,
    /// Its pictures are the whole figure: body, skin and visor are not drawn.
    pub bodyless: bool,
    /// The walk pictures have legs of their own: the layer behind the player is left out meanwhile.
    pub legs: bool,
    /// It glides: no bobbing with the body and no walk pictures.
    pub no_bob: bool,
    /// The body below stands still while the costume walks by its own clock.
    pub still_walk: bool,
    pub walk_fps: f32, pub idle_fps: f32,
    /// So many walk pictures at the start lead from standing to walking; they run backwards when he stops.
    pub walk_intro: i32,
}
impl Look { pub const PLAIN: Look = Look { accent: false, bodyless: false, legs: false, no_bob: false, still_walk: false, walk_fps: 10.0, idle_fps: 10.0, walk_intro: 0 }; }
/// What only one costume does (the corpse, the legs of the spider).
pub trait Special: Sync {
    /// Draws the whole hat itself. True: nothing else happens to it in this frame.
    fn draws(&self, _w: &Worn) -> bool { false }
    /// Moves what hangs on the body, which is drawn alone then. False: not now, the whole picture is shown.
    fn moves(&self, _w: &Worn, _p: PlayerControl) -> bool { false }
    /// It is taken off, or what it moved is not wanted now.
    fn leaves(&self, _w: &Worn) {}
}
/// A costume of the mod itself.
pub struct Def { pub key: &'static str, pub name: &'static str, pub look: Look, pub scenes: &'static [Scene], pub special: Option<&'static dyn Special> }
impl Def {
    pub const fn new(key: &'static str, name: &'static str) -> Def { Def { key, name, look: Look::PLAIN, scenes: &[], special: None } }
    pub const fn look(self, look: Look) -> Def { Def { look, ..self } }
    /// The first one is played most often asked for by its costume; which one a kill gets is chance.
    pub const fn scenes(self, scenes: &'static [Scene]) -> Def { Def { scenes, ..self } }
    pub const fn special(self, special: &'static dyn Special) -> Def { Def { special: Some(special), ..self } }
}
pub struct Setup {
    pub of: &'static Season,
    pub own: &'static [Def],
    /// A plain hat of the mod that is no costume with a loop: key, name, what draws it. It comes last in the shop.
    pub extra: Option<Def>,
    /// In front of our files in the folder of The Other Roles, and of the lines in the log.
    pub file: &'static str, pub tag: &'static str,
    /// The first word of every name, left out where scenes are listed.
    pub word: &'static str,
    /// The name of the object a scene hangs on. Other mods look for it.
    pub root: &'static str,
    /// What the author types to have the list from the net read again, and its repository.
    pub command: &'static str, pub repo: &'static str,
    /// The list from the net may hold scenes for hats of others, and groups of variants.
    pub hat_scenes: bool,
    /// Scenes that belong to no costume, with their names.
    pub alone: &'static [(Scene, &'static str)],
    /// The host wants the scenes of this costume (key); "" asks for the switch over all of them.
    pub allowed: fn(&str) -> bool,
    /// The killer is not himself: his scene is that of this costume, whatever he wears.
    pub form: fn(u8) -> Option<&'static str>,
}
/// A costume of this session.
pub struct Costume {
    pub home: &'static Wardrobe,
    pub key: &'static str, pub name: &'static str,
    /// "hat_Halloween_Freddy"
    pub id: String,
    pub special: Option<&'static dyn Special>,
    pub look: Cell<Look>,
    pub scenes: RefCell<Vec<Scene>>,
    /// It can be worn.
    pub registered: Cell<bool>,
    /// From the net: its package.
    package: RefCell<Option<String>>,
    /// Without the changes from the net.
    plain: RefCell<Option<(Look, Vec<Scene>)>>,
    data: RefCell<Vec<Gc<HatData>>>,
    pub(crate) strips: RefCell<frames::Strips>,
    seen: Cell<bool>,
    extra: bool,
}
impl Costume {
    fn new(home: &'static Wardrobe, d: &Def, package: Option<String>, extra: bool) -> &'static Costume {
        Box::leak(Box::new(Costume {
            home, key: d.key, name: d.name, id: crate::uc::hat_id(d.name), special: d.special, look: Cell::new(d.look), scenes: RefCell::new(d.scenes.to_vec()), registered: Cell::new(false),
            package: RefCell::new(package), plain: RefCell::new(None), data: RefCell::new(Vec::new()), strips: RefCell::default(), seen: Cell::new(false), extra,
        }))
    }
    pub fn online(&self) -> bool { self.package.borrow().is_some() }
    pub(crate) fn file(&self, what: &str) -> String { format!("hats.hw_{}_{what}.png", self.key) }
    /// The key of its first scene.
    pub fn scene_key(&self) -> Option<&'static str> { self.scenes.borrow().first().map(|s| s.key) }
}
pub struct Wardrobe { pub is: Setup, s: MainCell<State> }
struct State { all: RefCell<Vec<&'static Costume>>, ready: Cell<bool>, open: Cell<bool>, net: online::State }
static ALL: MainCell<RefCell<Vec<&'static Wardrobe>>> = MainCell::new(RefCell::new(Vec::new()));
/// The hats The Other Roles has made of our costumes, by address. Sorted.
static MADE: MainCell<RefCell<Vec<(usize, &'static Costume)>>> = MainCell::new(RefCell::new(Vec::new()));

pub fn all() -> Vec<&'static Wardrobe> { ALL.borrow().clone() }
pub(crate) fn any() -> bool { !ALL.borrow().is_empty() }
fn made_from(hat: HatData) -> Option<&'static Costume> {
    if hat.is_null() { return None; }
    let l = MADE.borrow();
    l.binary_search_by_key(&(hat.ptr() as usize), |x| x.0).ok().map(|i| l[i].1)
}
/// Of both mods, by the id of the hat.
pub fn by_id(id: &str) -> Option<&'static Costume> { ALL.borrow().iter().find_map(|w| w.by_id(id)) }

/// For the wardrobe of the other mod. Two in one DLL answer for each other, with the same reason.
impl common::season::Costumes for Wardrobe {
    fn name(&self) -> &'static str { self.is.of.is.name }
    fn scene_for(&self, killer: NetworkedPlayerInfo) -> u8 { crate::scene::reason(killer) }
}
impl Wardrobe {
    pub const fn new(is: Setup) -> Self { Wardrobe { is, s: MainCell::new(State { all: RefCell::new(Vec::new()), ready: Cell::new(false), open: Cell::new(false), net: online::State::new() }) } }
    pub fn open(&'static self) {
        if self.s.open.replace(true) { return; }
        *self.s.all.borrow_mut() = self.is.own.iter().map(|d| Costume::new(self, d, None, false)).chain(self.is.extra.iter().map(|d| Costume::new(self, d, None, true))).collect();
        ALL.borrow_mut().push(self);
        common::season::wardrobes::add(self);
        if !self.is.of.store().all_ready("hats_") { self.is.of.info(format!("{} costume hats wait for their asset packages.", self.is.tag)); }
        self.is.of.store().when_ready("hats_", shop::due);
        online::open(self);
    }
    /// The hats of the mod can be worn.
    pub fn ready(&self) -> bool { self.s.ready.get() }
    /// Every costume, those from the net last. Without the plain hat.
    pub fn costumes(&self) -> Vec<&'static Costume> { self.s.all.borrow().iter().copied().filter(|c| !c.extra).collect() }
    pub fn costume(&self, key: &str) -> Option<&'static Costume> { self.s.all.borrow().iter().copied().find(|c| c.key == key && !c.extra) }
    /// A costume that can be worn, by the id of its hat.
    pub fn by_id(&self, id: &str) -> Option<&'static Costume> { self.s.all.borrow().iter().copied().find(|c| c.registered.get() && !c.extra && c.id == id) }
    pub fn hat_ids(&self) -> Vec<String> { self.costumes().iter().filter(|c| c.registered.get()).map(|c| c.id.clone()).collect() }
    pub(crate) fn info(&self, text: impl AsRef<str>) { self.is.of.info(format!("{} {}", self.is.tag, text.as_ref())) }
    pub(crate) fn warn(&self, text: impl AsRef<str>) { self.is.of.warn(format!("{} {}", self.is.tag, text.as_ref())) }
}

// What nobody wore since the last lobby is given back, 19 MB for a costume.
patch! { LOBBY_OPENS = LobbyBehaviour::M_Start, (this: LobbyBehaviour); when { any() } postfix {
    moving::tidy();
    for c in all().iter().flat_map(|w| w.s.all.borrow().clone()) { if !c.seen.replace(false) { c.strips.take().release(); } }
} }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); when { any() } postfix { moving::undress(); crate::scene::stop(); } }
