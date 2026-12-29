//! The window of the omens and spook moments and its entry in the lobby menu (C# `OmensMenu`).
use crate::omens::{self as om, ALL, COUNT, FULL_MOON, HARVEST};
use crate::omens_fx as fx;
use crate::shared::*;
use common::ui::{self, TOP_LEFT, TOP_RIGHT};
use season::ff;
use std::panic::AssertUnwindSafe;

const ACCENT: Color = Color::rgb(0.55, 0.42, 0.82);
const WIDE: f32 = 1240.0;
const HIGH: f32 = 600.0;
const PAD: f32 = 34.0;

struct State { root: Held<GameObject>, fallback: Held<GameObject>, registered: Cell<bool>, next_try: Cell<f32>, lobby_since: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { root: Held::new(GameObject::NULL), fallback: Held::new(GameObject::NULL), registered: Cell::new(false), next_try: Cell::new(0.0), lobby_since: Cell::new(-1.0) });

fn open_now() -> bool { S.root.get().live().is_some() }
pub(crate) fn close() {
    if let Some(g) = S.root.get().live() { UObject::Destroy(g); }
    S.root.set(GameObject::NULL);
}
pub(crate) fn toggle() { if open_now() { close() } else { open() } }
pub(crate) fn refresh_if_open() { if open_now() { open() } }
pub(crate) fn open() {
    close();
    if let Err(e) = guard(AssertUnwindSafe(build)) {
        SEASON.warn(format!("[Halloween/Omens] menu failed: {e}"));
        close();
    }
}
fn press(f: impl FnOnce(&mut om::Rules)) {
    if !om::can_edit() { return; }
    om::change(f);
    refresh_if_open();
}
fn dim(c: Color) -> Color { Color::rgb(c.r * 0.6, c.g * 0.6, c.b * 0.6) }
fn section(card: GameObject, title: &str, y: f32, width: f32) {
    let bar = ui::field(card, v2(PAD, y), v2(width, 38.0));
    let l = ui::label(bar, title, 20.0, Color::WHITE, ui::FILL, Vector2::ZERO, v2(-24.0, 0.0), TextAlignmentOptions::Left);
    ui::fit(l, 12.0, 20.0);
}
fn build() {
    let edit = om::can_edit();
    let r = om::rules();
    let root = ui::canvas("OmensMenu", 9500, true);
    S.root.set(root);
    ui::backdrop(root, close);
    let card = ui::center_panel(root, v2(WIDE, HIGH));
    let mut y = ui::title_at(card, say("Omen", "Omens"), 16.0, 34.0, ACCENT);
    ui::close_button(card, close);
    ui::text(card, if edit { say("Host-Einstellungen: gespeichert und an alle Spieler geschickt.", "Host settings: saved and sent to every player.") }
        else { say("Nur lesen: der Host entscheidet.", "Read only: the host decides.") }, 18.0, if edit { ui::MUTED } else { ui::WARN }, v2(PAD + 400.0, -36.0), v2(700.0, 30.0));
    y -= 14.0;
    let grey = |on: bool| if on { ui::on_color() } else { ui::GREY };
    ui::button_at(card, if r.enabled { say("An", "On") } else { say("Aus", "Off") }, TOP_LEFT, v2(PAD, y), v2(170.0, 56.0), grey(r.enabled), 0.0, || press(|r| r.enabled = !r.enabled));
    ui::text(card, say("Zu Rundenbeginn zieht der Host ein Omen aus dem Topf. Alle bekommen eine Karte, die Regel gilt die ganze Runde.",
        "At the start of every round the host draws one omen from the pot. Everybody gets a card, the rule holds for the round."),
        18.0, ui::MUTED, v2(PAD + 200.0, y - 2.0), v2(WIDE - 2.0 * PAD - 200.0, 60.0));
    y -= 86.0;
    let n = (r.pot & ALL).count_ones();
    section(card, &format!("{}  ({n}/{COUNT})", say("Im Topf", "In the pot")), y, WIDE - 2.0 * PAD - 340.0);
    ui::button_at(card, say("Alle aus", "All off"), TOP_RIGHT, v2(-PAD, y + 2.0), v2(150.0, 38.0), ui::GREY, 18.0, || press(|r| r.pot = 1 << FULL_MOON));
    ui::button_at(card, say("Alle an", "All on"), TOP_RIGHT, v2(-PAD - 162.0, y + 2.0), v2(150.0, 38.0), ui::on_color(), 18.0, || press(|r| r.pot = ALL));
    y -= 48.0;
    let wide = (WIDE - 2.0 * PAD - 3.0 * 12.0) / 4.0;
    for i in 0..COUNT {
        let on = r.pot >> i & 1 != 0;
        let pos = v2(PAD + (i % 4) as f32 * (wide + 12.0), y - (i / 4) as f32 * 66.0);
        let (b, label) = ui::button_at(card, om::NAMES[i as usize], TOP_LEFT, pos, v2(wide, 56.0), if on { dim(om::TINTS[i as usize]) } else { ui::GREY }, 19.0,
            move || press(|r| { let m = r.pot ^ (1 << i); if m & ALL != 0 { r.pot = m; } }));
        label.rectTransform().set_offsetMin(v2(54.0, 0.0));
        if !on { label.set_color(ui::MUTED); }
        let img = ui::image(b, "Icon", fx::icon(i), if on { Color::WHITE } else { Color::new(1.0, 1.0, 1.0, 0.45) });
        ui::place(img.gameObject(), [v2(0.0, 0.5); 3], v2(8.0, 0.0), v2(46.0, 46.0));
        img.set_preserveAspect(true);
        img.set_raycastTarget(false);
    }
    y -= 2.0 * 66.0 + 6.0;
    let harvest_off = r.pot >> HARVEST & 1 != 0 && !ports::treats_on();
    ui::text(card, if harvest_off { say("Harvest kommt nur, wenn Trick or Treat an ist.", "Harvest only comes up while Trick or Treat is on.") }
        else { say("Thunderstorm: Blitze alle 40 bis 90 s, Regen auf dem Bild. Raven Omen: Raben über jeder Leiche nach 20 s.", "Thunderstorm: lightning every 40 to 90 s, rain on screen. Raven Omen: ravens over every body after 20 s.") },
        16.0, if harvest_off { ui::WARN } else { ui::MUTED }, v2(PAD, y), v2(WIDE - 2.0 * PAD, 26.0));
    y -= 50.0;
    section(card, say("Spukmomente", "Spook moments"), y, WIDE - 2.0 * PAD);
    y -= 44.0;
    ui::button_at(card, if r.spooks { say("An", "On") } else { say("Aus", "Off") }, TOP_LEFT, v2(PAD, y), v2(170.0, 56.0), grey(r.spooks), 0.0, || press(|r| r.spooks = !r.spooks));
    ui::text(card, say("Alle ein bis zwei Minuten passiert auf der Karte etwas Harmloses: ein Geist, Fledermäuse, eine Spinne, ein grinsender Kürbis. Um echte Mitternacht der Host-Uhr schlägt es für alle zwölf.",
        "Every one to two minutes something harmless happens on the map: a ghost, bats, a spider, a grinning pumpkin. At real midnight on the host's clock the clock strikes twelve for everybody."),
        18.0, ui::MUTED, v2(PAD + 200.0, y - 2.0), v2(WIDE - 2.0 * PAD - 200.0, 80.0));
}

