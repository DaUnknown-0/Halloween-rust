//! The rules of the box: kept in the mod's .cfg file, sent by the host, edited in a window behind an entry of the lobby menu
//! (C# `TreatSettings` + `TreatMenu`, `CookieSettings` + `CookieMenu`).
use super::data::*;
use super::{fx, Treats};
use crate::ff;
use crate::prelude::*;
use common::ui;
use std::collections::BTreeMap;

const WIDE: f32 = 1580.0;
const HIGH: f32 = 1010.0;
const PAD: f32 = 34.0;
const BOTTOM_LEFT: ui::Anchor = [Vector2 { x: 0.0, y: 0.0 }; 3];

impl Treats {
    fn from_files(&self) -> Rules {
        let f = self.flavor.files();
        let sweet = self.flavor.sweet();
        let (kinds, effects) = (f.kinds_off.get(), f.effects_off.get());
        Rules {
            enabled: f.enabled.get(),
            count: f.count.get().clamp(1, 20) as u8,
            meetings: f.meetings.get().clamp(1, 3) as u8,
            range: f.range.get().clamp(0, 2) as u8,
            kinds: kinds_without(self.flavor.kind_names(), &words(&kinds)),
            effects: effects_without(sweet, &words(&effects)),
            poison: f.poison.get(),
            bag: f.bag.get(),
            trick: f.trick.get(),
            shock: f.shock.get(),
        }
    }
    pub(crate) fn load(&self) {
        let r = self.from_files();
        self.info(format!("rules from the config: {}", r.say(self.flavor.sweet())));
        self.with(|s| s.rules = Some(r));
    }
    fn save(&self) {
        let r = self.rules();
        let f = self.flavor.files();
        let sweet = self.flavor.sweet();
        f.enabled.set(r.enabled);
        f.count.set(r.count as i32);
        f.meetings.set(r.meetings as i32);
        f.range.set(r.range as i32);
        f.poison.set(r.poison);
        f.bag.set(r.bag);
        f.trick.set(r.trick);
        f.shock.set(r.shock);
        let names = self.flavor.kind_names();
        f.kinds_off.set((0..KINDS).filter(|k| r.kinds >> k & 1 == 0).map(|k| names[k]).collect::<Vec<_>>().join(","));
        f.effects_off.set((0..sweet.count()).filter(|i| r.effects >> i & 1 == 0).map(|i| sweet.config_name(Fx::ALL[i])).collect::<Vec<_>>().join(","));
    }
    fn can_edit(&self) -> bool { now::client().is_none() || now::free_play() || now::am_host() }
    pub(crate) fn changed(&'static self) {
        if !self.can_edit() { return; }
        let sweet = self.flavor.sweet();
        self.with(|s| if let Some(r) = &mut s.rules {
            if r.kinds == 0 { r.kinds = ALL_KINDS; }
            if r.effects == 0 { r.effects = sweet.all_effects(); }
        });
        self.save();
        self.broadcast();
    }
    pub(crate) fn broadcast(&self) {
        if !now::am_host() { return; }
        let r = self.rules();
        self.send(5, |w| {
            w.Write(r.enabled);
            w.Write_Byte(r.count);
            w.Write_Byte(r.meetings);
            w.Write_Byte(r.range);
            w.Write_UInt16(r.kinds);
            w.Write_UInt64(r.effects);
            w.Write(r.poison);
            w.Write(r.bag);
            w.Write(r.trick);
            w.Write(r.shock);
        });
    }
    pub(crate) fn apply_rules(&'static self, rules: Rules) {
        let rules = rules.clamped();
        let old = self.rules();
        self.with(|s| s.rules = Some(rules));
        if old != rules {
            self.info(format!("rules from the host: {}", rules.say(self.flavor.sweet())));
            refresh_if_open(self);
        }
    }
}

pub(crate) fn read_rules(r: MessageReader) -> Rules {
    Rules {
        enabled: r.ReadBoolean(), count: r.ReadByte(), meetings: r.ReadByte(), range: r.ReadByte(),
        kinds: r.ReadUInt16(), effects: r.ReadUInt64(), poison: r.ReadBoolean(),
        bag: r.ReadBoolean(), trick: r.ReadBoolean(), shock: r.ReadBoolean(),
    }
}

// ---------------------------------------------------------------------------------------------- the window

