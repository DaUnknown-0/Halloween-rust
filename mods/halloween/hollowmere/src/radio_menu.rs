//! Who may speak at the radio (C# HollowmereWorld.RadioMicMenu and MicCommandPatch): the window behind the entry in the lobby menu
//! and the chat command /mic.
use crate::radio_mic as mic;
use atlas_base::prelude::*;
use common::ui;

const ACCENT: Color = Color::rgb(0.86, 0.56, 0.22);
const WIDE: f32 = 1100.0;
const PAD: f32 = 34.0;
const COLS: usize = 3;

struct State { root: Held<GameObject>, registered: Cell<bool>, next_try: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { root: Held::new(GameObject::NULL), registered: Cell::new(false), next_try: Cell::new(0.0) });

fn text(en: &'static str, de: &'static str) -> &'static str { if season::de() { de } else { en } }
pub fn close() {
    let root = S.root.get();
    if root.alive() { UObject::Destroy(root); }
    S.root.set(GameObject::NULL);
}
fn refresh_if_open() { if S.root.get().alive() { open(); } }
fn players() -> Vec<PlayerControl> {
    let mut all: Vec<PlayerControl> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).collect();
    all.sort_by_key(|p| p.PlayerId());
    all
}
pub fn open() {
    if let Err(e) = guard(build) {
        warning!("[Halloween/Villa] radio mic menu failed: {e}");
        close();
    }
}
fn build() {
    close();
    let host = now::am_host();
    let list = if host { mic::load() } else { Vec::new() };
    if host { mic::host_send(); }
    let players = players();
    let rows = players.len().div_ceil(COLS).max(1);
    let root = ui::canvas("RadioMicMenu", 9500, true);
    S.root.set(root);
    ui::backdrop(root, close);
    let card = ui::center_panel(root, v2(WIDE, 330.0 + rows as f32 * 68.0));
    let mut y = ui::title_at(card, "Radio Microphone", 16.0, 34.0, ACCENT);
    ui::close_button(card, close);
    let full = WIDE - 2.0 * PAD;
    ui::text(card, if host {
        text("Who may speak at the radio in Hollowmere Manor. Click a player to switch. Saved on this PC and sent to every player.",
             "Wer am Funktisch in Hollowmere Manor sprechen darf. Klick auf einen Spieler schaltet um. Gespeichert auf diesem PC und an alle geschickt.")
    } else { text("Read only: the host decides.", "Nur lesen: der Host entscheidet.") }, 19.0, if host { ui::MUTED } else { ui::WARN }, v2(PAD, y - 6.0), v2(full, 54.0));
    y -= 66.0;
    let mode = mic::mode();
    let name = match mode { 1 => "Everyone", 2 => "Off", _ => "Selected Players" };
    let note = if mode == 0 { "" } else { text("  (this list only counts in Selected Players)", "  (die Liste gilt nur bei Selected Players)") };
    let t = ui::text(card, &format!("{}{name}{note}", text("Mode: ", "Modus: ")), 22.0, if mode == 0 { Color::WHITE } else { ui::WARN }, v2(PAD, y), v2(full, 34.0));
    t.set_fontStyle(FontStyles::Bold);
    y -= 38.0;
    ui::text(card, text("The mode is a game setting under Hollowmere Manor.", "Den Modus stellst du in den Spieleinstellungen unter Hollowmere Manor ein."),
        17.0, ui::MUTED, v2(PAD, y), v2(full, 28.0));
    y -= 46.0;
    let wide = (full - (COLS - 1) as f32 * 12.0) / COLS as f32;
    for (i, p) in players.iter().enumerate() {
        let on = if host { mic::listed(*p, &list) } else { mic::is_allowed(p.PlayerId()) };
        let pid = p.PlayerId();
        let pos = v2(PAD + (i % COLS) as f32 * (wide + 12.0), y - (i / COLS) as f32 * 68.0);
        let label = format!("{}{}", common::people::name(*p), if common::net::is_host(*p) { " (Host)" } else { "" });
        let (_, t) = ui::button_at(card, &label, ui::TOP_LEFT, pos, v2(wide, 56.0), if on { ui::GREEN } else { ui::GREY }, 20.0, move || pressed(pid));
        if !on { t.set_color(ui::MUTED); }
    }
}
fn pressed(pid: u8) {
    if !now::am_host() { return; }
    let Some(p) = players().into_iter().find(|p| p.PlayerId() == pid) else { return };
    let on = mic::toggle(p);
    info!("[Halloween/Villa] radio mic: {} {}", common::people::name(p), match on { None => "has no account id", Some(true) => "may speak", Some(false) => "may no longer speak" });
    open();
}

