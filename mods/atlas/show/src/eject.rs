//! Our maps throw nobody out in front of the stars: each has scenes of its own, for somebody and for nobody. The host draws them at the beginning of a
//! meeting, so everybody sees the same. The scene of the Void modifier (Unknown's Collection) comes first.
use crate::engine::{self as scenes, Source};
use atlas_base::prelude::*;
use ::kit::Json;
use std::sync::OnceLock;

/// Host to all: number of the scene for somebody, number of the one for nobody (u8, u8).
const OP: u8 = 7;
struct State { next: Cell<(Option<u8>, Option<u8>)>, last: Cell<(usize, usize)>, exiles: Cell<i32>, seen: Cell<usize>, meeting: Cell<bool>, until: Cell<i32>, force: Cell<Option<usize>> }
static S: MainCell<State> = MainCell::new(State { next: Cell::new((None, None)), last: Cell::new((usize::MAX, usize::MAX)), exiles: Cell::new(0), seen: Cell::new(0), meeting: Cell::new(false), until: Cell::new(0), force: Cell::new(None) });
static F: Feature = Feature::new("eject", |_| true, || { ::il2::task::spawn(async { let _ = ::kit::work(all).await; }); }, || { S.seen.set(0); S.meeting.set(false); S.until.set(0); });

/// The scenes and for each the map it belongs to.
struct Scenes { doc: scenes::Doc, of: Vec<String> }
fn read(text: &str) -> Result<Scenes, String> {
    let of = Json::parse(text)?["scenes"].list().iter().map(|s| s["map"].str().to_string()).collect();
    Ok(Scenes { doc: scenes::parse(text)?, of })
}
/// Takes a moment for the first time: done on another thread as soon as a map stands.
fn all() -> Option<&'static Scenes> {
    static ALL: OnceLock<Option<Scenes>> = OnceLock::new();
    ALL.get_or_init(|| ::kit::zip::gunzip(asset!("eject_scenes.json.gz")).and_then(|d| read(&String::from_utf8_lossy(&d))).map_err(|e| warning!("[Atlas/Eject] the scenes cannot be read: {e}")).ok()).as_ref()
}
impl Scenes { fn list(&self, map: &str, skip: bool) -> Vec<&scenes::Scene> { self.doc.scenes.iter().zip(&self.of).filter(|(s, m)| *m == map && s.skip == skip).map(|s| s.0).collect() } }

