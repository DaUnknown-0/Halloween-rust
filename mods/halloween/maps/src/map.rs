//! Ravenhollow Cemetery in the list of maps of Atlas (C# GraveyardMap): the map file and its small pictures are in the DLL, the rest comes
//! from the packages of Halloween, the pictures of the map under `graveyard.<file>`.
use atlas_base::live;
use atlas_base::map::Def;
use atlas_base::maps::{self, Entry, Files, Reader};
use common::store::Place;
use il2::prelude::*;
use std::rc::Rc;

pub const KEY: &str = "graveyard";
static MAP: &[u8] = include_bytes!("../data/graveyard.json.gz");

#[rustfmt::skip]
static KEPT: &[(&str, &[u8])] = &[
    ("button_graveyard.png", include_bytes!("../res/button_graveyard.png")),
    ("icon_graveyard.png", include_bytes!("../res/icon_graveyard.png")),
    ("graveyard_minimap.png", include_bytes!("../res/graveyard_minimap.png")),
    ("task_ui_plaque_gy.png", include_bytes!("../res/task_ui_plaque_gy.png")),
];

struct Cemetery;
impl Files for Cemetery {
    fn open(&self, file: &str) -> Option<Reader> {
        if let Some(d) = KEPT.iter().find(|e| e.0 == file).map(|e| e.1) { return Some(Box::new(move || Some(d.to_vec()))); }
        let store = &hw_base::STORE;
        let p: Place = store.place(&format!("graveyard.{file}")).or_else(|| store.place(file))?;
        Some(Box::new(move || p.read()))
    }
    fn waiting(&self, file: &str) -> bool { let s = &hw_base::STORE; s.pending(&format!("graveyard.{file}")) }
    fn all_ready(&self, prefix: &str) -> bool { hw_base::STORE.all_ready(prefix) }
}

fn json() -> Result<String, String> {
    kit::zip::gunzip(MAP).map_err(|e| e.to_string()).and_then(|d| String::from_utf8(d).map_err(|e| e.to_string()))
}

/// Ground areas of consoles whose picture misleads the rule of Atlas (C# FixFootprints). Empty: one walks over it.
fn tweak(d: &mut Def) {
    let mut set = |key: &str, area: &[f32]| match d.footprints.0.iter_mut().find(|e| e.0 == key) {
        Some(e) => e.1 = area.to_vec(),
        None => d.footprints.0.push((key.to_string(), area.to_vec())),
    };
    for sys in ["Comms", "LifeSupp", "LowerEngine", "Nav", "Security", "Shields", "UpperEngine", "Weapons"] { set(&format!("{sys}/DivertPowerConsole/1"), &[-0.13, -0.15, 0.13, 0.15]); }
    set("Shields/ShieldConsole/0", &[-0.47, -0.36, 0.47, 0.3]);
    set("AdminTable", &[-0.84, -0.43, 0.84, 0.6]);
    set("UpperEngine/FuelEngineConsole/0", &[-0.47, -0.18, 0.4, 0.3]);
    set("LifeSupp/NoOxyConsole/0", &[]);
    set("Admin/NoOxyConsole/1", &[]);
}

pub fn register() {
    let ok = maps::add(Entry {
        key: KEY, label: "Ravenhollow", json: Box::new(json), tweak, content: Box::new(|| format!("graveyard:{}", env!("CARGO_PKG_VERSION"))),
        files: Rc::new(Cemetery), button: Some("button_graveyard.png"), icon: Some("icon_graveyard.png"), external: true, of: None,
    });
    if ok { live::set_source(KEY, "DaUnknown-0/UnknownsHalloween-Assets"); }
    info!("[Halloween/Graveyard] Ravenhollow Cemetery {} Unknown's Atlas", if ok { "registered with" } else { "NOT registered with" });
    atlas_base::peers::again();
}
