//! Into the wardrobe of The Other Roles: it reads hats from pictures in a folder of its own, so ours are written there first.
use super::{all, any, frames, moving, Costume, Wardrobe, MADE};
use crate::prelude::*;
use std::collections::BTreeSet;
use std::path::PathBuf;
use tor::{CustomHat, CustomHatManager, HatManagerPatches, List_CustomHat, List_Str};

/// Ours in that folder.
static FILES: MainCell<RefCell<BTreeSet<String>>> = MainCell::new(RefCell::new(BTreeSet::new()));
fn folder() -> PathBuf { CustomHatManager::HatsDirectory().to_string().into() }

impl Costume {
    /// File in the packages, file for The Other Roles.
    fn picture(&self, what: &str) -> (String, String) {
        let to = |end: &str| format!("{}{}{end}.png", self.home.is.file, self.key);
        if !what.is_empty() { return (self.file(what), to(&format!("_{what}"))); }
        let of = self.home.is.of;
        (if self.extra { format!("hats.hw_{}.png", self.key) } else if of.has(&self.file("main")) { self.file("main") } else { self.file("1") }, to(""))
    }
    /// Its pictures in the folder: is there a main one, one for behind, one for the ladder?
    fn write(&self) -> Option<(bool, bool)> {
        let put = |what: &str| { let (from, to) = self.picture(what); let ok = self.home.is.of.has(&from) && put(self.home, &from, &to); FILES.borrow_mut().insert(to); ok };
        if !put("") { return None; }
        Some(if self.extra { (false, false) } else { (put("back"), put("climb")) })
    }
    fn hat(&self) -> Option<CustomHat> {
        let (back, climb) = self.write()?;
        let h = CustomHat::new();
        h.set_Name(self.name);
        h.set_Author(common::REPO_OWNER);
        h.set_Package(self.home.is.of.is.name);
        h.set_Resource(&self.picture("").1[..]);
        h.set_Adaptive(self.extra);
        h.set_Bounce(!self.extra);
        h.set_Behind(back);
        if back { h.set_BackResource(&self.picture("back").1[..]); }
        if climb { h.set_ClimbResource(&self.picture("climb").1[..]); }
        Some(h)
    }
}
/// Writes it unless it is there already.
fn put(w: &Wardrobe, from: &str, to: &str) -> bool {
    let Some(data) = w.is.of.read(from) else { return false };
    let at = folder().join(to);
    if std::fs::read(&at).is_ok_and(|old| old == *data) { return true; }
    match std::fs::create_dir_all(folder()).and_then(|()| std::fs::write(&at, &data)) { Ok(()) => { w.info(format!("wrote {to}.")); true } Err(e) => { w.warn(format!("could not write {to}: {e}")); false } }
}
/// A package has arrived: what can be worn now goes into the shop.
pub(super) fn due() {
    for w in all() {
        let first = !w.s.ready.get();
        if first && !w.is.of.store().all_ready("hats_") { continue; }
        let own = |c: &Costume| c.package.borrow().as_ref().map_or(first, |p| w.is.of.store().ready(p));
        let l: Vec<&'static Costume> = w.s.all.borrow().iter().copied().filter(|c| !c.registered.get() && own(c)).collect();
        if l.is_empty() { continue; }
        let list = CustomHatManager::UnregisteredHats();
        let mut new = Vec::new();
        for c in l {
            let Some(h) = c.hat() else { w.warn(format!("costume '{}': main picture missing, skipped.", c.key)); continue };
            if CustomHatManager::ViewDataCache().has(&Str::new(c.name)) || list.to_vec().iter().any(|o| o.Name().is(c.name)) { w.warn(format!("a hat named '{}' is already registered, ours is skipped.", c.name)); continue; }
            list.add(&h);
            c.registered.set(true);
            new.push(c.name);
        }
        if first { w.s.ready.set(true); w.is.of.set_packs(true); }
        if new.is_empty() { continue; }
        if first { w.info(format!("registered {} costume hat(s).", new.len())); } else { w.info(format!("online costume(s) in the shop: {}.", new.join(", "))); }
        // The Other Roles looks at its list of new hats once; this makes it look again
        if HatManagerPatches::isLoaded() { HatManagerPatches::set_isLoaded(false); w.info("costume hats arrived after TOR's hat loading, adding them now."); }
    }
}
// Our files are not in the repository of The Other Roles, and a hat without a checksum means "download me" there.
patch_tor! { STRIP = CustomHatManager::M_GenerateDownloadList, (hats: List_CustomHat) -> (files: List_Str); when { any() } postfix {
    if files.is_null() { return; }
    let own = FILES.borrow();
    for (i, f) in files.to_vec().iter().enumerate().rev() { if own.contains(&f.to_string()) { files.remove_at(i); } }
} }
patch_tor! { MADE_ONE = CustomHatManager::M_CreateHatBehaviour, (ch: CustomHat, test: bool) -> (made: HatData); when { any() } postfix {
    if !made.alive() { return; }
    let name = ch.Name().to_string();
    let c = all().iter().find_map(|w| w.s.all.borrow().iter().copied().find(|c| c.registered.get() && c.name == name));
    let Some(c) = c else { return };
    c.data.borrow_mut().push(Gc::new(made));
    let mut l = MADE.borrow_mut();
    let at = made.ptr() as usize;
    if let Err(i) = l.binary_search_by_key(&at, |x| x.0) { l.insert(i, (at, c)); }
    drop(l);
    moving::look_again();
} }
/// Its pictures have changed: loaded again when somebody wears it, and The Other Roles gets the new ones, also on the heads.
pub fn refresh(c: &'static Costume) {
    c.strips.take().release();
    let _ = c.write();
    if !c.registered.get() { return; }
    let (w, of) = (c.home, c.home.is.of);
    let Some(v) = CustomHatManager::ViewDataCache().get(&Str::new(c.name)).and_then(|v| v.live()) else { return w.warn(format!("online costume '{}': TOR's hat data not found, new pictures after a restart.", c.key)) };
    let part = |what: &str| { let f = c.picture(what).0; if of.has(&f) { frames::picture(of, &f).live() } else { None } };
    if let Some(s) = part("") { v.set_MainImage(s); v.set_FloorImage(s); }
    let back = part("back");
    v.set_BackImage(back.unwrap_or(Sprite::NULL));
    if let Some(s) = part("climb") { v.set_ClimbImage(s); v.set_LeftClimbImage(s); }
    for d in c.data.borrow().iter().filter(|d| d.alive()) { d.set_InFront(back.is_none()); }
    for p in now::players() {
        let Some(h) = p.cosmetics().live().and_then(|c| c.hat().live()) else { continue };
        if super::made_from(h.Hat()).is_some_and(|o| core::ptr::eq(o, c)) { h.PopulateFromViewData(); }
    }
    w.info(format!("online costume '{}': TOR's hat data renewed (back image {}).", c.key, if back.is_some() { "yes" } else { "no" }));
}
il2::on_test! {
    // costumes [Halloween|ColdCase]: how many can be worn; wear <player> <key>
    "costumes" => |a| {
        all().iter().filter(|w| a.first().is_none_or(|n| w.is.of.is.short.replace(' ', "") == *n)).map(|w| format!("{} ready {}: {}", w.is.of.is.short, w.ready(), w.s.all.borrow().iter().map(|c| format!("{}{}{}", c.key, if c.registered.get() { "" } else { " (out)" }, if c.data.borrow().is_empty() { " (not made)" } else { "" })).collect::<Vec<_>>().join(", "))).collect::<Vec<_>>().join(" | ")
    };
    "wear" => |a| {
        let (Some(p), Some(key)) = (a.first().and_then(|p| p.parse().ok()).and_then(now::player), a.get(1)) else { return "wear <player> <key>".into() };
        let c = all().iter().find_map(|w| w.s.all.borrow().iter().copied().find(|c| c.key == *key));
        if c.is_none() && !key.starts_with("hat_") { return "no such costume here".into(); }
        let id = c.map_or(key.to_string(), |c| c.id.clone());
        p.RpcSetHat(&id[..]);
        id
    };
}
