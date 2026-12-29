//! Which maps there are and where their files lie. Museum, forest, carnival, the train and the Amberhive are in here; another mod adds its own with
//! `maps::add`, a folder `BepInEx/plugins/AtlasMaps/<name>/map.json` is found by itself.
use crate::map::Def;
use common::atlas::{self, guests, Guest};
use common::store::{Lender, Setup, Store};
use il2::host::{self, Dir};
use il2::prelude::*;
use kit::Json;
use std::path::PathBuf;
use std::rc::Rc;

pub static STORE: Store = Store::new(Setup {
    name: crate::NAME, tag: "Atlas/Assets", folder: "atlas-assets", repo: "UnknownsAtlas-Assets", agent: "UnknownsAtlas-Assets", catalog: include_str!("../../../atlas_res/catalog.txt"),
    // the chosen map first, films last
    rank: |n| { let film = n.ends_with(".cine") as u8; match crate::choice::key() { Some(k) if n.strip_prefix(k).is_some_and(|r| r.starts_with('_')) => film, _ => 2 + film } },
    packed: false, quiet: |_| false,
});

/// Reads a file; runs on another thread.
pub type Reader = Box<dyn FnOnce() -> Option<Vec<u8>> + Send>;
/// Where the files of a map lie. Names are plain: `museum_floor_3.atx`, `task_dust.png`.
pub trait Files {
    fn open(&self, file: &str) -> Option<Reader>;
    /// Still on its way from the asset repository.
    fn waiting(&self, _file: &str) -> bool { false }
    /// Everything whose name begins like this is here.
    fn all_ready(&self, _prefix: &str) -> bool { true }
}
pub struct Entry {
    pub key: &'static str, pub label: &'static str,
    /// The map file, asked again for every round (the Amberhive has one with one floor and one with two).
    pub json: Box<dyn Fn() -> Result<String, String>>,
    /// What the file does not say, and the numbers other players have to agree on.
    pub tweak: fn(&mut Def), pub content: Box<dyn Fn() -> String>,
    pub files: Rc<dyn Files>, pub button: Option<&'static str>, pub icon: Option<&'static str>,
    /// Museum, forest and carnival are the same in every copy of Atlas: on the wire their number is enough.
    pub external: bool,
    /// The mod that builds it. None: we do.
    pub of: Option<&'static dyn Guest>,
}
pub const BUILT_IN: usize = 3;

