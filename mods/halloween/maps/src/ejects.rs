//! The scenes in place of the exile of the game (C# GraveyardEject, HollowmereEject, CandyBowlEject), played by `common::eject`:
//! on Ravenhollow and in Hollowmere Manor the scenes of the map, on the maps of the game the monster under the bowl of candy.
use atlas_base::prelude::*;
use common::eject::{self, Doc, Run, Source};
use hw_base::{options, ports, SEASON, STORE};
use std::sync::OnceLock;

const VOID_SCENE: &str = "UnknownsCollection.VoidScene";
const SPECIAL: &str = "special_";

static GRAVE_DOC: &str = include_str!("../res/graveyard_eject.json");
static CANDY_DOC: &str = include_str!("../res/candy_eject.json");

/// Which of the three.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage { Graveyard, Villa, Candy }
impl Stage {
    fn tag(self) -> &'static str { match self { Stage::Graveyard => "GraveyardEject", Stage::Villa => "VillaEject", Stage::Candy => "CandyEject" } }
    fn doc(self) -> Option<&'static Doc> {
        static DOCS: [OnceLock<Option<Doc>>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
        DOCS[self as usize].get_or_init(|| {
            let text = match self { Stage::Graveyard => GRAVE_DOC, Stage::Candy => CANDY_DOC, Stage::Villa => core::str::from_utf8(hw_hollowmere::eject_doc()).unwrap_or("") };
            match eject::parse(text) {
                Ok(d) => { info!("[Halloween/{}] {} scene(s) loaded", self.tag(), d.scenes.len()); Some(d) }
                Err(e) => { warning!("[Halloween/{}] the scenes cannot be read: {e}", self.tag()); None }
            }
        }).as_ref()
    }
}

fn picture(file: &str) -> Option<Vec<u8>> { STORE.read(file).or_else(|| atlas_base::maps::own().open(file).and_then(|r| r())) }
fn sound(name: &str) -> Option<&'static common::assets::Cue> { Some(SEASON.cue(name)) }
const SOURCE: Source = Source { picture, sound };

#[derive(Default)]
struct State { seen: usize, exiles: [i32; 3], playing: Gc<ExileController>, forced: Vec<String>, warned: bool, tested: Gc<ExileController> }
static S: MainCell<std::sync::LazyLock<RefCell<State>>> = MainCell::new(std::sync::LazyLock::new(|| RefCell::new(State { forced: from_env(), ..State::default() })));
/// The test hook of C#: `UC_HALLOWEEN_EJECT=belfry,crypt`, one after the other.
fn from_env() -> Vec<String> { std::env::var("UC_HALLOWEEN_EJECT").unwrap_or_default().split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect() }

fn playing() -> bool { let p = S.borrow().playing.get(); p.alive() && ExileController::Instance().same(p) }
hw_base::provide! { candy_eject_plays = playing; }

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    let mut s = S.borrow_mut();
    (s.seen, s.exiles, s.playing) = (0, [0; 3], Gc::new(ExileController::NULL));
} }

every_frame! { WATCH; while { now::exile() || S.borrow().seen != 0 } {
    let Some(ec) = ExileController::Instance().live() else { let mut s = S.borrow_mut(); s.seen = 0; s.playing = Gc::new(ExileController::NULL); return };
    let at = ec.ptr() as usize;
    if core::mem::replace(&mut S.borrow_mut().seen, at) == at { return; }
    if let Some(stage) = stage(ec) { if let Err(e) = guard(|| start_scene(stage, ec)) { error!("[Halloween/{}] the scene failed, the exile of the game stays: {e}", stage.tag()); } }
} }

/// Whose turn it is, if anybody's.
fn stage(ec: ExileController) -> Option<Stage> {
    if il2::host::data(VOID_SCENE).as_bool() { return None; }
    let skeld = ec.is::<SkeldExileController>();
    if place::is("graveyard") { return skeld.then_some(Stage::Graveyard); }
    if place::is("villa") { return skeld.then_some(Stage::Villa); }
    // the bowl: only on the maps of the game, only when somebody goes, only with the look of Halloween
    if !(options::look::ON.bool() && SEASON.host_has()) || !il2::host::data("UnknownsAtlas.ActiveMap").is_null() { return None; }
    if thrown(ec).is_none() || season::place::eject_kind(ec).is_none() { return None; }
    if !(STORE.all_ready("candy_eject") && STORE.all_ready("villa_eject")) {
        if !core::mem::replace(&mut S.borrow_mut().warned, true) { info!("[Halloween/CandyEject] packages not ready yet, vanilla animation stays"); }
        return None;
    }
    Some(Stage::Candy)
}
fn thrown(ec: ExileController) -> Option<NetworkedPlayerInfo> { let d = ec.initData(); if d.is_null() { None } else { d.networkedPlayer().live() } }

