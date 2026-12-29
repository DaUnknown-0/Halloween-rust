//! Costumes without an update of the mod: a list (costumes.json) and packages in the asset repository, folder `extra`. Checked at the start, when a
//! lobby is joined and when the author types the command. A new costume is in the shop as soon as its package is here, changed ones are exchanged
//! while they are worn. The list can also bring new pictures for costumes the mod has ("updates"), other numbers for them ("tweaks"), and a kill
//! scene for a hat of anybody else ("forHat"). What was found the last time is used when the internet is not there.
use super::{shop, Costume, Def, Look, Wardrobe};
use crate::prelude::*;
use crate::scene::Scene;
use common::version::Version;
use kit::Json;
use std::collections::BTreeSet;
use std::path::PathBuf;

const LIST: &str = "costumes.json";
const MOST: usize = 64;
const MOST_BYTES: i64 = 64 << 20;
/// Older ones would take a scene for a hat for a costume.
const HAT_SCENES_SINCE: Version = Version([1, 1, 4, 2]);

pub(super) struct State {
    loading: Cell<bool>, last: Cell<f32>, applied: RefCell<String>, scenes: RefCell<Vec<HatScene>>, announced: RefCell<BTreeSet<String>>,
    /// Packages with new pictures: the ones that are in use, the ones on their way, and what belongs to them.
    updates: RefCell<Vec<String>>, wanted: RefCell<Vec<String>>, tweaks: RefCell<Vec<Tweak>>, renew: RefCell<Vec<(&'static str, String)>>,
}
impl State {
    pub(super) const fn new() -> State {
        State {
            loading: Cell::new(false), last: Cell::new(-999.0), applied: RefCell::new(String::new()), scenes: RefCell::new(Vec::new()), announced: RefCell::new(BTreeSet::new()),
            updates: RefCell::new(Vec::new()), wanted: RefCell::new(Vec::new()), tweaks: RefCell::new(Vec::new()), renew: RefCell::new(Vec::new()),
        }
    }
}
/// A kill scene for a hat that is not ours.
#[derive(Clone, PartialEq, Debug)]
pub struct HatScene { pub hat: String, pub name: String, pub scene: Scene, package: String }

// ---------------------------------------------------------------------------------------------- the list

#[derive(Clone, PartialEq, Debug)]
struct Pack { file: String, sha: String, size: u64 }
#[derive(Clone, PartialEq, Debug, Default)]
struct Kill { key: Option<String>, main: Option<Scene>, alt: Option<Vec<Scene>> }
#[derive(Clone, PartialEq, Debug)]
struct Entry { key: String, name: String, pack: Pack, hat: Option<String>, look: Look, kill: Kill, variant: Option<(String, String)> }
#[derive(Clone, PartialEq, Debug)]
struct Tweak { key: String, walk_fps: Option<f32>, idle_fps: Option<f32>, walk_intro: Option<i32>, accent: Option<bool>, legs: Option<bool>, no_bob: Option<bool>, still_walk: Option<bool>, bodyless: Option<bool>, kill: Option<Kill> }
#[derive(Default, Debug, PartialEq)]
struct Lists { costumes: Vec<Entry>, updates: Vec<Pack>, tweaks: Vec<Tweak> }

fn low(b: u8) -> bool { b.is_ascii_lowercase() || b.is_ascii_digit() }
fn word(s: &str, len: core::ops::RangeInclusive<usize>, f: impl Fn(u8) -> bool) -> bool { len.contains(&s.len()) && s.starts_with(|c: char| c.is_ascii_lowercase()) && s.bytes().all(f) }
fn is_num(j: &Json) -> bool { matches!(j, Json::Num(_)) }
fn num(j: &Json, or: f32, min: f32, max: f32) -> f32 { if is_num(j) { (j.num() as f32).clamp(min, max) } else { or } }
fn leak(s: &str) -> &'static str { Box::leak(s.to_string().into_boxed_str()) }
fn plain_text(s: &str) -> bool { !s.contains('<') && !s.chars().any(char::is_control) }
fn hat_id(s: &str) -> bool { s.strip_prefix("hat_").is_some_and(|r| (1..=124).contains(&r.encode_utf16().count()) && r.chars().all(|c| c.is_alphanumeric() || "_.'-".contains(c))) }

fn pack(e: &Json, who: &str) -> Result<Pack, String> {
    let file = e["package"].text().unwrap_or("");
    if !file.strip_prefix("extra_").and_then(|f| f.strip_suffix(".hwp")).is_some_and(|f| (1..=60).contains(&f.len()) && f.bytes().all(|b| low(b) || b == b'_')) { return Err(format!("{who}bad package name '{file}'")); }
    let sha = e["sha256"].text().unwrap_or("").to_ascii_lowercase();
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) { return Err(format!("{who}{file}: bad sha256")); }
    let size = e["size"].int();
    if !is_num(&e["size"]) || !(8..=MOST_BYTES).contains(&size) { return Err(format!("{who}{file}: bad size")); }
    Ok(Pack { file: file.into(), sha, size: size as u64 })
}
fn scene_key(k: &Json) -> Result<Option<String>, String> {
    let Some(s) = k["key"].text() else { return Ok(None) };
    if word(s, 2..=32, |b| low(b) || b == b'_') { Ok(Some(s.into())) } else { Err(format!("bad scene key '{s}'")) }
}
fn scene(k: &Json, key: &str) -> Option<Scene> {
    let frames = num(&k["frames"], 0.0, 0.0, 200.0) as i32;
    let flashes: Vec<i32> = k["flashes"].list().iter().filter(|f| is_num(f)).map(|f| f.int() as i32).filter(|f| (0..200).contains(f)).take(16).collect();
    (frames > 0).then(|| Scene { hold: num(&k["hold"], 0.0, 0.0, 5.0), killer: k["killerLayers"].bool(), ..Scene::new(leak(key), frames, Box::leak(flashes.into_boxed_slice())) })
}
fn kill(k: &Json, own: &str) -> Result<Kill, String> {
    if !matches!(k, Json::Map(_)) { return Ok(Kill::default()); }
    let key = scene_key(k)?;
    let main = scene(k, key.as_deref().unwrap_or(own));
    let mut alt = Vec::new();
    for a in k["alt"].list().iter().take(8) { if let Some(key) = scene_key(a)? { alt.extend(scene(a, &key)); } }
    Ok(Kill { key, main, alt: matches!(k["alt"], Json::List(_)).then_some(alt) })
}
/// Is this one for our version?
fn fits(e: &Json, own: &Version) -> bool { e["minVersion"].text().is_none_or(|min| Version::parse(min).is_some_and(|m| *own >= m)) }
/// None: not for this version. An error names what is wrong, then the costume is left out.
fn costume(e: &Json, own: &Version, hats: bool) -> Result<Option<Entry>, String> {
    let key = e["key"].text().unwrap_or("");
    if !word(key, 2..=24, low) { return Err(format!("bad key '{key}'")); }
    if !fits(e, own) { return Ok(None); }
    let hat = if hats && e.has("forHat") { Some(e["forHat"].text().filter(|h| hat_id(h)).ok_or_else(|| format!("{key}: bad forHat product ID"))?.to_string()) } else { None };
    if hat.is_some() && e["minVersion"].text().and_then(Version::parse).is_none_or(|m| m < HAT_SCENES_SINCE) { return Err(format!("{key}: forHat requires minVersion {} or newer", HAT_SCENES_SINCE.name())); }
    let name = e["name"].text().map(String::from).or_else(|| hat.as_ref().map(|h| h[4..].replace('_', " "))).unwrap_or_default();
    if !(3..=40).contains(&name.encode_utf16().count()) || !plain_text(&name) { return Err(format!("{key}: bad name")); }
    let pack = pack(e, &format!("{key}: "))?;
    let look = Look {
        accent: e["hasAccent"].bool(), bodyless: e["hidesBody"].bool(), legs: e["hasLegs"].bool(), no_bob: e["noLiveBob"].bool(), still_walk: e["stillWalk"].bool(),
        walk_fps: num(&e["walkFps"], 10.0, 1.0, 30.0), idle_fps: num(&e["idleFps"], 10.0, 0.5, 30.0), walk_intro: num(&e["walkIntro"], 0.0, 0.0, 16.0) as i32,
    };
    let kill = kill(&e["kill"], key)?;
    if hat.is_some() && (kill.main.is_none() || kill.key.as_ref().is_some_and(|k| k != key) || kill.alt.as_ref().is_some_and(|a| !a.is_empty())) { return Err(format!("{key}: forHat requires a single kill scene with the entry's key")); }
    let text = |s: &Json| s.text().map(str::trim).filter(|s| !s.is_empty() && s.encode_utf16().count() <= 40 && plain_text(s)).map(String::from);
    let variant = if hats { text(&e["variantGroup"]).map(|g| (g, text(&e["variantLabel"]).unwrap_or_default())) } else { None };
    Ok(Some(Entry { key: key.into(), name, pack, hat, look, kill, variant }))
}
fn tweak(e: &Json) -> Result<Tweak, String> {
    let key = e["key"].text().unwrap_or("");
    if !word(key, 2..=24, low) { return Err(format!("bad key '{key}'")); }
    let yes = |p: &str| if let Json::Bool(b) = e[p] { Some(b) } else { None };
    let n = |p: &str, min, max| is_num(&e[p]).then(|| num(&e[p], 0.0, min, max));
    let kill = if matches!(e["kill"], Json::Map(_)) { Some(kill(&e["kill"], key)?) } else { None };
    Ok(Tweak {
        key: key.into(), walk_fps: n("walkFps", 1.0, 30.0), idle_fps: n("idleFps", 0.5, 30.0), walk_intro: n("walkIntro", 0.0, 16.0).map(|v| v as i32),
        accent: yes("hasAccent"), legs: yes("hasLegs"), no_bob: yes("noLiveBob"), still_walk: yes("stillWalk"), bodyless: yes("hidesBody"), kill,
    })
}
/// `hats`: scenes for hats and groups of variants are allowed. The second value is what was left out, for the log.
fn parse(text: &str, own: &Version, hats: bool) -> Result<(Lists, Vec<String>), String> {
    let j = Json::parse(text)?;
    if j["format"].int() != 1 { return Err(format!("format {} is not supported by this version", j["format"].int())); }
    let (mut l, mut out) = (Lists::default(), Vec::new());
    for e in j["updates"].list() {
        match pack(e, "") { Ok(p) if fits(e, own) => l.updates.push(p), Ok(p) => out.push(format!("{} needs a newer version, skipped", p.file)), Err(e) => out.push(format!("update skipped: {e}")) }
    }
    for e in j["tweaks"].list() {
        match tweak(e) { Ok(t) if fits(e, own) => l.tweaks.push(t), Ok(t) => out.push(format!("tweak {} needs a newer version, skipped", t.key)), Err(e) => out.push(format!("tweak skipped: {e}")) }
    }
    for e in j["costumes"].list() {
        if l.costumes.len() >= MOST { out.push(format!("more than {MOST} online costumes, the rest is skipped")); break; }
        match costume(e, own, hats) {
            Ok(None) => out.push(format!("{} needs version {} or newer, skipped", e["key"].str(), e["minVersion"].str())),
            Ok(Some(c)) if l.costumes.iter().any(|o| o.key == c.key || o.name == c.name || o.pack.file == c.pack.file) => out.push(format!("{}: key, name or package listed twice, skipped", c.key)),
            Ok(Some(c)) if c.hat.is_some() && l.costumes.iter().any(|o| o.hat == c.hat) => out.push(format!("{}: this hat already has a scene, skipped", c.key)),
            Ok(Some(c)) => l.costumes.push(c),
            Err(e) => out.push(format!("entry skipped: {e}")),
        }
    }
    Ok((l, out))
}