macro_rules! embedded { ($($n:literal)*) => { pub fn embedded(file: &str) -> Option<&'static [u8]> { match file { $($n => Some(crate::asset!($n)),)* _ => None } } }; }
embedded! { "button_museum.png" "button_wald.png" "button_park.png" "button_train.png" "button_amberhive.png" "icon_museum.png" "icon_wald.png" "icon_park.png" "icon_train.png" "icon_amberhive.png"
    "museum_minimap.png" "wald_minimap.png" "park_minimap.png" "train_minimap.png" "amberhive_1f_minimap.png" "amberhive_2f_minimap.png" "amberhive.task_hive_slide_button.png" "amberhive.task_stairs_button.png"
    "icon_vc_engine.png" "icon_vc_meteor.png" "icon_vc_blizzard.png" "icon_vc_lava.png" "icon_vc_turb.png" "icon_vc_blackout.png" "icon_vc_comms.png"
    "train.task_stairs_button.png" "train.task_ticket_button.png" "train.task_train_runaway_button.png" "train.task_train_smoke_button.png" }

/// The files of Atlas itself. A map has some pictures under its own name: `train.task_stairs_button.png`.
struct Own(&'static str);
impl Files for Own {
    fn open(&self, file: &str) -> Option<Reader> {
        if let Some(d) = embedded(&format!("{}.{file}", self.0)).or_else(|| embedded(file)) { return Some(Box::new(move || Some(d.to_vec()))); }
        STORE.path(file).map(|p| Box::new(move || std::fs::read(p).ok()) as Reader)
    }
    fn waiting(&self, file: &str) -> bool { STORE.waiting(file) }
    fn all_ready(&self, prefix: &str) -> bool { STORE.all_ready(prefix) }
}
/// The files of Atlas for everything that belongs to no map.
pub fn own() -> Rc<dyn Files> { Rc::new(Own("")) }
struct Folder(PathBuf);
impl Files for Folder { fn open(&self, file: &str) -> Option<Reader> { let p = self.0.join(file); p.is_file().then(|| Box::new(move || std::fs::read(p).ok()) as Reader) } }

static ALL: MainCell<RefCell<Vec<Rc<Entry>>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn all() -> Vec<Rc<Entry>> { ALL.borrow().clone() }
pub fn count() -> usize { ALL.borrow().len() }
/// By number, beginning with 1. 0 is the map of the game.
pub fn at(number: usize) -> Option<Rc<Entry>> { ALL.borrow().get(number.checked_sub(1)?).cloned() }
pub fn number(key: &str) -> usize { ALL.borrow().iter().position(|e| e.key.eq_ignore_ascii_case(key)).map_or(0, |i| i + 1) }
pub fn find(key: &str) -> Option<Rc<Entry>> { at(number(key)) }
/// False when the name is taken.
pub fn add(e: Entry) -> bool {
    if e.key.is_empty() || number(e.key) > 0 { warning!("[Atlas/Select] map key '{}' is already taken - registration ignored", e.key); return false; }
    info!("[Atlas/Select] map registered: {} ({}), index {}", e.key, e.label, count() + 1);
    let key = e.key;
    ALL.borrow_mut().push(Rc::new(e));
    if crate::lead::here() { crate::choice::arrived(key); } else { atlas::cards_changed(); }
    true
}
/// The picture of a map that another mod brings, for its button.
struct Theirs(&'static dyn Guest, &'static str);
impl Files for Theirs { fn open(&self, file: &str) -> Option<Reader> { let d = self.0.picture(self.1, file)?; Some(Box::new(move || Some(d))) } }
/// Asks the guests which maps they have by now.
pub(crate) fn invite() {
    for g in guests::all() {
        for c in g.cards() {
            if !c.corrections.is_empty() && crate::live::source(&c.key).as_ref() != Some(&c.corrections) { crate::live::set_source(&c.key, &c.corrections); }
            if number(&c.key) > 0 { continue; }
            let key = forever(c.key);
            add(Entry {
                key, label: forever(c.label), json: Box::new(|| Err("another mod builds it".into())), tweak: |_| (), content: Box::new(move || g.content(key)), files: Rc::new(Theirs(g, key)),
                button: c.button.map(forever), icon: c.icon.map(forever), external: true, of: Some(g),
            });
        }
    }
}
fn unpack(gz: &[u8]) -> Result<String, String> { kit::zip::gunzip(gz).and_then(|d| String::from_utf8(d).map_err(|e| e.to_string())) }
fn hash_of(json: &str, key: &str) -> String {
    let mut h = kit::Hash::new();
    h.add(json.as_bytes());
    for (name, sha) in STORE.listed(&format!("{key}_")) { h.add(name.as_bytes()); h.add(sha.as_bytes()); }
    format!("file:{}", kit::hex(&h.done()))
}
fn atlas(key: &'static str, label: &'static str, button: &'static str, icon: &'static str, external: bool, json: fn() -> Result<String, String>) {
    add(Entry { key, label, json: Box::new(json), tweak: |_| (), content: Box::new(move || hash_of(&json().unwrap_or_default(), key)), files: Rc::new(Own(key)), button: Some(button), icon: Some(icon), external, of: None });
}
pub fn start() {
    if !crate::lead::here() { return STORE.borrow_from(Lender { path: |n| atlas::file(n).map(PathBuf::from), waiting: atlas::file_waiting, all_ready: atlas::files_ready }); }
    STORE.open();
    atlas("museum", "Museum", "button_museum.png", "icon_museum.png", false, || unpack(crate::asset!("maps/museum.json.gz")));
    atlas("wald", "Forest", "button_wald.png", "icon_wald.png", false, || unpack(crate::asset!("maps/wald.json.gz")));
    atlas("park", "Carnival", "button_park.png", "icon_park.png", false, || unpack(crate::asset!("maps/park.json.gz")));
    atlas("train", "Polaris Express", "button_train.png", "icon_train.png", true, || unpack(crate::asset!("maps/train.json.gz")));
    folders();
    atlas("amberhive", "Amberhive", "button_amberhive.png", "icon_amberhive.png", true, || unpack(if crate::options::amberhive_floors() == 1 { crate::asset!("maps/amberhive_2f.json.gz") } else { crate::asset!("maps/amberhive_1f.json.gz") }));
    invite();
}
/// A handful of names for the whole session.
fn forever(s: String) -> &'static str { Box::leak(s.into_boxed_str()) }
fn folders() {
    let Ok(dirs) = std::fs::read_dir(host::path(Dir::Plugins).join("AtlasMaps")) else { return };
    let mut dirs: Vec<PathBuf> = dirs.flatten().map(|d| d.path()).filter(|d| d.join("map.json").is_file()).collect();
    dirs.sort();
    for dir in dirs { if let Err(e) = folder(dir.clone()) { error!("[Atlas/MapFile] map file from {} failed: {e}", dir.display()); } }
}
fn folder(dir: PathBuf) -> Result<(), String> {
    let text = std::fs::read_to_string(dir.join("map.json")).map_err(|e| e.to_string())?;
    let def = Def::read(&Json::parse(text.trim_start_matches('\u{feff}'))?)?;
    let picture = |kind: &str| { let f = format!("{kind}_{}.png", def.key); dir.join(&f).is_file().then(|| forever(f)) };
    let (button, icon, from) = (picture("button"), picture("icon"), dir.clone());
    add(Entry {
        key: forever(def.key.clone()), label: forever(def.name.clone()), json: Box::new(move || std::fs::read_to_string(from.join("map.json")).map_err(|e| e.to_string())), tweak: |_| (),
        files: Rc::new(Folder(dir.clone())), content: Box::new(move || folder_hash(&dir)), button, icon, external: true, of: None,
    });
    Ok(())
}
fn folder_hash(dir: &std::path::Path) -> String {
    let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.path().is_file()).map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    let mut h = kit::Hash::new();
    for n in names { h.add(n.as_bytes()); h.add(&std::fs::read(dir.join(&n)).unwrap_or_default()); }
    format!("file:{}", kit::hex(&h.done()).to_uppercase())
}

static READ: MainCell<RefCell<Option<(usize, Option<Rc<Def>>)>>> = MainCell::new(RefCell::new(None));
/// The map file has to be read again: a correction arrived, an option was changed.
pub fn forget() { *READ.borrow_mut() = None; }
/// The map with this number, corrections included.
pub fn def(number: usize) -> Option<Rc<Def>> {
    if let Some((n, d)) = &*READ.borrow() { if *n == number { return d.clone(); } }
    let e = at(number).filter(|e| e.of.is_none())?;
    let made = (e.json)().and_then(|t| Json::parse(t.trim_start_matches('\u{feff}'))).and_then(|j| crate::live::apply(e.key, j)).map(|mut d| { (e.tweak)(&mut d); Rc::new(d) });
    let made = made.map_err(|x| error!("[Atlas/Select] map '{}' failed: {x}", e.key)).ok();
    *READ.borrow_mut() = Some((number, made.clone()));
    made
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_maps() {
        for (gz, name) in [(crate::asset!("maps/train.json.gz"), "Polaris Express"), (crate::asset!("maps/amberhive_1f.json.gz"), "Amberhive"), (crate::asset!("maps/amberhive_2f.json.gz"), "Amberhive")] {
            assert_eq!(Json::parse(&unpack(gz).unwrap()).unwrap()["displayName"].str(), name);
        }
    }
}