fn start_scene(stage: Stage, ec: ExileController) {
    let Some(doc) = stage.doc() else { return };
    let who = thrown(ec);
    let skip = who.is_none();
    let (n, forced) = { let s = S.borrow(); (s.exiles[stage as usize], s.forced.clone()) };
    // the manor counts only the exiles it had a scene for
    if stage != Stage::Villa { S.borrow_mut().exiles[stage as usize] += 1; }
    let mut chosen = None;
    if !forced.is_empty() && stage != Stage::Villa {
        let want = &forced[n as usize % forced.len()];
        chosen = doc.scenes.iter().find(|s| s.skip == skip && &s.id == want);
    }
    if chosen.is_none() && stage == Stage::Graveyard {
        // a costume with an end of its own
        chosen = who.and_then(|w| ports::costume_of(&w.DefaultOutfit().HatId().to_string())).and_then(|key| doc.scenes.iter().find(|s| !s.skip && s.id == format!("{SPECIAL}{key}")));
    }
    if chosen.is_none() {
        let list: Vec<&'static eject::Scene> = doc.scenes.iter().filter(|s| s.skip == skip && !s.id.starts_with(SPECIAL)).collect();
        if list.is_empty() { return; }
        let pid = who.map_or(255, |w| w.PlayerId() as i32);
        let dead = GameData::Instance().live().map_or(0, |g| g.AllPlayers().iter().filter(|d| d.alive() && d.IsDead()).count() as i32);
        let game = now::client().map_or(0, |c| c.GameId());
        let seed = pid.wrapping_mul(7919).wrapping_add(dead.wrapping_mul(104729)).wrapping_add(game).wrapping_add(n.wrapping_mul(31));
        chosen = Some(list[season::dice::Seeded::new(seed).below(list.len())]);
    }
    let Some(scene) = chosen else { return };
    if stage == Stage::Villa { S.borrow_mut().exiles[stage as usize] += 1; }
    let mut run = Run::new(doc, scene, SOURCE, ec, None);
    run.calm = season::calm::on();
    eject::play(run);
    if stage == Stage::Candy {
        S.borrow_mut().playing = Gc::new(ec);
        SEASON.step("candy lead", || ports::candy_lead(ec));
    }
    info!("[Halloween/{}] scene {} (player {})", stage.tag(), scene.id, if skip { "none" } else { "yes" });
}

il2::on_test! {
    // hweject <graveyard|villa|candy> [<scene id>] [skip]: one scene now, with somebody or nobody; without a scene what there is
    "hweject" => |a| {
        let stage = match a.first() { Some(&"graveyard") => Stage::Graveyard, Some(&"villa") => Stage::Villa, Some(&"candy") => Stage::Candy, _ => return "graveyard|villa|candy [scene] [skip]".into() };
        let Some(doc) = stage.doc() else { return "no scenes".into() };
        let Some(&id) = a.get(1) else { return doc.scenes.iter().map(|s| format!("{}{} {:.1}", s.id, if s.skip { " (skip)" } else { "" }, s.length)).collect::<Vec<_>>().join(", ") };
        let (Some(ship), Some(hud)) = (ShipStatus::Instance().live(), now::hud()) else { return "no round".into() };
        let Some(scene) = doc.scenes.iter().find(|s| s.id == id) else { return "no such scene".into() };
        let all = atlas_base::frame::all();
        let thrown = all.iter().find(|p| !p.dead && !p.me).or_else(|| all.iter().find(|p| p.me)).and_then(|p| now::data(p.who));
        let who = thrown.filter(|_| !scene.skip && !a.contains(&"skip")).unwrap_or(NetworkedPlayerInfo::NULL);
        // one controller at a time, as in a game
        if let Some(old) = S.borrow().tested.get().live() { UObject::Destroy(old.gameObject()); }
        let ec = instantiate_free(ship.ExileCutscenePrefab());
        S.borrow_mut().tested = ec.into();
        ec.transform().SetParent_Transform_Boolean(hud.transform(), false);
        ec.transform().set_localPosition(v3(0.0, 0.0, -60.0));
        hud.SetHudActive(false);
        S.borrow_mut().seen = ec.ptr() as usize;
        ec.BeginForGameplay(who, false);
        let mut run = Run::new(doc, scene, SOURCE, ec, None);
        run.calm = season::calm::on();
        eject::play(run);
        format!("{} {:.1} s", scene.id, scene.length)
    };
}