fn label() -> String {
    let r = om::rules();
    let add = match (r.enabled, r.spooks) {
        (true, true) => say(" (an, Spuk)", " (on, spooks)"),
        (true, false) => say(" (an)", " (on)"),
        (false, true) => say(" (Spuk)", " (spooks)"),
        _ => "",
    };
    format!("{}{add}", say("Omen", "Omens"))
}
fn in_lobby() -> bool { now::lobby() }
fn register() {
    if let Ok(true) = guard(AssertUnwindSafe(|| ff::menu_entry("halloween.omens", 61, in_lobby, label, open, ACCENT))) {
        S.registered.set(true);
        if let Some(f) = S.fallback.get().live() { UObject::Destroy(f); }
        S.fallback.set(GameObject::NULL);
        SEASON.info("[Halloween/Omens] menu entry added to the UTS lobby menu.");
    }
}
/// Without the lobby menu of Forgotten Fixes a button of our own.
fn build_fallback() {
    let go = ui::canvas("OmensButton", 9000, false);
    let x = ff::next_button_x().unwrap_or(20.0) + 290.0;
    let (b, text) = ui::button_at(go, say("Omen", "Omens"), [v2(0.0, 0.0); 3], v2(x, 20.0), v2(200.0, 58.0), ACCENT, 22.0, toggle);
    text.rectTransform().set_offsetMin(v2(48.0, 0.0));
    let img = ui::image(b, "MenuIcon", fx::icon(FULL_MOON), Color::WHITE);
    ui::place(img.gameObject(), [v2(0.0, 0.5); 3], v2(6.0, 0.0), v2(46.0, 46.0));
    img.set_preserveAspect(true);
    img.set_raycastTarget(false);
    S.fallback.set(go);
}
/// Every frame while a client is there: Escape, the entry in the lobby menu, the button without one.
pub(crate) fn tick() {
    let mut open = open_now();
    if open && Input::GetKeyDown(KeyCode::Escape) { close(); open = false; }
    let ship = now::ship();
    if ship || !now::lobby() {
        S.lobby_since.set(-1.0);
        if let Some(f) = S.fallback.get().live() { if f.activeSelf() { f.SetActive(false); } }
        if open && ship { close(); }
        return;
    }
    let real = engine::real_time();
    if S.lobby_since.get() < 0.0 { S.lobby_since.set(real); }
    if !S.registered.get() && real >= S.next_try.get() {
        S.next_try.set(real + 1.0);
        register();
    }
    let want = !S.registered.get() && real - S.lobby_since.get() > 3.0;
    if want && S.fallback.get().live().is_none() { build_fallback(); }
    if let Some(f) = S.fallback.get().live() { if f.activeSelf() != want { f.SetActive(want); } }
}

il2::on_test! {
    // homenmenu: opens or closes the window
    "homenmenu" => |_| { toggle(); format!("open {} registered {}", open_now(), S.registered.get()) };
}