// ---------------------------------------------------------------------------------------------- loading it

impl Wardrobe {
    fn extra_folder(&self) -> PathBuf { self.is.of.store().folder().join("extra") }
    fn extra_source(&self) -> String { let own = self.is.of.store().other_source(); own.map_or_else(|| format!("https://raw.githubusercontent.com/{}/{}/main/extra/", common::REPO_OWNER, self.is.repo), |s| format!("{}extra/", s.strip_suffix("files/").unwrap_or(&s))) }
    fn say(&self, text: impl AsRef<str>) { self.info(format!("(online) {}", text.as_ref())) }
    fn add_pack(&self, p: &Pack) { self.is.of.store().add_extra(&p.file, p.size, &p.sha, &format!("{}{}", self.extra_source(), p.file), &self.extra_folder().join(&p.file)) }
}
pub(super) fn open(w: &'static Wardrobe) {
    if let Err(e) = std::fs::create_dir_all(w.extra_folder()) { w.warn(format!("(online) folder: {e}")); }
    load(w, true);
}
/// Reads the list again. `forced` by the author, else at most once a minute.
pub fn refresh(w: &'static Wardrobe, forced: bool, why: &str) {
    let s = &w.s.net;
    if s.loading.get() || engine::real_time() - s.last.get() < if forced { 5.0 } else { 60.0 } { return; }
    w.say(format!("checking the costume list again ({why})"));
    load(w, false);
}
fn load(w: &'static Wardrobe, at_start: bool) {
    let s = &w.s.net;
    s.loading.set(true);
    s.last.set(engine::real_time());
    let (url, agent, cache) = (format!("{}{LIST}?t={}", w.extra_source(), kit::Clock::utc().seconds() / 60), format!("{}/{}", w.is.of.is.name.replace([' ', '\''], ""), w.is.of.is.version.name()), w.extra_folder().join(LIST));
    task::spawn(async move {
        let to = cache.clone();
        let got = kit::work(move || {
            let r = kit::http::Request { url: &url, agent: &agent, silence: 20, ..Default::default() }.send();
            match r { Ok(r) if r.ok() => Ok(r.text()), Ok(r) if r.status == 404 => Err(None), Ok(r) => Err(Some(format!("HTTP {}", r.status))), Err(e) => Err(Some(e)) }
        }).await.unwrap_or_else(|e| Err(Some(e)));
        s.loading.set(false);
        let (text, fresh) = match got {
            Ok(t) => (t, true),
            Err(None) => return w.say("no costume list in the asset repository (404)"),
            Err(Some(e)) => { w.warn(format!("(online) costume list not loaded ({e}), using the last one")); if !at_start { return; } match std::fs::read_to_string(&to) { Ok(t) => (t.trim_start_matches('\u{feff}').into(), false), Err(_) => return } }
        };
        if !at_start && text == *s.applied.borrow() { return; }
        let (lists, left_out) = match parse(&text, &w.is.of.is.version, w.is.hat_scenes) { Ok(l) => l, Err(e) => return w.warn(format!("(online) costume list unreadable: {e}")) };
        for l in left_out { w.warn(format!("(online) {l}")); }
        if fresh {
            let part = to.with_extension("json.part");
            let _ = std::fs::write(&part, &text).and_then(|()| std::fs::rename(&part, &to));
            if at_start { clean(w, &lists); }
        }
        *s.applied.borrow_mut() = text;
        w.say(format!("{} costume(s): {}; {} update package(s), {} tweak(s)", lists.costumes.len(), lists.costumes.iter().map(|c| &c.key[..]).collect::<Vec<_>>().join(", "), lists.updates.len(), lists.tweaks.len()));
        apply(w, lists);
    });
}
/// Packages nobody lists any more.
fn clean(w: &Wardrobe, l: &Lists) {
    let keep: BTreeSet<&str> = l.costumes.iter().map(|c| &c.pack.file[..]).chain(l.updates.iter().map(|u| &u.file[..])).collect();
    for f in std::fs::read_dir(w.extra_folder()).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().to_ascii_lowercase();
        if !keep.contains(&n[..]) && (n.ends_with(".hwp") || n.ends_with(".part")) && std::fs::remove_file(f.path()).is_ok() { w.say(format!("removed {n} (no longer listed)")); }
    }
}

