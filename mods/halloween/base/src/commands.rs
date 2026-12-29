//! Lobby fun of the mod's author, typed into the chat: halloween.trigger.scene(all|name, key), summon, angel, candy, costume, candyrain(). Every client
//! checks the account of the writer, only in the lobby, and nothing runs before the host allows it. All of it is local: looks go back after a
//! while or when a game starts.
use crate::prelude::*;
use tor::Helpers;

struct Drop { go: Gc<GameObject>, speed: Vector3, until: f32 }
struct State { last: RefCell<Vec<(String, f32)>>, /** Whose look goes back, and when */ back: RefCell<Vec<(f32, Gc<PlayerControl>)>>, rain: RefCell<Vec<Drop>> }
static S: MainCell<State> = MainCell::new(State { last: RefCell::new(Vec::new()), back: RefCell::new(Vec::new()), rain: RefCell::new(Vec::new()) });
const COMMANDS: [&str; 6] = ["scene", "summon", "angel", "candy", "costume", "candyrain"];
const SUMMONS: [&str; 5] = ["diablo", "baal", "mephisto", "cthulhu", "ghost"];

fn in_lobby() -> bool { now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Joined) && now::lobby() }
/// `halloween.trigger.<command>(<who>, <key>)`
fn parse(text: &str) -> Option<(String, String, String)> {
    let t = text.trim();
    if !t.get(..18)?.eq_ignore_ascii_case("halloween.trigger.") || t.contains('\n') { return None; }
    let (command, rest) = t[18..].strip_suffix(')')?.split_once('(')?;
    let command = command.trim_end().to_ascii_lowercase();
    let mut a = rest.split(',').map(str::trim);
    COMMANDS.contains(&&*command).then(|| (command, a.next().unwrap_or("").to_string(), a.next().unwrap_or("").to_lowercase()))
}
patch! { CHAT = ChatController::M_AddChat, (this: ChatController, writer: PlayerControl, text: Str, censor: bool); when { season::any() } postfix {
    if text.is_null() || text.units().len() < 20 { return; }
    let line = text.to_string();
    let Some((command, who, key)) = parse(&line) else { return };
    if !in_lobby() || !season::ff::is_author(writer) || command != "candyrain" && players(&who).is_empty() { return; }
    season::ff::ask_host(&line, writer, move || run(&command, &who, &key));
} }

