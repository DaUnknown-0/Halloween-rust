//! The games of the lobby (C# `LobbyGames`, `LobbyCards`): their rules, who has the mod, the entries of the lobby menu and the two windows.
//! Boo! is in `boo`. Carving itself belongs to `hw-spooks`: the window asks it through the ports.
use crate::boo;
use crate::shared::*;
use common::ui::{self, TOP_LEFT, TOP_RIGHT};
use hw_base::ports::{self, CarvingClick, CarvingState};
use hw_base::LOBBY;
use std::collections::BTreeSet;

const RULES: u8 = 0;
const HELLO: u8 = 9;
const HELLO_VERSION: u8 = 1;
const PUMPKIN: Color = Color::rgb(1.0, 0.55, 0.12);
const GHOST: Color = Color::rgb(0.62, 0.74, 0.96);
const CARVING: u8 = 1;
const BOO: u8 = 2;
const PAD: f32 = 34.0;

// their own file, like the C# version: com.daunknown.unknownshalloween.lobby.cfg
il2::cfg! {
    pub SAVED_CARVING: bool = ("@lobby|Pumpkin Carving", "Enabled", false, "Players may carve pumpkins in the lobby (host setting, sent to everyone).");
    pub SAVED_SECONDS: i32 = ("@lobby|Boo", "Seconds", 90, "Length of a Boo! round in seconds (60-120).");
}

struct State {
    carving: Cell<bool>, seconds: Cell<i32>, modded: RefCell<BTreeSet<u8>>, hello_sent: Cell<bool>, game: Cell<i32>, was_lobby: Cell<bool>,
    rules_at: Cell<f32>, resend_at: Cell<f32>, menu_at: Cell<f32>, menu_done: Cell<bool>,
    card: Held<GameObject>, which: Cell<u8>, shown: RefCell<String>, refresh_at: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State {
    carving: Cell::new(false), seconds: Cell::new(90), modded: RefCell::new(BTreeSet::new()), hello_sent: Cell::new(false), game: Cell::new(i32::MIN), was_lobby: Cell::new(false),
    rules_at: Cell::new(-1.0), resend_at: Cell::new(0.0), menu_at: Cell::new(0.0), menu_done: Cell::new(false),
    card: Held::new(GameObject::NULL), which: Cell::new(0), shown: RefCell::new(String::new()), refresh_at: Cell::new(0.0),
});

pub(crate) fn carving_on() -> bool { S.carving.get() }
pub(crate) fn boo_seconds() -> i32 { S.seconds.get() }
pub(crate) fn can_edit() -> bool { now::am_host() || now::free_play() }
pub(crate) fn in_lobby() -> bool { now::lobby() && !ShipStatus::Instance().alive() && now::me().is_some() }
pub(crate) fn has_mod(player: u8) -> bool { now::me().is_some_and(|m| m.PlayerId() == player) || now::free_play() || S.modded.borrow().contains(&player) }
pub(crate) fn name_of(player: u8) -> String { now::player(player).and_then(now::data).map_or_else(|| "?".into(), |d| d.PlayerName().to_string()) }

pub(crate) fn start() {
    LOBBY.on(RULES, |_, r, from| {
        let (on, seconds) = (r.ReadBoolean(), r.ReadByte() as i32);
        if common::net::require_host(from, "Lobby.Rules") { rules(on, seconds) }
    });
    LOBBY.on(HELLO, |_, r, from| {
        r.ReadByte();
        if now::am_host() && from.alive() && S.modded.borrow_mut().insert(from.PlayerId()) {
            SEASON.info(format!("[Halloween/Lobby] player {} has the lobby games", from.PlayerId()));
        }
    });
}
/// A guest takes what the host says and answers once.
fn rules(on: bool, seconds: i32) {
    let changed = on != S.carving.get() || seconds != S.seconds.get();
    S.carving.set(on);
    S.seconds.set(seconds.clamp(60, 120));
    if !S.hello_sent.replace(true) {
        if let Some(c) = now::client() { LOBBY.send_to(c.HostId(), HELLO, |w| w.Write_Byte(HELLO_VERSION)); }
    }
    if changed { refresh(); }
}
/// LobbyGames.RulesChanged: the host has clicked.
fn rules_changed() {
    if !can_edit() { return; }
    S.seconds.set(S.seconds.get().clamp(60, 120));
    SAVED_CARVING.set(S.carving.get());
    SAVED_SECONDS.set(S.seconds.get());
    send_rules();
    refresh();
}
fn send_rules() {
    if !now::am_host() { return; }
    let (carving, seconds) = (S.carving.get(), S.seconds.get() as u8);
    LOBBY.send(RULES, |w| { w.Write(carving); w.Write_Byte(seconds); });
}
fn from_config() {
    S.carving.set(SAVED_CARVING.get());
    S.seconds.set(SAVED_SECONDS.get().clamp(60, 120));
}