// ---------------------------------------------------------------------------------------------- applying it

fn all_of(c: &Costume) -> impl Iterator<Item = &'static str> { std::iter::once(c.key).chain(c.scenes.borrow().iter().map(|s| s.key).collect::<Vec<_>>()) }
fn apply(w: &'static Wardrobe, l: Lists) {
    let (scenes, costumes): (Vec<Entry>, Vec<Entry>) = l.costumes.into_iter().partition(|c| c.hat.is_some());
    for c in costumes { w.add_pack(&c.pack); add(w, c); }
    let known: BTreeSet<&str> = w.is.alone.iter().map(|s| s.0.key).chain(w.costumes().iter().flat_map(|c| all_of(c))).collect();
    let mut hats = Vec::new();
    for e in scenes {
        if known.contains(&e.key[..]) { w.warn(format!("(online) {}: hat scene key already in use, skipped", e.key)); continue; }
        let (Some(hat), Some(scene)) = (e.hat.clone(), e.kill.main) else { continue };
        w.add_pack(&e.pack);
        hats.push(HatScene { hat, name: e.name, scene, package: e.pack.file });
    }
    let old = w.s.net.scenes.replace(hats);
    for o in old { if !w.s.net.scenes.borrow().iter().any(|n| n.package == o.package) { w.is.of.store().remove_extra(&o.package); } }
    updates(w, l.updates, l.tweaks);
}
fn scenes_of(k: &Kill) -> Vec<Scene> { k.main.into_iter().chain(k.alt.iter().flatten().copied().filter(|_| k.main.is_some())).collect() }
fn announce(w: &Wardrobe, c: &Costume, e: &Entry) {
    if !w.is.hat_scenes { return; }
    if e.variant.is_none() && !w.s.net.announced.borrow_mut().remove(c.name) { return; }
    if e.variant.is_some() { w.s.net.announced.borrow_mut().insert(c.name.into()); }
    let (group, label) = e.variant.clone().unwrap_or_default();
    crate::ff::hat_group(&c.id, &group, &label);
}
fn add(w: &'static Wardrobe, e: Entry) {
    if let Some(c) = w.costumes().into_iter().find(|c| c.online() && c.key == e.key) { return change(w, c, e); }
    if w.costumes().iter().any(|c| c.name == e.name || all_of(c).any(|k| k == e.key)) { return w.warn(format!("(online) costume '{}' clashes with a known costume, skipped.", e.key)); }
    let c = Costume::new(w, &Def::new(leak(&e.key), leak(&e.name)).look(e.look), Some(e.pack.file.clone()), false);
    *c.scenes.borrow_mut() = scenes_of(&e.kill);
    announce(w, c, &e);
    w.s.all.borrow_mut().push(c);
    w.is.of.store().when_ready(&e.pack.file, shop::due);
}
fn change(w: &'static Wardrobe, c: &'static Costume, e: Entry) {
    c.look.set(Look { bodyless: c.look.get().bodyless, ..e.look });
    set_kill(c, &e.kill);
    announce(w, c, &e);
    if e.name != c.name { w.say(format!("costume '{}' renamed to '{}': takes effect after a restart.", c.key, e.name)); }
    if c.package.borrow().as_ref() == Some(&e.pack.file) { return; }
    w.s.net.renew.borrow_mut().retain(|r| r.0 != c.key);
    w.s.net.renew.borrow_mut().push((c.key, e.pack.file.clone()));
    w.is.of.store().when_ready(&e.pack.file, renewed);
}
/// The new package of a costume that is known already has arrived.
fn renewed() {
    for w in super::all() {
        let store = w.is.of.store();
        let (due, rest): (Vec<_>, Vec<_>) = w.s.net.renew.take().into_iter().partition(|r| store.ready(&r.1));
        w.s.net.renew.borrow_mut().extend(rest);
        for (key, file) in due {
            let Some(c) = w.costume(key) else { continue };
            if let Some(old) = c.package.replace(Some(file.clone())) { store.remove_extra(&old); }
            // it had not been in the shop with the old one yet
            if c.registered.get() { shop::refresh(c); } else { shop::due(); }
            w.say(format!("costume '{key}' updated to {file}."));
        }
    }
}
fn set_kill(c: &Costume, k: &Kill) {
    let mut s = c.scenes.borrow_mut();
    let (old, alt) = (s.first().copied(), s.iter().skip(1).copied().collect::<Vec<_>>());
    let main = match (k.main, old) { (Some(m), Some(o)) if k.key.is_none() => Some(Scene { key: o.key, fps: o.fps, ..m }), (Some(m), o) => Some(Scene { fps: o.map_or(m.fps, |o| o.fps), ..m }), (None, o) => o };
    let alt = k.alt.clone().unwrap_or(alt);
    // a list cannot say how the band lights up, that belongs to the scene
    let flows: Vec<&str> = s.iter().filter(|s| s.flows).map(|s| s.key).collect();
    *s = main.into_iter().chain(alt.into_iter().filter(|_| main.is_some())).map(|n| Scene { flows: flows.contains(&n.key), ..n }).collect();
}
fn updates(w: &'static Wardrobe, l: Vec<Pack>, tweaks: Vec<Tweak>) {
    let s = &w.s.net;
    *s.wanted.borrow_mut() = l.iter().map(|p| p.file.clone()).collect();
    *s.tweaks.borrow_mut() = tweaks;
    for p in l.iter().filter(|p| !s.updates.borrow().contains(&p.file)) { w.add_pack(p); }
    for p in &l { w.is.of.store().when_ready(&p.file, updated); }
    if l.is_empty() { updated(); }
}
/// One of the update packages has arrived, or there is none. Once all are here, the ones that are not wanted any more go and the numbers change.
fn updated() {
    for w in super::all() {
        let (s, store) = (&w.s.net, w.is.of.store());
        let mut files = Vec::new();
        for p in s.wanted.borrow().iter() { if store.ready(p) && !s.updates.borrow().contains(p) { let n = store.names(p); w.say(format!("update package {p} ready ({} file(s))", n.len())); files.extend(n); s.updates.borrow_mut().push(p.clone()); } }
        let complete = s.wanted.borrow().iter().all(|p| s.updates.borrow().contains(p));
        if complete { s.updates.borrow_mut().retain(|p| { let keep = s.wanted.borrow().contains(p); if !keep { files.extend(store.names(p)); store.remove_extra(p); } keep }); }
        if !files.is_empty() {
            let hit: Vec<_> = w.costumes().into_iter().filter(|c| { let p = format!("hats.hw_{}_", c.key); files.iter().any(|f| f.starts_with(&p)) }).collect();
            for c in &hit { shop::refresh(c); }
            w.say(format!("update: {} file(s) changed, {} costume(s) reloaded; kill scenes use the new pictures from the next kill.", files.len(), hit.len()));
        }
        if complete { apply_tweaks(w); }
    }
}
/// Always starting from what the mod itself says.
fn apply_tweaks(w: &'static Wardrobe) {
    let tweaks = w.s.net.tweaks.borrow().clone();
    let old: Vec<_> = w.costumes().into_iter().map(|c| (c, c.look.get(), c.scenes.borrow().clone())).collect();
    for c in w.costumes() { if let Some((look, scenes)) = c.plain.take() { c.look.set(look); *c.scenes.borrow_mut() = scenes; } }
    for t in &tweaks {
        let Some(c) = w.costumes().into_iter().find(|c| !c.online() && c.key == t.key) else { w.say(format!("tweak for unknown costume '{}' skipped.", t.key)); continue };
        let l = c.look.get();
        if c.plain.borrow().is_none() { *c.plain.borrow_mut() = Some((l, c.scenes.borrow().clone())); }
        c.look.set(Look {
            walk_fps: t.walk_fps.unwrap_or(l.walk_fps), idle_fps: t.idle_fps.unwrap_or(l.idle_fps), walk_intro: t.walk_intro.unwrap_or(l.walk_intro), accent: t.accent.unwrap_or(l.accent), legs: t.legs.unwrap_or(l.legs),
            no_bob: t.no_bob.unwrap_or(l.no_bob), still_walk: t.still_walk.unwrap_or(l.still_walk), bodyless: t.bodyless.unwrap_or(l.bodyless),
        });
        if let Some(k) = &t.kill { set_kill(c, k); }
    }
    // which pictures are needed depends on two of the switches
    for (c, look, _) in old { let n = c.look.get(); if (n.accent, n.still_walk) != (look.accent, look.still_walk) { c.strips.take().release(); } }
    if !tweaks.is_empty() { w.say(format!("{} costume tweak(s) applied.", tweaks.len())); }
}
impl Wardrobe {
    /// Scenes for hats of others whose pictures are here, or all of them.
    pub fn hat_scenes(&self, ready: bool) -> Vec<HatScene> { self.s.net.scenes.borrow().iter().filter(|h| !ready || self.hat_scene_ready(h)).cloned().collect() }
    pub fn hat_scene_ready(&self, h: &HatScene) -> bool { let s = self.is.of.store(); s.ready(&h.package) && s.names(&h.package).iter().any(|n| *n == format!("hats.hk_{}_back_01.png", h.scene.key)) }
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); when { super::any() } postfix { for w in super::all() { refresh(w, false, "lobby joined"); } } }

