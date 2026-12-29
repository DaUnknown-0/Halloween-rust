//! The cinematic of the manor (frames and sound in the packages, played by Atlas) and the direction of its ejection scenes, which the
//! scene engine of the maps plays (C# HollowmereIntro and the data of HollowmereEject).
use crate::{map, res};
use atlas_base::maps::Reader;
use atlas_show::{cinematic, film};
use std::rc::Rc;

const PACK: &str = "villa_intro/";

pub fn start() {
    cinematic::register(map::KEY, || {
        if !res::exists("villa_intro/meta.json") { return None; }
        let files: film::Files = Rc::new(|name: &str| { let p = res::store().place(&format!("{PACK}{name}"))?; Some(Box::new(move || p.read()) as Reader) });
        Some(files)
    });
}
/// `villa_eject.json`: the scenes of the ejection, for the engine that plays them.
pub fn eject_doc() -> &'static [u8] { map::kept("villa_eject.json").unwrap_or(b"") }
