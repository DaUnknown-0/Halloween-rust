//! Hollowmere in the list of maps of Atlas: the four variants of the map file (size and upper floor), what only Rust knows about it, the
//! tasks it takes from Atlas and from the upper floor, and its pictures from the asset repository of Halloween.
use crate::{options, res, tables};
use atlas_base::map::Def;
use atlas_base::maps::{self, Entry, Files, Reader};
use atlas_base::live;
use common::store::Place;
use il2::prelude::*;
use std::rc::Rc;

pub const KEY: &str = "villa";
static SMALL: &[u8] = include_bytes!("../data/small.json.gz");
static LARGE: &[u8] = include_bytes!("../data/large.json.gz");
static SMALL_UP: &[u8] = include_bytes!("../data/small_up.json.gz");
static LARGE_UP: &[u8] = include_bytes!("../data/large_up.json.gz");

/// Which variant the last map file was: size and upper floor.
static VARIANT: MainCell<Cell<(bool, bool)>> = MainCell::new(Cell::new((false, false)));
pub fn variant() -> (bool, bool) { VARIANT.get() }

/// What C# keeps in its DLL: button, icon, minimaps, a few small pictures of the tasks, the direction of the ejection.
#[rustfmt::skip]
static KEPT: &[(&str, &[u8])] = &[
    ("button_villa.png", include_bytes!("../res/button_villa.png")),
    ("icon_villa.png", include_bytes!("../res/icon_villa.png")),
    ("task_eject_px.png", include_bytes!("../res/task_eject_px.png")),
    ("task_eject_vignette.png", include_bytes!("../res/task_eject_vignette.png")),
    ("task_hm_patchboard_icon_Balcony.png", include_bytes!("../res/task_hm_patchboard_icon_Balcony.png")),
    ("task_hm_patchboard_icon_Comms.png", include_bytes!("../res/task_hm_patchboard_icon_Comms.png")),
    ("task_hm_patchboard_icon_Laboratory.png", include_bytes!("../res/task_hm_patchboard_icon_Laboratory.png")),
    ("task_hm_patchboard_icon_LifeSupp.png", include_bytes!("../res/task_hm_patchboard_icon_LifeSupp.png")),
    ("task_hm_patchboard_icon_LowerEngine.png", include_bytes!("../res/task_hm_patchboard_icon_LowerEngine.png")),
    ("task_hm_patchboard_icon_Nav.png", include_bytes!("../res/task_hm_patchboard_icon_Nav.png")),
    ("task_hm_patchboard_icon_Security.png", include_bytes!("../res/task_hm_patchboard_icon_Security.png")),
    ("task_hm_patchboard_icon_Shields.png", include_bytes!("../res/task_hm_patchboard_icon_Shields.png")),
    ("task_hm_patchboard_icon_Shields_small.png", include_bytes!("../res/task_hm_patchboard_icon_Shields_small.png")),
    ("task_hm_patchboard_icon_UpperEngine.png", include_bytes!("../res/task_hm_patchboard_icon_UpperEngine.png")),
    ("task_hm_patchboard_icon_UpperEngine_small.png", include_bytes!("../res/task_hm_patchboard_icon_UpperEngine_small.png")),
    ("task_hm_patchboard_icon_Weapons.png", include_bytes!("../res/task_hm_patchboard_icon_Weapons.png")),
    ("task_ui_plaque_villa.png", include_bytes!("../res/task_ui_plaque_villa.png")),
    ("task_villa_icon_bat.png", include_bytes!("../res/task_villa_icon_bat.png")),
    ("task_villa_icon_candle.png", include_bytes!("../res/task_villa_icon_candle.png")),
    ("task_villa_icon_key.png", include_bytes!("../res/task_villa_icon_key.png")),
    ("task_villa_icon_raven.png", include_bytes!("../res/task_villa_icon_raven.png")),
    ("task_villa_icon_skull.png", include_bytes!("../res/task_villa_icon_skull.png")),
    ("villa_eject.json", include_bytes!("../res/villa_eject.json")),
    ("villa_minimap_large.png", include_bytes!("../res/villa_minimap_large.png")),
    ("villa_minimap_large_up.png", include_bytes!("../res/villa_minimap_large_up.png")),
    ("villa_minimap_small.png", include_bytes!("../res/villa_minimap_small.png")),
    ("villa_minimap_small_up.png", include_bytes!("../res/villa_minimap_small_up.png")),
];
pub fn kept(file: &str) -> Option<&'static [u8]> { KEPT.iter().find(|e| e.0 == file).map(|e| e.1) }

/// The files of the map in the packages of Halloween.
struct Villa;
impl Files for Villa {
    fn open(&self, file: &str) -> Option<Reader> {
        if let Some(d) = kept(file) { return Some(Box::new(move || Some(d.to_vec()))); }
        let p: Place = res::store().place(file)?;
        Some(Box::new(move || p.read()))
    }
    fn waiting(&self, file: &str) -> bool { res::store().pending(file) }
    fn all_ready(&self, prefix: &str) -> bool { res::ready(prefix) }
}

fn json() -> Result<String, String> {
    let (large, upper) = (options::large(), options::upper());
    VARIANT.set((large, upper));
    let gz = match (large, upper) { (false, false) => SMALL, (true, false) => LARGE, (false, true) => SMALL_UP, (true, true) => LARGE_UP };
    info!("[Halloween/Villa] building {} {} the upper floor", if large { "large" } else { "small" }, if upper { "with" } else { "without" });
    kit::zip::gunzip(gz).map_err(|e| e.to_string()).and_then(|d| String::from_utf8(d).map_err(|e| e.to_string()))
}

/// What the file does not say. Which variant it is was noted by `json`.
fn tweak(d: &mut Def) {
    let (large, upper) = VARIANT.get();
    d.camera_zoom = 1.35;
    let tops = match (large, upper) { (false, false) => tables::TOPS_SMALL, (true, false) => tables::TOPS_LARGE, (false, true) => tables::TOPS_SMALL_UP, (true, true) => tables::TOPS_LARGE_UP };
    d.tops = atlas_base::map::Table(tops.to_vec());
    crate::task_skins::apply(d, large);
    // the upper floor brings its own games
    if upper { crate::upper::apply(d); }
}

pub use season::dress::put;
pub fn register() {
    let ok = maps::add(Entry {
        key: KEY, label: "Hollowmere", json: Box::new(json), tweak, content: Box::new(|| format!("villa:{}", env!("CARGO_PKG_VERSION"))),
        files: Rc::new(Villa), button: Some("button_villa.png"), icon: Some("icon_villa.png"), external: true, of: None,
    });
    if ok { live::set_source(KEY, "DaUnknown-0/UnknownsHalloween-Assets"); }
    info!("[Halloween/Villa] Hollowmere Manor {} Unknown's Atlas", if ok { "registered with" } else { "NOT registered with" });
    atlas_base::peers::again();
}
/// Is the map standing?
pub fn active() -> bool { atlas_base::place::is(KEY) }
