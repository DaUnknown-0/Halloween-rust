//! The games of Atlas in the costume of a map of a season: which game a task is, how it is called there, which pictures and words replace
//! those of Atlas (C# HollowmereTaskKit, WinterTaskKit). The tables are data, one per map; the pictures of a map are
//! `task_<prefix>_<kind>_<part>.png`.
use atlas_base::games;
use atlas_base::map::{Def, Table};
use game::TaskTypes;

/// One game of Atlas in a costume: the task, the kind, the name (None keeps it), its own pictures `task_<prefix>_<kind>_<part>.png`,
/// pictures of Atlas it swaps and texts it changes.
pub struct Skin {
    pub tasks: &'static [TaskTypes],
    pub kind: &'static str,
    pub name: Option<&'static str>,
    pub parts: &'static [&'static str],
    pub art: &'static [(&'static str, &'static str)],
    pub text: &'static [(&'static str, &'static str)],
}

pub const fn skin(tasks: &'static [TaskTypes], kind: &'static str, name: Option<&'static str>, parts: &'static [&'static str]) -> Skin { Skin { tasks, kind, name, parts, art: &[], text: &[] } }

/// The switches of the patch board in the order of C#.
const PATCH_ROOMS: [&str; 8] = ["Weapons", "Shields", "LifeSupp", "Nav", "Security", "Comms", "UpperEngine", "LowerEngine"];

pub fn put<K: PartialEq, V>(t: &mut Table<K, V>, k: K, v: V) {
    if let Some(e) = t.0.iter_mut().find(|e| e.0 == k) { e.1 = v; } else { t.0.push((k, v)); }
}
/// The game `kind` shows `to` where it asks for `from`.
pub fn art(d: &mut Def, kind: &str, from: &str, to: String) { put(&mut d.task_art, format!("{kind}:{from}"), to) }
/// The picture `part` of the game `kind` from the files of this map.
pub fn own(d: &mut Def, prefix: &str, kind: &str, part: &str) { art(d, kind, &format!("task_{kind}_{part}.png"), format!("task_{prefix}_{kind}_{part}.png")) }

/// Tasks, names, pictures and texts from `skins`. `small` names the switches of the patch board that have a `_small` picture.
pub fn dress(d: &mut Def, skins: &[Skin], prefix: &str, small: &[&str]) {
    for s in skins {
        // the games of Atlas this build does not have leave the task as it was
        if !games::knows(s.kind) { continue; }
        for &t in s.tasks {
            put(&mut d.games, t, s.kind.to_string());
            if let Some(n) = s.name { put(&mut d.task_names, t, n.to_string()); }
        }
        for p in s.parts { own(d, prefix, s.kind, p); }
        for (from, to) in s.art { art(d, s.kind, from, to.to_string()); }
        for (from, to) in s.text { put(&mut d.task_text, format!("{}:{from}", s.kind), to.to_string()); }
        if s.kind == "patchboard" {
            for room in PATCH_ROOMS {
                let suffix = if small.contains(&room) { "_small" } else { "" };
                art(d, s.kind, &format!("task_patchboard_icon_{room}.png"), format!("task_{prefix}_patchboard_icon_{room}{suffix}.png"));
            }
        }
    }
}
