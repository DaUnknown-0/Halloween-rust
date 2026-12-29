//! Unknown's Halloween, the costumes and their kill scenes (`season::wear`, `season::scene`), and the look of the meeting, the last screen and the
//! dead (`dress`).
mod corpse;
mod dress;
mod lock;
mod spider;
mod spider_legs;
use hw_base::prelude::*;
use season::scene::Scene;
use season::wear::{self, Def, Look, Wardrobe};

const ACCENT: Look = Look { accent: true, ..Look::PLAIN };
/// Walks by its own clock, twelve pictures a second.
const GLIDES: Look = Look { still_walk: true, walk_fps: 12.0, ..ACCENT };
const fn angel(key: &'static str) -> Scene { Scene::new(key, 90, &[19, 34]).fps(22.5).flows() }
const fn summon(key: &'static str, flashes: &'static [i32]) -> Scene { Scene::new(key, 120, flashes).hold(0.6).fps(24.0) }
const ANGELS: [Scene; 4] = [angel("angel_a1"), angel("angel_a2"), angel("angel_a3"), angel("angel_a4")];

/// In the order of the shop. New ones go to the end.
static COSTUMES: [Def; 18] = [
    Def::new("freddy", "Halloween Freddy").scenes(&[Scene::new("freddy", 46, &[14, 20])]),
    Def::new("jason", "Halloween Jason").scenes(&[Scene::new("jason", 46, &[16, 30]), Scene::new("jasonlift", 60, &[25, 45])]),
    Def::new("xenomorph", "Halloween Xenomorph").look(ACCENT).scenes(&[Scene::new("xeno", 46, &[17, 22]), Scene::new("xenobite", 46, &[18, 31])]),
    Def::new("ghostface", "Halloween Ghostface").look(ACCENT).scenes(&[Scene::new("ghostface", 66, &[19, 23, 27, 44, 56])]),
    Def::new("thing", "Halloween Thing").look(ACCENT).scenes(&[Scene::new("thing", 60, &[12, 41])]),
    Def::new("predator", "Halloween Predator").look(ACCENT).scenes(&[Scene::new("predator", 62, &[25, 33])]),
    Def::new("sadako", "Halloween Sadako").look(ACCENT).scenes(&[Scene::new("sadako", 62, &[31, 56])]),
    Def::new("spider", "Halloween Spider").look(GLIDES).special(&spider::Spider).scenes(&[Scene::new("spider", 64, &[16, 42]).killer()]),
    Def::new("bvb", "Halloween BVB Fan").look(ACCENT),
    Def::new("sam", "Halloween Sam"),
    Def::new("dean", "Halloween Dean"),
    Def::new("castiel", "Halloween Castiel"),
    Def::new("angel", "Halloween Angel Ghost").look(Look { bodyless: true, no_bob: true, ..GLIDES }),
    Def::new("pumpkin", "Halloween Pumpkin Head").look(ACCENT).scenes(&[Scene::new("pumpkin", 56, &[22, 44])]),
    Def::new("reaper", "Halloween Reaper").look(GLIDES).scenes(&[Scene::new("reaper", 58, &[19, 30])]),
    Def::new("vampire", "Halloween Vampire").look(ACCENT).scenes(&[Scene::new("vampire", 56, &[24, 44])]),
    Def::new("medusa", "Halloween Medusa").look(ACCENT).scenes(&[Scene::new("medusa", 56, &[20, 40]).hold(1.2)]),
    Def::new("weepingangel", "Halloween Weeping Angel").look(Look { bodyless: true, idle_fps: 6.0, walk_intro: 4, ..GLIDES }).scenes(&ANGELS),
];
/// Scenes without a costume: Hollowmere, Ravenhollow, the summonings.
static ALONE: [(Scene, &str); 10] = [
    (Scene::new("demon", 48, &[22, 36]).hold(0.5), "Demon (pentagram)"),
    (ANGELS[0], "Weeping Angel: Mourning"), (ANGELS[1], "Weeping Angel: Hooded"), (ANGELS[2], "Weeping Angel: Cherub"), (ANGELS[3], "Weeping Angel: Ruined"),
    (summon("summon_diablo", &[54, 79]), "Summoning: Diablo"), (summon("summon_baal", &[63, 87]), "Summoning: Baal"), (summon("summon_mephisto", &[91]), "Summoning: Mephisto"),
    (summon("summon_cthulhu", &[56, 59, 64]), "Summoning: Cthulhu"), (summon("summon_ghost", &[62, 74]), "Summoning: Ghost"),
];
static WARDROBE: Wardrobe = Wardrobe::new(wear::Setup {
    of: &SEASON, own: &COSTUMES, extra: Some(Def::new("corpse", "Halloween Corpse").special(&corpse::Corpse)), file: "UC_HW_", tag: "[Halloween]", word: "Halloween", root: "HalloweenKill",
    command: "/loadcostumes", repo: "UnknownsHalloween-Assets", hat_scenes: true, alone: &ALONE, allowed, form: |p| ports::transformed(p).then_some("xenomorph"),
});
/// The host has the scenes on, and this one of them. The options are called by the scene, not by the costume.
fn allowed(costume: &str) -> bool {
    let key = match costume { "xenomorph" => "xeno", "weepingangel" => "angel", k => k };
    options::scene(key) && (now::free_play() || SEASON.host_has())
}

pub fn start() {
    WARDROBE.open();
    SEASON.on_reload(|who| wear::online::refresh(&WARDROBE, true, who));
    hw_base::MANOR.on(hw_base::SUB_SCENE, shown_by_host);
    dress::start();
}
hw_base::provide! {
    scene_list = || WARDROBE.scene_list();
    preview = |key| WARDROBE.preview(key);
    preview_for = preview_for;
    play_scene = |key, color| WARDROBE.play_alone(key, color);
    costume_hats = || WARDROBE.hat_ids();
    costume_of = |hat| WARDROBE.by_id(hat).map(|c| c.key.to_string());
    hats_ready = || WARDROBE.ready();
    candy_lead = dress::candy_lead;
}
fn preview_for(key: &str, player: u8) -> String {
    if now::me().is_some_and(|m| m.PlayerId() == player) { return WARDROBE.preview(key); }
    if !now::am_host() { return say("Nur der Host kann eine Szene für andere abspielen.", "Only the host can play a scene for someone else.").into(); }
    hw_base::MANOR.send(hw_base::SUB_SCENE, |w| { w.Write_Byte(player); w.Write_String(key); });
    if de() { format!("Szene '{key}' an Spieler {player} geschickt.") } else { format!("Scene '{key}' sent to player {player}.") }
}
fn shown_by_host(_sub: u8, r: MessageReader, from: PlayerControl) {
    let (player, key) = (r.ReadByte(), r.ReadString().to_string());
    if !common::net::is_host(from) { return SEASON.warn("[Halloween] a scene that did not come from the host is not played."); }
    if now::me().is_some_and(|m| m.PlayerId() == player) { SEASON.info(format!("[Halloween] host played kill scene for you: {}", WARDROBE.preview(&key))); }
}