macro_rules! sounds { ($($n:literal)*) => { fn sound(name: &str) -> Option<&'static Cue> { match name { $($n => { static C: Cue = Cue::stored(&maps::STORE, concat!("sfx_", $n)); Some(&C) })* _ => None } } }; }
sounds! { "boom" "chime" "clack" "click" "creak" "fire" "grind" "growl" "organ" "owl" "pop" "roar" "rush" "sizzle" "slam" "splash" "step" "thud" "thunder" "twig" "whoosh" }
const SOURCE: Source = Source { picture: |n| maps::own().open(n).and_then(|r| r()), sound };

pub fn start() {
    place::add(&F);
    rpc::register(OP, |r, from| if rpc::from_host(from) { S.next.set((Some(r.ReadByte()), Some(r.ReadByte()))); });
}
/// Not the same as the last time, if there is a choice.
fn another(n: usize, last: usize, mut pick: impl FnMut(usize) -> usize) -> usize { let i = pick(n); if n > 1 && i == last { (i + 1 + pick(n - 1)) % n } else { i } }
fn draw() {
    let Some(a) = all() else { return };
    let map = place::map();
    let (some, none) = (a.list(&map.key, false), a.list(&map.key, true));
    if some.is_empty() { return; }
    let dice = |n: usize| Random::Range_Int32_Int32(0, n as i32) as usize;
    let (last, i) = (S.last.get(), another(some.len(), S.last.get().0, dice));
    let k = if none.is_empty() { 0 } else { another(none.len(), last.1, dice) };
    S.next.set((Some(i as u8), Some(k as u8)));
    rpc::send(OP, |w| { w.Write_Byte(i as u8); w.Write_Byte(k as u8); });
    info!("[Atlas/Eject] host picked {} / {} for the next ejection", some[i].id, none.get(k).map_or("-", |s| &s.id));
}
/// Frames after a meeting in which it still looks every time: the exile must be caught in its first one.
const AFTER: i32 = 300;
every_frame! { WATCH @8; while { place::active() } {
    let (meeting, n) = (now::meeting(), engine::frame_count());
    if meeting && !S.meeting.get() && now::am_host() { draw(); }
    S.meeting.set(meeting);
    let ec = ExileController::Instance();
    if meeting || ec.alive() { S.until.set(n + AFTER); }
    if n < S.until.get() { stay(); }
    if !ec.alive() { S.seen.set(0); return; }
    if S.seen.replace(ec.0 as usize) == ec.0 as usize || ec.cast::<SkeldExileController>().is_null() { return; }
    if il2::host::data("UnknownsCollection.VoidScene").as_bool() { info!("[Atlas/Eject] the Void scene of Unknown's Collection runs"); return; }
    if let Err(e) = guard(|| play(ec)) { error!("[Atlas/Eject] the scene failed, the exile of the game stays: {e}"); }
} }
fn thrown(ec: ExileController) -> Option<NetworkedPlayerInfo> { let d = ec.initData(); if d.is_null() { None } else { d.networkedPlayer().live() } }
/// `System.Random(seed).Next(n)`: what every copy of Atlas falls back to when the host said nothing.
fn old_dice(seed: i32, n: usize) -> usize {
    let mut s = [0i32; 56];
    let (mut j, mut k, mut at) = (161803398 - seed.checked_abs().unwrap_or(i32::MAX), 1, 0);
    s[55] = j;
    for _ in 1..55 { at = (at + 21) % 55; s[at] = k; k = j - k; if k < 0 { k += i32::MAX; } j = s[at]; }
    for _ in 0..4 { for i in 1..56 { s[i] = s[i].wrapping_sub(s[1 + (i + 30) % 55]); if s[i] < 0 { s[i] += i32::MAX; } } }
    let mut v = s[1].wrapping_sub(s[22]);
    if v == i32::MAX { v -= 1; }
    if v < 0 { v += i32::MAX; }
    (v as f64 * (1.0 / i32::MAX as f64) * n as f64) as usize
}
fn play(ec: ExileController) {
    let who = thrown(ec);
    let (skip, map) = (who.is_none(), place::map());
    let Some(a) = all() else { return };
    let l = a.list(&map.key, skip);
    if l.is_empty() { return warning!("[Atlas/Eject] no scene for {}", map.key); }
    let (next, last) = (S.next.get(), S.last.get());
    let chosen = S.force.get().or(if skip { next.1 } else { next.0 }.map(usize::from));
    let i = chosen.map_or_else(|| {
        let dead = GameData::Instance().live().map_or(0, |g| g.AllPlayers().iter().filter(|d| d.alive() && d.IsDead()).count() as i32);
        let game = now::client().map_or(0, |c| c.GameId());
        old_dice(who.map_or(255, |w| w.PlayerId() as i32).wrapping_mul(7919).wrapping_add(dead.wrapping_mul(104729)).wrapping_add(game).wrapping_add(S.exiles.get().wrapping_mul(31)), l.len())
    }, |c| c % l.len());
    if skip { S.next.set((next.0, None)); S.last.set((last.0, i)); } else { S.next.set((None, next.1)); S.last.set((i, last.1)); }
    S.exiles.set(S.exiles.get() + 1);
    let run = scenes::Run::new(&a.doc, l[i], SOURCE, ec, None);
    scenes::play(run);
    info!("[Atlas/Eject] scene {} (player {})", l[i].id, if skip { "none" } else { "yes" });
}

il2::on_test! {
    // eject <number> [skip]: one scene now, with somebody or nobody. eject list: what there is for this map
    "eject" => |a| {
        let (Some(all), map) = (all(), place::map()) else { return "no scenes".into() };
        let skip = a.contains(&"skip");
        let l = all.list(&map.key, skip);
        let Some(i) = a.first().and_then(|n| n.parse::<usize>().ok()) else { return format!("{:?} / {:?}, next {:?}, exiles {}", all.list(&map.key, false).iter().map(|s| &s.id).collect::<Vec<_>>(), all.list(&map.key, true).iter().map(|s| &s.id).collect::<Vec<_>>(), S.next.get(), S.exiles.get()) };
        let (Some(ship), Some(hud)) = (ShipStatus::Instance().live(), now::hud()) else { return "no round".into() };
        S.force.set(Some(i));
        WATCH.wake();
        let who = if skip { NetworkedPlayerInfo::NULL } else { frame::all().iter().find(|p| !p.dead && !p.me).and_then(|p| now::data(p.who)).unwrap_or(NetworkedPlayerInfo::NULL) };
        let ec = instantiate_free(ship.ExileCutscenePrefab());
        ec.transform().SetParent_Transform_Boolean(hud.transform(), false);
        ec.transform().set_localPosition(v3(0.0, 0.0, -60.0));
        hud.SetHudActive(false);
        ec.BeginForGameplay(who, false);
        l.get(i % l.len().max(1)).map_or("none".into(), |s| format!("{} {:.1} s", s.id, s.length))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_map_has_its_scenes() {
        let text = String::from_utf8(::kit::zip::gunzip(asset!("eject_scenes.json.gz")).unwrap()).unwrap();
        let a = read(&text).unwrap();
        let n = |m: &str| (a.list(m, false).len(), a.list(m, true).len());
        assert_eq!([n("museum"), n("wald"), n("park"), n("amberhive"), n("train")], [(4, 2), (3, 2), (5, 2), (2, 2), (0, 0)]);
        let j = Json::parse(&text).unwrap();
        for e in j["scenes"].list().iter().flat_map(|s| s["events"].list()).filter_map(|e| e["sound"].text()) { assert!(sound(e).is_some(), "{e}"); }
    }
    #[test]
    fn never_twice_the_same() {
        for last in 0..4 { for (a, b) in [(last, 0), (last, 2), (1, 0)] { let mut l = vec![b, a]; let i = another(4, last, |_| l.pop().unwrap()); assert!(i != last && i < 4); } }
        assert_eq!(another(1, 0, |_| 0), 0);
    }
    #[test]
    fn the_same_dice_as_in_the_other_version() {
        // new System.Random(seed).Next(n)
        assert_eq!([(0, 100), (1, 100), (42, 100), (-42, 1000)].map(|(s, n)| old_dice(s, n)), [72, 24, 66, 668]);
    }
}