#[derive(Default)]
struct Window { root: Gc<GameObject>, fallback: Gc<GameObject>, registered: bool, next_try: f32, lobby_since: f32 }
static WINDOWS: MainCell<RefCell<BTreeMap<u8, Window>>> = MainCell::new(RefCell::new(BTreeMap::new()));
fn key(sweet: Sweet) -> u8 { match sweet { Sweet::Candy => 0, Sweet::Cookie => 1 } }
fn win<R>(t: &Treats, f: impl FnOnce(&mut Window) -> R) -> R { f(WINDOWS.borrow_mut().entry(key(t.flavor.sweet())).or_insert_with(|| Window { lobby_since: -1.0, ..Window::default() })) }
fn boxed(sweet: Sweet) -> Option<&'static Treats> { super::all().into_iter().find(|t| t.flavor.sweet() == sweet) }
fn name(t: &Treats) -> &'static str { match t.flavor.sweet() { Sweet::Candy => "Trick or Treat", Sweet::Cookie => "Christmas Cookies" } }

pub(crate) fn close(t: &Treats) {
    let root = win(t, |w| std::mem::take(&mut w.root));
    if let Some(g) = root.live() { UObject::Destroy(g); }
}
fn refresh_if_open(t: &'static Treats) { if win(t, |w| w.root.live().is_some()) { open_window(t); } }
pub(crate) fn toggle(t: &'static Treats) { if win(t, |w| w.root.live().is_some()) { close(t) } else { open_window(t) } }
pub(crate) fn open_window(t: &'static Treats) {
    if let Err(e) = guard(std::panic::AssertUnwindSafe(|| build(t))) {
        t.warn(format!("menu failed: {e}"));
        close(t);
    }
}
/// Change one rule, keep it, send it and draw the window again.
fn press(t: &'static Treats, f: impl FnOnce(&mut Rules)) {
    if !t.can_edit() { return; }
    let mut r = t.rules();
    f(&mut r);
    t.with(|s| s.rules = Some(r));
    t.changed();
    refresh_if_open(t);
}
fn say_of(t: &Treats, candy: (&'static str, &'static str), cookie: (&'static str, &'static str)) -> &'static str {
    let (de_text, en) = if t.flavor.sweet() == Sweet::Candy { candy } else { cookie };
    say(de_text, en)
}
fn icon(parent: GameObject, sprite: Sprite, a: ui::Anchor, pos: Vector2, size: f32) -> Image {
    let i = ui::image(parent, "Icon", sprite, Color::WHITE);
    ui::place(i.gameObject(), a, pos, v2(size, size));
    i.set_preserveAspect(true);
    i.set_raycastTarget(false);
    i
}
fn dim(c: (f32, f32, f32)) -> Color { Color::rgb(c.0 * 0.62, c.1 * 0.62, c.2 * 0.62) }

fn build(t: &'static Treats) {
    close(t);
    let sweet = t.flavor.sweet();
    let edit = t.can_edit();
    let r = t.rules();
    let root = ui::canvas(match sweet { Sweet::Candy => "TrickOrTreatMenu", Sweet::Cookie => "WinterCookiesMenu" }, 9500, true);
    win(t, |w| w.root = Gc::new(root));
    ui::backdrop(root, move || close(t));
    let card = ui::center_panel(root, v2(WIDE, HIGH));
    let mut y = ui::title_at(card, name(t), 16.0, 34.0, t.flavor.color());
    icon(card, fx::menu_icon(t), ui::TOP_RIGHT, v2(-70.0, -ui::FRAME_W - 6.0), 72.0);
    ui::close_button(card, move || close(t));
    ui::text(card, if edit { say("Host-Einstellungen: gespeichert und an alle Spieler geschickt.", "Host settings: saved and sent to every player.") }
        else { say("Nur lesen: der Host entscheidet.", "Read only: the host decides.") },
        18.0, if edit { ui::MUTED } else { ui::WARN }, v2(PAD + 560.0, -36.0), v2(700.0, 30.0));
    y -= 14.0;
    let mut x = PAD;
    let grey = |on: bool| if on { ui::on_color() } else { ui::GREY };
    ui::button_at(card, if r.enabled { say("An", "On") } else { say("Aus", "Off") }, ui::TOP_LEFT, v2(x, y), v2(170.0, 56.0), grey(r.enabled), 0.0, move || press(t, |r| r.enabled = !r.enabled));
    x += 200.0;
    stepper(card, &mut x, y, say_of(t, ("Süßigkeiten pro Meeting", "Candies per meeting"), ("Plätzchen pro Meeting", "Cookies per meeting")), &r.count.to_string(), edit,
        move || press(t, |r| r.count = r.count.saturating_sub(1).max(1)), move || press(t, |r| r.count = (r.count + 1).min(20)));
    let meetings = format!("{}{}", r.meetings, if r.meetings == 1 { say(" Meeting", " meeting") } else { say(" Meetings", " meetings") });
    stepper(card, &mut x, y, say("Rundeneffekte halten", "Round effects last"), &meetings, edit,
        move || press(t, |r| r.meetings = r.meetings.saturating_sub(1).max(1)), move || press(t, |r| r.meetings = (r.meetings + 1).min(3)));
    ui::text(card, say("Aufhebe-Reichweite", "Pickup range"), 18.0, ui::MUTED, v2(x, y + 2.0), v2(240.0, 24.0));
    let range = [say("Kurz", "Short"), say("Normal", "Normal"), say("Weit", "Long")][(r.range as usize).min(2)];
    ui::button_at(card, range, ui::TOP_LEFT, v2(x, y - 22.0), v2(200.0, 44.0), ui::on_color(), 0.0, move || press(t, |r| r.range = (r.range + 1) % 3));
    x += 230.0;
    ui::text(card, say_of(t, ("Tödliche Süßigkeit", "Deadly candy"), ("Tödliches Plätzchen", "Deadly cookie")), 18.0, ui::MUTED, v2(x, y + 2.0), v2(300.0, 24.0));
    let (poison, label) = ui::button_at(card, t.kind_name(POISON_KIND), ui::TOP_LEFT, v2(x, y - 22.0), v2(300.0, 44.0), if r.poison { Color::rgb(0.42, 0.22, 0.62) } else { ui::GREY }, 19.0,
        move || press(t, |r| r.poison = !r.poison));
    label.rectTransform().set_offsetMin(v2(46.0, 0.0));
    if !r.poison { label.set_color(ui::MUTED); }
    icon(poison, fx::kind_sprite(t, POISON_KIND), [v2(0.0, 0.5); 3], v2(6.0, 0.0), 40.0);
    y -= 82.0;
    x = PAD;
    let toggle_rule = |x: &mut f32, y: f32, text: &str, on: bool, flip: Box<dyn Fn()>| {
        let (_, label) = ui::button_at(card, text, ui::TOP_LEFT, v2(*x, y), v2(360.0, 48.0), grey(on), 19.0, move || flip());
        if !on { label.set_color(ui::MUTED); }
        *x += 380.0;
    };
    toggle_rule(&mut x, y, say_of(t, ("Süßigkeiten-Tüte (2)", "Candy bag (2)"), ("Plätzchendose (2)", "Cookie tin (2)")), r.bag, Box::new(move || press(t, |r| r.bag = !r.bag)));
    toggle_rule(&mut x, y, say_of(t, ("Trick Candy (Impostoren)", "Trick Candy (impostors)"), ("Trick Cookie (Impostoren)", "Trick Cookie (impostors)")), r.trick, Box::new(move || press(t, |r| r.trick = !r.trick)));
    toggle_rule(&mut x, y, say_of(t, ("Zuckerschock (3. Süßigkeit)", "Sugar Shock (3rd candy)"), ("Zuckerschock (3. Plätzchen)", "Sugar Shock (3rd cookie)")), r.shock, Box::new(move || press(t, |r| r.shock = !r.shock)));
    y -= 64.0;
    let kinds_on = r.kinds.count_ones();
    y = section(card, y, &format!("{}  ({kinds_on}/12)", say_of(t, ("Süßigkeiten", "Candies"), ("Plätzchen", "Cookies"))),
        move || press(t, |r| r.kinds = ALL_KINDS), move || press(t, |r| r.kinds = 1));
    let wide = (WIDE - 2.0 * PAD - 5.0 * 12.0) / 6.0;
    for k in 0..KINDS {
        let on = r.kinds >> k & 1 != 0;
        let pos = v2(PAD + (k % 6) as f32 * (wide + 12.0), y - (k / 6) as f32 * 62.0);
        let (b, label) = ui::button_at(card, t.kind_name(k as u8), ui::TOP_LEFT, pos, v2(wide, 52.0), grey(on), 19.0, move || press(t, |r| { let m = r.kinds ^ (1 << k); if m != 0 { r.kinds = m; } }));
        label.rectTransform().set_offsetMin(v2(52.0, 0.0));
        if !on { label.set_color(ui::MUTED); }
        let i = icon(b, fx::kind_sprite(t, k as u8), [v2(0.0, 0.5); 3], v2(8.0, 0.0), 44.0);
        if !on { i.set_color(Color::new(1.0, 1.0, 1.0, 0.45)); }
    }
    y -= 2.0 * 62.0 + 18.0;
    let effects_on = r.effects.count_ones();
    let note = if effects_on < kinds_on { say_of(t, ("  weniger Effekte als Sorten: manche werden doppelt vergeben", "  fewer effects than candies: some are handed out twice"), ("  weniger Effekte als Sorten: manche werden doppelt vergeben", "  fewer effects than cookies: some are handed out twice")) } else { "" };
    let all = sweet.all_effects();
    y = section(card, y, &format!("{}  ({effects_on}/{}){note}", say("Effekte", "Effects"), sweet.count()),
        move || press(t, move |r| r.effects = all), move || press(t, |r| r.effects = 1 << Fx::SugarRush as u64));
    // 43 effects of the candies fit in six rows, the 51 of the cookies need seven lower ones
    let (step, high) = match sweet { Sweet::Candy => (50.0, 42.0), Sweet::Cookie => (43.0, 36.0) };
    let wide = (WIDE - 2.0 * PAD - 7.0 * 12.0) / 8.0;
    for i in 0..sweet.count() {
        let what = Fx::ALL[i];
        let on = r.effects >> i & 1 != 0;
        let pos = v2(PAD + (i % 8) as f32 * (wide + 12.0), y - (i / 8) as f32 * step);
        let (_, label) = ui::button_at(card, what.name(sweet), ui::TOP_LEFT, pos, v2(wide, high), if on { dim(what.tint()) } else { ui::GREY }, 16.0,
            move || press(t, |r| { let m = r.effects ^ (1 << i); if m != 0 { r.effects = m; } }));
        if !on { label.set_color(ui::MUTED); }
    }
    y -= sweet.count().div_ceil(8) as f32 * step;
    ui::text(card, say("Grün: hilft, Rot: stört, Lila: seltsam. Welche Sorte was bewirkt, wird jede Runde neu gelost.", "Green: helps, red: hinders, purple: odd. The effect of each kind is drawn anew every round."),
        16.0, ui::MUTED, v2(PAD, y - 6.0), v2(WIDE - 2.0 * PAD, 26.0));
}
#[allow(clippy::too_many_arguments)]
fn stepper(card: GameObject, x: &mut f32, y: f32, label: &str, value: &str, edit: bool, minus: impl Fn() + 'static, plus: impl Fn() + 'static) {
    ui::text(card, label, 18.0, ui::MUTED, v2(*x, y + 2.0), v2(300.0, 24.0));
    let color = if edit { ui::TEAL } else { ui::GREY };
    ui::button_at(card, "-", ui::TOP_LEFT, v2(*x, y - 22.0), v2(50.0, 44.0), color, 30.0, minus);
    let boxed = ui::field(card, v2(*x + 58.0, y - 22.0), v2(146.0, 44.0));
    ui::label(boxed, value, 20.0, Color::WHITE, ui::FILL, Vector2::ZERO, Vector2::ZERO, TextAlignmentOptions::Center);
    ui::button_at(card, "+", ui::TOP_LEFT, v2(*x + 212.0, y - 22.0), v2(50.0, 44.0), color, 30.0, plus);
    *x += 310.0;
}
/// A bar with its title and the two buttons "all on", "all off". The new y.
fn section(card: GameObject, y: f32, title: &str, all_on: impl Fn() + 'static, all_off: impl Fn() + 'static) -> f32 {
    let bar = ui::field(card, v2(PAD, y), v2(WIDE - 2.0 * PAD - 340.0, 38.0));
    let l = ui::label(bar, title, 20.0, Color::WHITE, ui::FILL, Vector2::ZERO, v2(-24.0, 0.0), TextAlignmentOptions::Left);
    ui::fit(l, 12.0, 20.0);
    ui::button_at(card, say("Alle aus", "All off"), ui::TOP_RIGHT, v2(-PAD, y + 2.0), v2(150.0, 38.0), ui::GREY, 18.0, all_off);
    ui::button_at(card, say("Alle an", "All on"), ui::TOP_RIGHT, v2(-PAD - 162.0, y + 2.0), v2(150.0, 38.0), ui::on_color(), 18.0, all_on);
    y - 48.0
}

// ---------------------------------------------------------------------------------------------- the way in

fn label_of(sweet: Sweet) -> String {
    let Some(t) = boxed(sweet) else { return String::new() };
    format!("{}{}", name(t), if t.on() { say(" (an)", " (on)") } else { "" })
}
fn candy_label() -> String { label_of(Sweet::Candy) }
fn cookie_label() -> String { label_of(Sweet::Cookie) }
fn candy_open() { if let Some(t) = boxed(Sweet::Candy) { open_window(t) } }
fn cookie_open() { if let Some(t) = boxed(Sweet::Cookie) { open_window(t) } }
fn in_lobby() -> bool { LobbyBehaviour::Instance().alive() }

/// The entry in the lobby menu (a button of its own when Forgotten Fixes is not there), the Escape key and the resends.
pub(crate) fn tick(t: &'static Treats) {
    let real = engine::real_time();
    if now::am_host() {
        let (send_at, resend_at) = t.with(|s| (s.send_at, s.resend_at));
        if send_at > 0.0 && real >= send_at { t.with(|s| s.send_at = -1.0); t.broadcast(); }
        if real >= resend_at && in_lobby() { t.with(|s| s.resend_at = real + 20.0); t.broadcast(); }
    }
    let mut open = win(t, |w| w.root.live().is_some());
    if open && Input::GetKeyDown(KeyCode::Escape) { close(t); open = false; }
    let ship = ShipStatus::Instance().alive();
    if ship || !in_lobby() {
        let fallback = win(t, |w| { w.lobby_since = -1.0; w.fallback.live() });
        if let Some(f) = fallback { f.SetActive(false); }
        if open && ship { close(t); }
        return;
    }
    let (registered, fallback, since, next) = win(t, |w| { if w.lobby_since < 0.0 { w.lobby_since = real; } (w.registered, w.fallback.live(), w.lobby_since, w.next_try) });
    if !registered && real >= next {
        win(t, |w| w.next_try = real + 1.0);
        register(t);
    }
    let want = !win(t, |w| w.registered) && real - since > 3.0;
    let fallback = if want && fallback.is_none() { build_fallback(t) } else { fallback };
    if let Some(f) = fallback { if f.activeSelf() != want { f.SetActive(want); } }
}
fn register(t: &'static Treats) {
    let sweet = t.flavor.sweet();
    let (id, order, text, open): (&str, i32, fn() -> String, fn()) = match sweet {
        Sweet::Candy => ("halloween.trickortreat", 60, candy_label, candy_open),
        Sweet::Cookie => ("coldcase.cookies", 61, cookie_label, cookie_open),
    };
    match guard(std::panic::AssertUnwindSafe(|| ff::menu_entry(id, order, in_lobby, text, open, t.flavor.color()))) {
        Ok(true) => {
            let old = win(t, |w| { w.registered = true; std::mem::take(&mut w.fallback) });
            if let Some(f) = old.live() { UObject::Destroy(f); }
            t.info("menu entry added to the UTS lobby menu.");
        }
        Ok(false) => {}
        Err(e) => t.warn(format!("lobby menu entry failed: {e}")),
    }
}
fn build_fallback(t: &'static Treats) -> Option<GameObject> {
    let r = guard(std::panic::AssertUnwindSafe(|| {
        let go = ui::canvas(match t.flavor.sweet() { Sweet::Candy => "TrickOrTreatButton", Sweet::Cookie => "WinterCookiesButton" }, 9000, false);
        // without the lobby row of another mod the two boxes stand next to each other
        let x = ff::next_button_x().unwrap_or(if t.flavor.sweet() == Sweet::Cookie { 300.0 } else { 20.0 });
        let (b, label) = ui::button_at(go, name(t), BOTTOM_LEFT, v2(x, 20.0), v2(270.0, 58.0), t.flavor.color(), 22.0, move || toggle(t));
        label.rectTransform().set_offsetMin(v2(48.0, 0.0));
        icon(b, fx::menu_icon(t), [v2(0.0, 0.5); 3], v2(6.0, 0.0), 46.0);
        win(t, |w| w.fallback = Gc::new(go));
        go
    }));
    match r {
        Ok(g) => Some(g),
        Err(e) => { t.warn(format!("lobby button failed: {e}")); None }
    }
}
/// The host's rules go out again shortly after he or somebody else arrives.
pub(crate) fn joined(t: &'static Treats) {
    if now::am_host() {
        let r = t.from_files();
        let at = engine::real_time() + 1.0;
        t.with(|s| { s.rules = Some(r); s.send_at = at; });
    } else {
        let s = t.flavor.sweet();
        t.with(|st| st.rules = Some(Rules::new(s)));
    }
    close(t);
}
pub(crate) fn player_joined(t: &'static Treats) {
    if now::am_host() {
        let at = engine::real_time() + 2.0;
        t.with(|s| s.send_at = at);
    }
}