fn label() -> String {
    match mic::mode() {
        1 => text("Radio Microphone (everyone)", "Radio Microphone (alle)"),
        2 => text("Radio Microphone (off)", "Radio Microphone (aus)"),
        _ => "Radio Microphone",
    }.to_string()
}
fn in_lobby() -> bool { LobbyBehaviour::Instance().alive() }

// The entry in the lobby menu, asked for once a second until it is there.
every_frame! { ENTRY @16; while { !S.registered.get() && now::lobby_screen().is_some() } {
    if engine::real_time() < S.next_try.get() { return; }
    S.next_try.set(engine::real_time() + 1.0);
    match guard(|| season::ff::menu_entry("halloween.radiomic", 62, in_lobby, label, open, ACCENT)) {
        Ok(true) => { S.registered.set(true); info!("[Halloween/Villa] radio mic entry added to the UTS lobby menu."); }
        Ok(false) => (),
        Err(e) => { S.registered.set(true); warning!("[Halloween/Villa] radio mic menu entry failed: {e}"); }
    }
} }
every_frame! { MENU; while { S.root.get().alive() } {
    if Input::GetKeyDown(KeyCode::Escape) || ShipStatus::Instance().alive() || !in_lobby() { close(); }
} }

patch! { CHAT = ChatController::M_SendChat, (this: ChatController); prefix @FIRST {
    match guard(|| command(this)) {
        Ok(true) => Skip,
        Ok(false) => Run,
        Err(e) => { error!("[Halloween/Villa] /mic: {e}"); Run }
    }
} }
/// True: the line was ours and does not go out.
fn command(chat: ChatController) -> bool {
    let Some(field) = chat.freeChatField().live() else { return false };
    let text = field.Text().to_string();
    let text = text.trim();
    if !text.to_ascii_lowercase().starts_with("/mic") || text.len() > 4 && text.as_bytes()[4] != b' ' { return false; }
    field.Clear();
    if let Some(q) = chat.quickChatMenu().live() { q.Clear(); }
    let Some(me) = now::me() else { return true };
    let say = |line: &str| chat.AddChat(me, line, true);
    if !now::am_host() {
        say("Radio Microphone: only the host can change who may speak.");
        return true;
    }
    let arg = text.get(5..).map_or("", str::trim);
    let players = players();
    if !arg.is_empty() {
        let wanted = arg.to_lowercase();
        let target = players.iter().find(|p| common::people::name(**p).to_lowercase() == wanted)
            .or_else(|| players.iter().find(|p| common::people::name(**p).to_lowercase().contains(&wanted)));
        let Some(&target) = target else {
            say(&format!("Radio Microphone: no player called \"{arg}\" here."));
            return true;
        };
        let name = common::people::name(target);
        match mic::toggle(target) {
            None => say(&format!("Radio Microphone: {name} has no account id.")),
            Some(on) => {
                say(&format!("Radio Microphone: {name} {}.", if on { "may speak now" } else { "may no longer speak" }));
                refresh_if_open();
            }
        }
        return true;
    }
    let list = mic::load();
    let names: Vec<String> = players.iter().filter(|p| mic::listed(**p, &list)).map(|p| common::people::name(*p)).collect();
    let mode = match mic::mode() { 1 => "everyone", 2 => "off", _ => "selected players" };
    say(&format!("Radio Microphone ({mode}): {}. Toggle someone with /mic <name>.", names.join(", ")));
    true
}