fn game_id() -> i32 { now::client().filter(|c| c.GameState() != InnerNetClient_GameStates::NotJoined).map_or(i32::MIN, |c| c.GameId()) }
fn clear_session(why: &str) {
    SEASON.info(format!("[Halloween/Lobby] session cleared ({why})"));
    S.modded.borrow_mut().clear();
    S.hello_sent.set(false);
    boo::reset(why);
    close();
    S.was_lobby.set(false);
}

every_frame! { TICK; while { now::client().is_some() } { tick() } }
fn tick() {
    let game = game_id();
    if game != S.game.get() {
        if S.game.get() != i32::MIN || game == i32::MIN { clear_session(if game == i32::MIN { "left the lobby" } else { "new lobby" }); }
        S.game.set(game);
    }
    if !in_lobby() {
        if S.was_lobby.replace(false) {
            boo::reset("lobby over");
            close();
        }
        return;
    }
    S.was_lobby.set(true);
    register_menu();
    card_tick();
    if now::am_host() {
        let t = engine::real_time();
        if S.rules_at.get() > 0.0 && t >= S.rules_at.get() { S.rules_at.set(-1.0); send_rules(); }
        if t >= S.resend_at.get() { S.resend_at.set(t + 20.0); send_rules(); }
    }
    boo::tick();
}

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    let game = game_id();
    if game != S.game.get() { clear_session("joined a lobby") } else { boo::reset("back in the lobby") }
    S.game.set(game);
    if now::am_host() {
        from_config();
        S.rules_at.set(engine::real_time() + 1.0);
    } else {
        S.carving.set(false);
        S.seconds.set(90);
    }
} }
patch! { ARRIVED = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, data: ClientData); postfix {
    if !now::am_host() { return; }
    S.rules_at.set(engine::real_time() + 2.0);
    boo::send_state_soon();
} }
patch! { LEFT = AmongUsClient::M_OnPlayerLeft, (this: AmongUsClient, data: ClientData, reason: DisconnectReasons); postfix {
    if !data.is_null() { if let Some(p) = data.Character().live() { S.modded.borrow_mut().remove(&p.PlayerId()); } }
    if now::am_host() { boo::host_drop_leavers(); }
} }
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); postfix { boo::host_stop("game start") } }

// ---- the entries of the lobby menu of Forgotten Fixes

fn register_menu() {
    if S.menu_done.get() || engine::real_time() < S.menu_at.get() { return; }
    S.menu_at.set(engine::real_time() + 1.0);
    let added = season::ff::menu_entry("halloween.carving", 61, now::lobby, || format!("Pumpkin Carving{}", if carving_on() { say(" (an)", " (on)") } else { "" }), open_carving, PUMPKIN)
        && season::ff::menu_entry("halloween.boo", 62, now::lobby, || format!("Boo!{}", if boo::running() { say(" (läuft)", " (running)") } else { "" }), open_boo, GHOST);
    if added {
        S.menu_done.set(true);
        SEASON.info("[Halloween/Lobby] menu entries added to the UTS lobby menu.");
    }
}

// ---- the two windows

