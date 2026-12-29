//! Sounds of the two mods: `sfx.<name>.ogg` of the packages.
//! ```ignore
//! SEASON.cue("candy_pop").play_at(place, 0.7);       // everything a `common::assets::Cue` can
//! SEASON.cue("candy_pop").warm();                    // when a round begins
//! SEASON.track("music.x.ogg")                        // any other sound by its full name
//! ```
use crate::prelude::*;
use common::assets::Cue;
use std::collections::BTreeMap;

pub(crate) type State = MainCell<RefCell<BTreeMap<String, &'static Cue>>>;
impl Season {
    /// One per name for the whole session.
    pub fn cue(&self, name: &str) -> &'static Cue { self.track(&format!("sfx.{name}.ogg")) }
    pub fn track(&self, file: &str) -> &'static Cue {
        let name = file.strip_suffix(".ogg").unwrap_or(file);
        if let Some(c) = self.cues.borrow().get(name) { return c; }
        let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
        let inside = self.inside(file);
        let c: &'static Cue = Box::leak(Box::new(match inside { Some(b) => Cue::new(leaked, b), None => Cue::stored(self.is.store, leaked) }));
        self.cues.borrow_mut().insert(name.into(), c);
        c
    }
}