// ---------------------------------------------------------------------------------------------- the command

patch! { SAID = ChatController::M_SendChat, (this: ChatController); when { super::any() } prefix @FIRST {
    let Some(field) = this.freeChatField().live() else { return Run };
    let text = field.Text();
    if text.is_null() { return Run; }
    let text = text.to_string().trim().to_lowercase();
    let Some(w) = super::all().into_iter().find(|w| w.is.command == text) else { return Run };
    field.Clear();
    if let Some(q) = this.quickChatMenu().live() { q.Clear(); }
    let Some(me) = now::me() else { return Skip };
    let say = |t: &str| this.AddChat(me, &format!("{}: {t}", w.is.of.is.name)[..], true);
    if !crate::ff::is_author(me) { say("this command is only for the mod author."); return Skip; }
    w.s.net.last.set(-999.0);
    refresh(w, true, w.is.command);
    say(if w.is.of.send_reload() { "costume list is being reloaded for everyone in the lobby." } else { "costume list is being reloaded." });
    Skip
} }
il2::on_test! {
    // onlinecostumes [load]: what the lists have brought
    "onlinecostumes" => |a| {
        if a.first() == Some(&"load") { for w in super::all() { w.s.net.last.set(-999.0); refresh(w, true, "test"); } }
        super::all().iter().map(|w| format!("{}: loading {} online {} hat scenes {} updates {}", w.is.of.is.short, w.s.net.loading.get(), w.costumes().iter().filter(|c| c.online()).map(|c| c.key).collect::<Vec<_>>().join(","),
            w.hat_scenes(false).iter().map(|h| format!("{}{}", h.hat, if w.hat_scene_ready(h) { "" } else { " (coming)" })).collect::<Vec<_>>().join(","), w.s.net.updates.borrow().join(","))).collect::<Vec<_>>().join(" | ")
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    const V: Version = Version([1, 4, 0, 0]);
    fn read(costumes: &str) -> (Lists, Vec<String>) { parse(&format!(r#"{{"format":1,"costumes":[{costumes}]}}"#), &V, true).unwrap() }
    fn one(key: &str, more: &str) -> String { format!(r#"{{"key":"{key}","name":"Halloween {key}","package":"extra_{key}.hwp","sha256":"{}","size":900{more}}}"#, "aB".repeat(32)) }
    #[test]
    fn a_good_list() {
        let (l, out) = read(&one("wisp", r#","hasAccent":true,"walkFps":99,"walkIntro":3,"variantGroup":" Wisps ","kill":{"frames":60,"flashes":[3,-1,500,9],"hold":1.5,"alt":[{"key":"wisp_b","frames":20},{"frames":5}]}"#));
        assert!(out.is_empty(), "{out:?}");
        let c = &l.costumes[0];
        assert_eq!((c.look.accent, c.look.walk_fps, c.look.walk_intro, c.look.idle_fps), (true, 30.0, 3, 10.0));
        assert_eq!(c.variant, Some(("Wisps".into(), String::new())));
        let k = scenes_of(&c.kill);
        assert_eq!((k.len(), k[0].key, k[0].frames, k[0].flashes, k[0].hold, k[1].key), (2, "wisp", 60, &[3, 9][..], 1.5, "wisp_b"));
        assert_eq!((c.pack.size, &c.pack.sha[..4]), (900, "abab"));
    }
    #[test]
    fn scenes_for_hats() {
        let of = |more: &str| read(&format!(r#"{{"key":"zed","package":"extra_zed.hwp","sha256":"{}","size":900,"forHat":"hat_Zed_Mask"{more}}}"#, "ab".repeat(32)));
        let (l, _) = of(r#","minVersion":"1.1.4.2","kill":{"frames":10}"#);
        assert_eq!((l.costumes[0].name.as_str(), l.costumes[0].hat.as_deref(), l.costumes[0].kill.main.unwrap().key), ("Zed Mask", Some("hat_Zed_Mask"), "zed"));
        // too old for it, no scene, two scenes, another key
        for bad in [r#","kill":{"frames":10}"#, r#","minVersion":"1.1.4.2""#, r#","minVersion":"1.1.4.2","kill":{"frames":10,"alt":[{"key":"b","frames":2},{"key":"cc","frames":2}]}"#, r#","minVersion":"1.1.4.2","kill":{"frames":10,"key":"other"}"#] {
            let (l, out) = of(bad);
            assert!(l.costumes.is_empty() && out.len() == 1, "{bad}: {out:?}");
        }
    }
    #[test]
    fn bad_entries_are_left_out() {
        for bad in [one("Santa", ""), one("santa", r#","minVersion":"9.0""#), one("x", ""), one("santa", "").replace("900", "7"), one("santa", "").replace("extra_santa", "../santa"), one("santa", "").replace("Halloween santa", "<b>santa"),
            one("santa", r#","kill":{"frames":3,"key":"Bad Key"}"#), one("santa", "").replace("abab", "zz")] {
            let bad = if bad.contains("zz") || !bad.contains("santa\",\"name") { bad } else { bad };
            let (l, out) = read(&bad);
            if bad.contains("aBaB") && bad.contains("extra_santa.hwp") && !bad.contains("9.0") && !bad.contains("Bad Key") && bad.contains("900") && !bad.contains("<b>") && !bad.contains("Santa") { continue; }
            assert!(l.costumes.is_empty() && out.len() == 1, "{bad}: {out:?}");
        }
        let (l, out) = read(&[one("santa", ""), one("santa", ""), one("elf", "")].join(","));
        assert_eq!((l.costumes.len(), out.len()), (2, 1));
        assert!(parse(r#"{"format":2}"#, &V, true).is_err() && parse("x", &V, true).is_err());
    }
    #[test]
    fn tweaks_and_updates() {
        let t = format!(r#"{{"format":1,"updates":[{{"package":"extra_fix_1.hwp","sha256":"{}","size":10}},{{"package":"fix.hwp"}}],"tweaks":[{{"key":"sam","idleFps":0.1,"hidesBody":false,"walkFps":"x"}}]}}"#, "0f".repeat(32));
        let (l, out) = parse(&t, &V, false).unwrap();
        assert_eq!((l.updates.len(), out.len()), (1, 1));
        assert_eq!((l.tweaks[0].idle_fps, l.tweaks[0].bodyless, l.tweaks[0].walk_fps, l.tweaks[0].accent), (Some(0.5), Some(false), None, None));
    }
    #[test]
    fn ids_of_hats() {
        assert!(hat_id("hat_Zed's-Mask.2") && hat_id("hat_Kürbis") && !hat_id("hat_") && !hat_id("hat_a b") && !hat_id("Zed"));
    }
}