fn open_carving() { open(CARVING) }
fn open_boo() { open(BOO) }
fn card() -> Option<GameObject> { S.card.get().live() }
pub(crate) fn close() {
    if let Some(c) = card() { UObject::Destroy(c); }
    S.card.set(GameObject::NULL);
    S.which.set(0);
}
/// Built anew, if it is open.
pub(crate) fn refresh() {
    let which = S.which.get();
    if card().is_some() && which != 0 { open(which); }
}
fn signature(which: u8) -> String {
    if which == CARVING {
        let c = ports::carving_state();
        format!("{}/{}/{}", c.version, if c.voting { c.seconds_left } else { -1 }, carving_on())
    } else {
        format!("{}/{}", boo::signature(), S.seconds.get())
    }
}
fn card_tick() {
    if card().is_none() { return; }
    if Input::GetKeyDown(KeyCode::Escape) { close(); return; }
    if engine::real_time() < S.refresh_at.get() { return; }
    S.refresh_at.set(engine::real_time() + 0.5);
    let now_shown = signature(S.which.get());
    if now_shown != *S.shown.borrow() { refresh(); }
}
fn open(which: u8) {
    close();
    let shown = signature(which);
    *S.shown.borrow_mut() = shown;
    S.refresh_at.set(engine::real_time() + 1.0);
    let root = ui::canvas(if which == CARVING { "PumpkinCarvingMenu" } else { "BooMenu" }, 9500, true);
    S.card.set(root);
    S.which.set(which);
    ui::backdrop(root, close);
    SEASON.step("Halloween/Lobby card", || if which == CARVING { build_carving(root) } else { build_boo(root) });
}
fn header(card: GameObject, title: &str, color: Color, edit: bool) {
    ui::title_at(card, title, 16.0, 34.0, color);
    ui::button_at(card, "X", TOP_RIGHT, v2(-ui::FRAME_W - 12.0, -ui::FRAME_W - 12.0), v2(54.0, 54.0), ui::RED, 36.0, close);
    let who = if edit { say("Du bist der Host.", "You are the host.") } else { say("Der Host entscheidet.", "The host decides.") };
    ui::text(card, who, 18.0, if edit { ui::MUTED } else { ui::WARN }, v2(470.0, -36.0), v2(420.0, 30.0));
}
fn btn(card: GameObject, label: &str, x: f32, y: f32, width: f32, color: Color, click: impl Fn() + 'static) {
    ui::button_at(card, label, TOP_LEFT, v2(x, y), v2(width, 50.0), color, 20.0, click);
}
fn bold(t: TextMeshProUGUI) { if t.alive() { t.set_fontStyle(FontStyles::Bold); } }
fn click_carving(what: CarvingClick) {
    // Carve and Vote open a window of their own in place of this one.
    if matches!(what, CarvingClick::Carve | CarvingClick::Vote) { close(); }
    if ports::carving_click(what) { close(); } else if matches!(what, CarvingClick::Delete(_)) { refresh(); }
}
fn build_carving(root: GameObject) {
    const W: f32 = 1180.0;
    let state: CarvingState = ports::carving_state();
    let rows = ((state.faces.len().min(20) + 4) / 5).clamp(1, 4);
    let edit = can_edit();
    let card = ui::center_panel(root, v2(W, 420.0 + rows as f32 * 116.0));
    header(card, "Pumpkin Carving", PUMPKIN, edit);
    let mut y = -120.0;
    ui::text(card, say("Schnitze in 60 Sekunden ein Gesicht. Es leuchtet auf einer Laterne in der Lobby, mit deinem Namen. Der Host kann abstimmen lassen: der Sieger steht in der nächsten Runde am Startpunkt.",
        "Carve a face in 60 seconds. It glows on a lantern in the lobby with your name. The host can start a vote: the winner stands at the spawn point next round."),
        19.0, ui::MUTED, v2(PAD, y), v2(W - 2.0 * PAD, 60.0));
    y -= 84.0;
    let mut x = PAD;
    if edit {
        let on = carving_on();
        btn(card, if on { say("Schnitzen: an", "Carving: on") } else { say("Schnitzen: aus", "Carving: off") }, x, y, 260.0, if on { ui::GREEN } else { ui::GREY },
            || { S.carving.set(!S.carving.get()); rules_changed() });
        x += 280.0;
    }
    if carving_on() {
        let mine = now::me().is_some_and(|m| state.faces.iter().any(|f| f.0 == m.PlayerId()));
        btn(card, if mine { say("Neu schnitzen", "Carve again") } else { say("Schnitzen!", "Carve!") }, x, y, 260.0, PUMPKIN, || click_carving(CarvingClick::Carve));
        x += 280.0;
        if state.voting {
            btn(card, say("Abstimmen", "Vote"), x, y, 220.0, ui::BLUE, || click_carving(CarvingClick::Vote));
        } else if edit {
            btn(card, say("Abstimmung starten", "Start vote"), x, y, 280.0, if state.faces.len() >= 2 { ui::BLUE } else { ui::GREY }, || click_carving(CarvingClick::StartVote));
        }
        x += 300.0;
        if edit && state.voting { btn(card, say("Abstimmung beenden", "End vote"), x, y, 260.0, ui::AMBER, || click_carving(CarvingClick::EndVote)); }
    } else if !edit {
        ui::text(card, say("Der Host hat das Schnitzen nicht eingeschaltet.", "The host has not switched carving on."), 22.0, ui::WARN, v2(PAD, y - 10.0), v2(700.0, 34.0));
    }
    y -= 76.0;
    let status = if state.voting {
        let (s, n) = (state.seconds_left, state.ballots);
        if de() { format!("Abstimmung läuft: noch {s} s, {n} Stimme(n).") } else { format!("Vote running: {s} s left, {n} vote(s).") }
    } else if let Some((_, name)) = &state.winner {
        if de() { format!("Sieger: {name}. Sein Kürbis steht in der nächsten Runde am Startpunkt.") } else { format!("Winner: {name}. Their pumpkin stands at the spawn point next round.") }
    } else {
        let n = state.faces.len();
        if de() { format!("{n} Kürbis(se) geschnitzt.") } else { format!("{n} pumpkin(s) carved.") }
    };
    bold(ui::text(card, &status, 22.0, Color::WHITE, v2(PAD, y), v2(W - 2.0 * PAD, 34.0)));
    y -= 50.0;
    let (width, height) = ((W - 2.0 * PAD - 4.0 * 14.0) / 5.0, 104.0);
    for (i, (player, name)) in state.faces.iter().take(20).enumerate() {
        let player = *player;
        let tile = ui::field_in(card, v2(PAD + (i % 5) as f32 * (width + 14.0), y - (i / 5) as f32 * (height + 12.0)), v2(width, height), ui::FIELD, ui::RADIUS_TILE);
        ports::carving_lantern(tile, player, v2(8.0, -8.0), 88.0);
        bold(ui::text(tile, name, 18.0, Color::WHITE, v2(104.0, -14.0), v2(width - 112.0, 50.0)));
        if edit {
            ui::button_at(tile, say("Löschen", "Delete"), TOP_LEFT, v2(104.0, -58.0), v2(110.0, 36.0), ui::RED, 16.0, move || click_carving(CarvingClick::Delete(player)));
        }
    }
    if state.faces.is_empty() { ui::text(card, say("Noch keine Kürbisse.", "No pumpkins yet."), 20.0, ui::MUTED, v2(PAD, y), v2(600.0, 30.0)); }
}
fn build_boo(root: GameObject) {
    const W: f32 = 1000.0;
    let edit = can_edit();
    let card = ui::center_panel(root, v2(W, 560.0));
    header(card, "Boo!", GHOST, edit);
    let mut y = -120.0;
    ui::text(card, say("Lobby-Fangen: ein Spieler wird zum Geist und verwandelt andere mit dem Benutzen-Knopf. Wer zuletzt übrig ist, trägt bis zum Spielstart eine Krone.",
        "Lobby tag: one player becomes a ghost and turns others into ghosts with the Use button. The last one left wears a crown until the game starts."),
        19.0, ui::MUTED, v2(PAD, y), v2(W - 2.0 * PAD, 60.0));
    y -= 90.0;
    if edit {
        if boo::running() {
            btn(card, say("Boo! abbrechen", "Stop Boo!"), PAD, y, 260.0, ui::RED, || { boo::host_stop("stopped by the host"); refresh() });
        } else {
            btn(card, say("Boo! starten", "Start Boo!"), PAD, y, 260.0, if boo::can_start().is_ok() { ui::GREEN } else { ui::GREY }, || match boo::host_start() {
                Ok(()) => close(),
                Err(why) => { SEASON.info(format!("[Halloween/Lobby] Boo! not started: {why}")); refresh() }
            });
        }
        let x = PAD + 300.0;
        ui::text(card, say("Dauer", "Length"), 18.0, ui::MUTED, v2(x, y + 22.0), v2(200.0, 24.0));
        ui::button_at(card, "-", TOP_LEFT, v2(x, y), v2(50.0, 50.0), ui::TEAL, 30.0, || { S.seconds.set((S.seconds.get() - 15).max(60)); rules_changed() });
        let length = ui::text(card, &format!("{} s", S.seconds.get()), 24.0, Color::WHITE, v2(x + 56.0, y - 8.0), v2(110.0, 34.0));
        bold(length);
        length.set_alignment(TextAlignmentOptions::Center);
        ui::button_at(card, "+", TOP_LEFT, v2(x + 172.0, y), v2(50.0, 50.0), ui::TEAL, 30.0, || { S.seconds.set((S.seconds.get() + 15).min(120)); rules_changed() });
        if !boo::running() {
            if let Err(why) = boo::can_start() { ui::text(card, why, 18.0, ui::WARN, v2(PAD, y - 60.0), v2(W - 2.0 * PAD, 30.0)); }
        }
    }
    y -= 120.0;
    bold(ui::text(card, &boo::status_line(), 24.0, Color::WHITE, v2(PAD, y), v2(W - 2.0 * PAD, 80.0)));
}

il2::on_test! {
    // lobbygames: state; lobbygames carving | boo | close (opens a window); lobbygames rules <0|1> <seconds>;
    // lobbygames mod <player>..: test bots count as having the games
    "lobbygames" => |a| {
        match a.first() {
            Some(x) if *x == "mod" => { let ids = a[1..].iter().filter_map(|x| x.parse::<u8>().ok()); S.modded.borrow_mut().extend(ids); }
            Some(x) if *x == "carving" => open_carving(),
            Some(x) if *x == "boo" => open_boo(),
            Some(x) if *x == "close" => close(),
            Some(x) if *x == "rules" => {
                S.carving.set(a.get(1).is_some_and(|x| *x == "1"));
                if let Some(s) = a.get(2).and_then(|x| x.parse().ok()) { S.seconds.set(s); }
                rules_changed()
            }
            _ => {}
        }
        format!("lobby {} carving {} seconds {} modded {:?} menu {} window {}", in_lobby(), carving_on(), S.seconds.get(), S.modded.borrow(), S.menu_done.get(), S.which.get())
    };
}