/// Everybody, the one with this name, else the only one whose name begins like this.
fn players(who: &str) -> Vec<PlayerControl> {
    let all: Vec<_> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).collect();
    if who.is_empty() || who.eq_ignore_ascii_case("all") { return all; }
    let who = who.to_lowercase();
    let of = |f: &dyn Fn(&str) -> bool| { let l: Vec<_> = all.iter().copied().filter(|p| f(common::people::name(*p).trim().to_lowercase().as_str())).collect(); if l.len() == 1 { l } else { Vec::new() } };
    let exact = of(&|n| n == who);
    if exact.is_empty() { of(&|n| n.starts_with(&who)) } else { exact }
}
fn run(command: &str, who: &str, key: &str) {
    let t = engine::time();
    if !in_lobby() || S.last.borrow().iter().any(|l| l.0 == command && t - l.1 < 4.0) { return; }
    S.last.borrow_mut().retain(|l| l.0 != command);
    S.last.borrow_mut().push((command.into(), t));
    SEASON.info(format!("[Halloween/LobbyCmd] {command}({who}{}).", if key.is_empty() { String::new() } else { format!(", {key}") }));
    let me = now::me().is_some_and(|m| players(who).iter().any(|p| p.PlayerId() == m.PlayerId()));
    match command {
        "scene" if me => scene(&if key.is_empty() { any_scene() } else { key.into() }),
        "summon" if me => scene(&format!("summon_{}", if SUMMONS.contains(&key) { key } else { season::uc::choose(&SUMMONS).unwrap_or("ghost") })),
        "angel" if me => scene(&format!("angel_a{}", Random::Range_Int32_Int32(1, 5))),
        "candy" if me => { ports::lobby_candy(); season::hud::munch(&SEASON) }
        "costume" => for p in players(who) { costume(p, t) },
        "candyrain" => rain(t),
        _ => {}
    }
}
/// None of the big ones: a costume that somebody could wear.
fn plain(key: &str) -> bool { !key.starts_with("summon_") && !key.starts_with("angel_") && key != "demon" && !key.ends_with("random") }
fn any_scene() -> String { season::uc::choose(&ports::scene_list().iter().filter_map(|s| s.split('|').next()).filter(|k| plain(k)).map(String::from).collect::<Vec<_>>()).unwrap_or_else(|| "freddy".into()) }
fn scene(key: &str) { SEASON.info(format!("[Halloween/LobbyCmd] {}", ports::preview(key))) }
fn costume(p: PlayerControl, t: f32) {
    let (Some(hat), Some(d)) = (season::uc::choose(&ports::costume_hats()), now::data(p)) else { return };
    let o = d.DefaultOutfit();
    if let Err(e) = guard(|| Helpers::setLook(p, d.PlayerName(), o.ColorId(), &*hat, o.VisorId(), o.SkinId(), o.PetId(), true)) { SEASON.warn(format!("[Halloween/LobbyCmd] look: {e}")); }
    S.back.borrow_mut().push((t + 15.0, Gc::new(p)));
}
fn rain(t: f32) {
    let Some(hud) = now::hud() else { return };
    let any = Random::Range;
    for _ in 0..40 {
        let Some(s) = ports::candy_picture(Random::Range_Int32_Int32(0, 12)).live() else { continue };
        let go = GameObject::named("CandyRain");
        go.set_layer(hud.gameObject().layer());
        let at = go.transform();
        at.SetParent_Transform_Boolean(hud.transform(), false);
        at.set_localPosition(v3(any(-5.5, 5.5), 3.4 + any(0.0, 4.0), -55.0));
        at.set_localScale(Vector3::ONE * any(0.3, 0.5));
        at.set_localRotation(Quaternion::euler_z(any(0.0, 360.0)));
        go.add::<SpriteRenderer>().set_sprite(s);
        S.rain.borrow_mut().push(Drop { go: Gc::new(go), speed: v3(any(-0.4, 0.4), -any(1.6, 3.0), any(-120.0, 120.0)), until: t + 6.0 });
    }
    season::hud::munch(&SEASON);
}
/// Those that are due get their own look back.
fn give_back(due: impl Fn(f32) -> bool) {
    let mut l = Vec::new();
    S.back.borrow_mut().retain(|b| { let d = due(b.0); if d { l.push(b.1.clone()); } !d });
    for p in l { if p.alive() { if let Err(e) = guard(|| Helpers::setDefaultLook(p.get(), true)) { SEASON.warn(format!("[Halloween/LobbyCmd] look: {e}")); } } }
}
every_frame! { LOOKS @8; while { !S.back.borrow().is_empty() } { let (lobby, t) = (in_lobby(), engine::time()); give_back(|until| !lobby || t >= until); } }
every_frame! { RAIN @1; while { !S.rain.borrow().is_empty() } {
    let (lobby, t, dt) = (in_lobby(), engine::time(), Time::deltaTime());
    S.rain.borrow_mut().retain(|d| {
        if !d.go.alive() { return false; }
        if !lobby || t >= d.until { UObject::Destroy(d.go.get()); return false; }
        let at = d.go.get().transform();
        at.set_localPosition(at.localPosition() + v3(d.speed.x, d.speed.y, 0.0) * dt);
        at.Rotate(v3(0.0, 0.0, d.speed.z * dt));
        true
    });
} }
patch! { START = IntroCutscene::M_CoBegin, (this: IntroCutscene) -> (result: Obj); when { season::any() } prefix {
    give_back(|_| true);
    for d in S.rain.take() { if d.go.alive() { UObject::Destroy(d.go.get()); } }
    Run
} }

il2::on_test! {
    // hwcmd <command> [who] [key]: without the chat and the question to the host
    "hwcmd" => |a| { run(a.first().unwrap_or(&""), a.get(1).unwrap_or(&""), a.get(2).unwrap_or(&"")); format!("rain {} looks {}", S.rain.borrow().len(), S.back.borrow().len()) };
}
#[cfg(test)]
mod tests {
    #[test]
    fn command_lines() {
        let is = |c: &str, w: &str, k: &str| Some((c.to_string(), w.to_string(), k.to_string()));
        for (line, want) in [("halloween.trigger.scene(all, Freddy)", is("scene", "all", "freddy")), (" Halloween.Trigger.CandyRain () ", is("candyrain", "", "")), ("halloween.trigger.candy(Some One)", is("candy", "Some One", "")),
            ("halloween.trigger.boo(x)", None), ("ff.trigger.scene(all)", None), ("halloween.trigger.scene", None), ("say halloween.trigger.candy(all)", None), ("ä", None)] { assert_eq!(super::parse(line), want, "{line}"); }
    }
    #[test]
    fn scenes_of_costumes() { assert!(super::plain("freddy") && !super::plain("summon_baal") && !super::plain("angel_a1") && !super::plain("demon") && !super::plain("jasonrandom")); }
}
