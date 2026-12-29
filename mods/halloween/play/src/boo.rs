//! Boo!, the tag of the lobby (C# `BooTag`, `BooUse`): ghosts turn the others with the Use button, the last one left wears a crown.
//! The host decides; the pictures are the fallbacks of C# `LobbyArt` or those of the packages.
use crate::lobby;
use crate::shared::*;
use common::ui::{self, FILL};
use hw_base::ports;
use hw_base::LOBBY;
use season::art::{cut, whole};
use season::uc;
use std::collections::{BTreeMap, BTreeSet};
use tor::Helpers;

const STATE: u8 = 10;
const TOUCH: u8 = 11;
const GHOST_HAT: &str = "Halloween Angel Ghost";
const WHITE_HAT_COLOR: i32 = 7;
const TOUCH_RANGE: f32 = 1.0;
const HOST_RANGE: f32 = 1.7;
/// Phases: nothing, running, over (the crown stays).
const IDLE: u8 = 0;
const RUNNING: u8 = 1;
const OVER: u8 = 2;

struct Pop { go: Held<GameObject>, text: Held<TextMeshPro>, player: u8, start: f32 }
struct State {
    phase: Cell<u8>, ghosts: RefCell<BTreeSet<u8>>, crowned: RefCell<BTreeSet<u8>>, players: RefCell<BTreeSet<u8>>,
    ends_at: Cell<f32>, send_at: Cell<f32>, dressed: RefCell<BTreeSet<u8>>, next_look: Cell<f32>,
    crowns: RefCell<BTreeMap<u8, Held<GameObject>>>, pops: RefCell<Vec<Pop>>,
    hud: (Held<GameObject>, Held<TextMeshProUGUI>), banner: RefCell<String>, banner_until: Cell<f32>,
    owned: Cell<bool>, current: Cell<u8>, hooked: Cell<usize>, width: Cell<f32>, cooldown: Cell<f32>,
    /// Tests only: the host is the first ghost.
    force_me: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    phase: Cell::new(IDLE), ghosts: RefCell::new(BTreeSet::new()), crowned: RefCell::new(BTreeSet::new()), players: RefCell::new(BTreeSet::new()),
    ends_at: Cell::new(0.0), send_at: Cell::new(-1.0), dressed: RefCell::new(BTreeSet::new()), next_look: Cell::new(0.0),
    crowns: RefCell::new(BTreeMap::new()), pops: RefCell::new(Vec::new()),
    hud: (Held::new(GameObject::NULL), Held::new(TextMeshProUGUI::NULL)), banner: RefCell::new(String::new()), banner_until: Cell::new(0.0),
    owned: Cell::new(false), current: Cell::new(u8::MAX), hooked: Cell::new(0), width: Cell::new(-1.0), cooldown: Cell::new(0.0), force_me: Cell::new(false),
});

pub(crate) fn running() -> bool { S.phase.get() == RUNNING }
fn seconds_left() -> i32 { ((S.ends_at.get() - engine::real_time()).ceil() as i32).max(0) }
fn ghost(player: u8) -> bool { S.ghosts.borrow().contains(&player) }
/// What makes the window of the lobby build itself anew.
pub(crate) fn signature() -> String {
    format!("{}/{}/{}/{}", S.phase.get(), if running() { seconds_left() } else { -1 }, S.ghosts.borrow().len(), S.crowned.borrow().len())
}
fn present() -> Vec<PlayerControl> { now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).collect() }
fn with_mod() -> Vec<u8> { present().into_iter().map(|p| p.PlayerId()).filter(|id| lobby::has_mod(*id)).collect() }
fn names(ids: &BTreeSet<u8>) -> String { ids.iter().map(|id| lobby::name_of(*id)).collect::<Vec<_>>().join(", ") }

pub(crate) fn start() {
    LOBBY.on(STATE, |_, r, from| {
        let (phase, seconds) = (r.ReadByte(), r.ReadByte() as f32);
        let n = r.ReadByte();
        let ghosts: BTreeSet<u8> = (0..n).map(|_| r.ReadByte()).collect();
        let m = r.ReadByte();
        let crowned: BTreeSet<u8> = (0..m).map(|_| r.ReadByte()).collect();
        if !common::net::require_host(from, "Boo.State") || !lobby::in_lobby() { return; }
        let before = S.ghosts.borrow().clone();
        S.phase.set(phase);
        S.ends_at.set(engine::real_time() + seconds);
        *S.ghosts.borrow_mut() = ghosts;
        *S.crowned.borrow_mut() = crowned;
        applied(&before);
    });
    LOBBY.on(TOUCH, |_, r, from| { let target = r.ReadByte(); if now::am_host() && from.alive() { host_touch(from.PlayerId(), target) } });
}

// ---- the host's

pub(crate) fn can_start() -> Result<(), &'static str> {
    if !lobby::can_edit() { return Err(say("Nur der Host startet Boo!.", "Only the host starts Boo!.")); }
    if !lobby::in_lobby() { return Err(say("Nur in der Lobby.", "Only in the lobby.")); }
    if running() { return Err(say("Läuft schon.", "Already running.")); }
    if with_mod().len() < 2 { return Err(say("Braucht mindestens 2 Spieler mit Unknown's Halloween.", "Needs at least 2 players with Unknown's Halloween.")); }
    Ok(())
}
pub(crate) fn host_start() -> Result<(), &'static str> {
    can_start()?;
    let list = with_mod();
    let first = match now::me().filter(|_| S.force_me.get()) {
        Some(me) => me.PlayerId(),
        None => uc::choose(&list).ok_or("nobody")?,
    };
    *S.players.borrow_mut() = list.iter().copied().collect();
    *S.ghosts.borrow_mut() = BTreeSet::from([first]);
    S.crowned.borrow_mut().clear();
    S.phase.set(RUNNING);
    S.ends_at.set(engine::real_time() + lobby::boo_seconds() as f32);
    SEASON.info(format!("[Halloween/Lobby] Boo! started: {} players, first ghost {first} ({}), {} s", list.len(), lobby::name_of(first), lobby::boo_seconds()));
    send_state();
    applied(&BTreeSet::new());
    Ok(())
}
pub(crate) fn host_stop(why: &str) {
    if !lobby::can_edit() || S.phase.get() == IDLE && S.crowned.borrow().is_empty() { return; }
    SEASON.info(format!("[Halloween/Lobby] Boo! stopped ({why})"));
    S.phase.set(IDLE);
    S.ghosts.borrow_mut().clear();
    S.crowned.borrow_mut().clear();
    S.players.borrow_mut().clear();
    send_state();
    applied(&BTreeSet::new());
}
fn humans() -> Vec<u8> {
    let here: BTreeSet<u8> = present().into_iter().map(|p| p.PlayerId()).collect();
    S.players.borrow().iter().copied().filter(|id| here.contains(id) && !ghost(*id)).collect()
}
fn host_touch(by: u8, target: u8) {
    if !running() || !ghost(by) || ghost(target) || !S.players.borrow().contains(&target) { return; }
    let (Some(g), Some(t)) = (now::player(by), now::player(target)) else { return };
    let far = (g.GetTruePosition() - t.GetTruePosition()).magnitude();
    if far > HOST_RANGE { SEASON.info(format!("[Halloween/Lobby] Boo! touch {by} -> {target} refused ({far:.2} away)")); return; }
    let before = S.ghosts.borrow().clone();
    S.ghosts.borrow_mut().insert(target);
    let left = humans().len();
    SEASON.info(format!("[Halloween/Lobby] Boo! {} got {} ({left} left)", lobby::name_of(by), lobby::name_of(target)));
    if left <= 1 { finish("one left"); }
    send_state();
    applied(&before);
}
fn finish(why: &str) {
    let winners: BTreeSet<u8> = humans().into_iter().collect();
    S.phase.set(OVER);
    SEASON.info(format!("[Halloween/Lobby] Boo! over ({why}): crown for {}", names(&winners)));
    *S.crowned.borrow_mut() = winners;
    S.ghosts.borrow_mut().clear();
}
pub(crate) fn host_drop_leavers() {
    if S.phase.get() == IDLE { return; }
    let here: BTreeSet<u8> = present().into_iter().map(|p| p.PlayerId()).collect();
    S.players.borrow_mut().retain(|id| here.contains(id));
    S.ghosts.borrow_mut().retain(|id| here.contains(id));
    S.crowned.borrow_mut().retain(|id| here.contains(id));
    if running() {
        let left = humans();
        if S.ghosts.borrow().is_empty() && left.len() >= 2 {
            if let Some(g) = uc::choose(&left) {
                S.ghosts.borrow_mut().insert(g);
                SEASON.info(format!("[Halloween/Lobby] Boo! the ghost left, new ghost {g}"));
            }
        } else if left.len() <= 1 {
            finish("players left");
        }
    }
    send_state();
    let ghosts = S.ghosts.borrow().clone();
    applied(&ghosts);
}
pub(crate) fn send_state_soon() { if S.phase.get() != IDLE { S.send_at.set(engine::real_time() + 2.5); } }
fn send_state() {
    S.send_at.set(-1.0);
    let (phase, seconds) = (S.phase.get(), seconds_left().clamp(0, 255) as u8);
    let ghosts: Vec<u8> = S.ghosts.borrow().iter().copied().collect();
    let crowned: Vec<u8> = S.crowned.borrow().iter().copied().collect();
    LOBBY.send(STATE, |w| {
        w.Write_Byte(phase);
        w.Write_Byte(seconds);
        w.Write_Byte(ghosts.len() as u8);
        for id in &ghosts { w.Write_Byte(*id); }
        w.Write_Byte(crowned.len() as u8);
        for id in &crowned { w.Write_Byte(*id); }
    });
}

// ---- everybody's

fn applied(before: &BTreeSet<u8>) {
    if running() && !before.is_empty() {
        let new: Vec<u8> = S.ghosts.borrow().iter().copied().filter(|id| !before.contains(id)).collect();
        for id in new { pop(id); }
    }
    S.next_look.set(0.0);
    lobby::refresh();
    if S.phase.get() == OVER && !S.crowned.borrow().is_empty() {
        let line = format!("{}{}", say("Boo! ist vorbei. Krone für ", "Boo! is over. Crown for "), names(&S.crowned.borrow()));
        banner(line, 6.0);
    }
    if S.phase.get() == IDLE { banner(String::new(), 0.0); }
}
fn banner(text: String, seconds: f32) {
    *S.banner.borrow_mut() = text;
    S.banner_until.set(if seconds > 0.0 { engine::real_time() + seconds } else { 0.0 });
}
pub(crate) fn reset(why: &str) {
    if S.phase.get() != IDLE || !S.crowned.borrow().is_empty() || !S.dressed.borrow().is_empty() { SEASON.info(format!("[Halloween/Lobby] Boo! reset ({why})")); }
    S.phase.set(IDLE);
    S.ghosts.borrow_mut().clear();
    S.crowned.borrow_mut().clear();
    S.players.borrow_mut().clear();
    S.send_at.set(-1.0);
    restore_all();
    for (_, go) in S.crowns.take() { destroy(&go); }
    for p in S.pops.take() { destroy(&p.go); }
    destroy(&S.hud.0);
    S.hud.0.set(GameObject::NULL);
    S.hud.1.set(TextMeshProUGUI::NULL);
    S.banner_until.set(0.0);
    release();
}
fn destroy(go: &Held<GameObject>) { if let Some(go) = go.get().live() { UObject::Destroy(go); } }

/// Once per frame while we are in a lobby.
pub(crate) fn tick() {
    let t = engine::real_time();
    if now::am_host() && running() {
        if t >= S.ends_at.get() {
            finish("time up");
            send_state();
            applied(&BTreeSet::new());
        } else if S.send_at.get() > 0.0 && t >= S.send_at.get() {
            send_state();
        }
    }
    if t >= S.next_look.get() { S.next_look.set(t + 0.25); looks(); }
    crowns();
    pops();
    hud();
    button();
}
fn worn(p: PlayerControl, hat: &str) -> bool {
    p.cosmetics().live().and_then(|c| c.hat().live()).and_then(|h| h.Hat().live()).is_some_and(|d| d.ProdId().is(hat))
}
fn looks() {
    if !running() && S.dressed.borrow().is_empty() { return; }
    let hat = if ports::hats_ready() { uc::hat_id(GHOST_HAT) } else { String::new() };
    for p in present() {
        let (id, Some(d)) = (p.PlayerId(), now::data(p)) else { continue };
        if running() && ghost(id) {
            let o = d.DefaultOutfit();
            let dressed = S.dressed.borrow().contains(&id);
            if !hat.is_empty() {
                if !worn(p, &hat) || !dressed { SEASON.step("Halloween/Boo look", || Helpers::setLook(p, d.PlayerName(), o.ColorId(), hat.as_str(), "", o.SkinId(), o.PetId(), true)); }
            } else if !dressed {
                SEASON.step("Halloween/Boo look", || Helpers::setLook(p, d.PlayerName(), WHITE_HAT_COLOR, o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), true));
            }
            S.dressed.borrow_mut().insert(id);
        } else if S.dressed.borrow_mut().remove(&id) {
            restore(p);
        }
    }
    let gone: Vec<u8> = S.dressed.borrow().iter().copied().filter(|id| now::player(*id).is_none()).collect();
    for id in gone { S.dressed.borrow_mut().remove(&id); }
}
fn restore(p: PlayerControl) {
    let Some(d) = now::data(p) else { return };
    let o = d.DefaultOutfit();
    SEASON.step("Halloween/Boo look", || Helpers::setLook(p, d.PlayerName(), o.ColorId(), o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), true));
}
fn restore_all() {
    for id in S.dressed.take() { if let Some(p) = now::player(id) { restore(p); } }
}
fn crowns() {
    if S.crowned.borrow().is_empty() && S.crowns.borrow().is_empty() { return; }
    let crowned = S.crowned.borrow().clone();
    let mut list = S.crowns.take();
    list.retain(|id, go| {
        let keep = crowned.contains(id) && go.get().live().is_some();
        if !keep { destroy(go); }
        keep
    });
    for id in crowned {
        let Some(p) = now::player(id) else { continue };
        let go = list.get(&id).and_then(|g| g.get().live()).unwrap_or_else(|| {
            let go = GameObject::named("BooCrown");
            go.set_layer(11);
            UObject::DontDestroyOnLoad(go);
            go.add::<SpriteRenderer>().set_sprite(picture("boo_crown.png", 64, 0.34, draw_crown));
            list.insert(id, Held::new(go));
            go
        });
        let at = p.transform().position();
        let bob = (engine::time() * 3.0 + id as f32).sin() * 0.025;
        go.transform().set_position(v3(at.x, at.y + 0.80 + bob, at.z - 0.05));
        go.SetActive(p.Visible());
    }
    *S.crowns.borrow_mut() = list;
}
fn pop(player: u8) {
    if now::player(player).is_none() { return; }
    let go = GameObject::named("BooPop");
    go.set_layer(11);
    UObject::DontDestroyOnLoad(go);
    let Some(t) = season::hud::text("BooPopText") else { UObject::Destroy(go); return };
    t.gameObject().set_layer(11);
    t.transform().SetParent_Transform_Boolean(go.transform(), false);
    t.transform().set_localPosition(Vector3::ZERO);
    t.transform().set_localScale(Vector3::ONE);
    t.rectTransform().set_sizeDelta(v2(3.0, 0.4));
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_fontSize(3.2);
    t.set_fontStyle(FontStyles::Bold);
    t.set_sortingOrder(500);
    t.set_color(Color::new(0.85, 0.92, 1.0, 1.0));
    t.set_outlineColor(Color32 { r: 0, g: 0, b: 0, a: 255 });
    t.set_outlineWidth(0.22);
    t.set_text("BOO!");
    S.pops.borrow_mut().push(Pop { go: Held::new(go), text: Held::new(t), player, start: engine::time() });
    if let (Some(m), Some(hud)) = (SoundManager::instance().live(), now::hud()) { m.PlaySound(hud.TaskCompleteSound(), false, 0.6, AudioMixerGroup::NULL); }
}
fn pops() {
    if S.pops.borrow().is_empty() { return; }
    let mut list = S.pops.take();
    list.retain(|f| {
        let age = engine::time() - f.start;
        let (Some(go), Some(p)) = (f.go.get().live(), now::player(f.player)) else { destroy(&f.go); return false };
        if age > 1.3 { destroy(&f.go); return false; }
        let at = p.transform().position();
        go.transform().set_position(v3(at.x, at.y + 0.9 + age * 0.5, at.z - 0.1));
        let s = if age < 0.15 { 0.4 + 0.75 * age / 0.15 } else { 1.0 };
        go.transform().set_localScale(v3(s, s, 1.0));
        if let Some(t) = f.text.get().live() { t.set_alpha((1.6 - age * 1.4).clamp(0.0, 1.0)); }
        true
    });
    *S.pops.borrow_mut() = list;
}
fn hud() {
    let (root, label) = (&S.hud.0, &S.hud.1);
    let show = running() || S.banner_until.get() > engine::real_time() && !S.banner.borrow().is_empty();
    if !show {
        if root.get().live().is_some() {
            destroy(root);
            root.set(GameObject::NULL);
            label.set(TextMeshProUGUI::NULL);
        }
        return;
    }
    let label = if root.get().live().is_some() {
        label.get()
    } else {
        let canvas = ui::canvas("BooHud", 8900, false);
        let panel = ui::panel(canvas, v2(820.0, 92.0), v2(0.5, 1.0), v2(0.5, 1.0), v2(0.0, -118.0));
        let t = ui::label(panel, "", 26.0, Color::WHITE, FILL, Vector2::ZERO, v2(-30.0, -10.0), TextAlignmentOptions::Center);
        t.set_fontStyle(FontStyles::Bold);
        root.set(canvas);
        label.set(t);
        t
    };
    let line = if running() {
        let me = now::me().is_some_and(|m| ghost(m.PlayerId()));
        let host = now::am_host();
        let left = present().into_iter().map(|p| p.PlayerId()).filter(|id| !ghost(*id) && (!host || S.players.borrow().contains(id))).count();
        let seconds = seconds_left();
        let role = if me {
            say("<color=#A8C4FF>Du bist ein Geist: erschrecke die anderen!</color>", "<color=#A8C4FF>You are a ghost: BOO! the others.</color>")
        } else {
            say("<color=#FFB45A>Lauf vor den Geistern weg!</color>", "<color=#FFB45A>Run from the ghosts!</color>")
        };
        let count = if de() { format!("noch {left}") } else { format!("{left} left") };
        format!("Boo!  {}:{:02}   {count}\n{role}", seconds / 60, seconds % 60)
    } else {
        S.banner.borrow().clone()
    };
    ui::set_text(label, &line);
}
pub(crate) fn status_line() -> String {
    if running() {
        let (s, g) = (seconds_left(), S.ghosts.borrow().len());
        return if de() { format!("Läuft: noch {s} s, {g} Geist(er).") } else { format!("Running: {s} s left, {g} ghost(s).") };
    }
    if S.phase.get() == OVER && !S.crowned.borrow().is_empty() { return format!("{}{}", say("Krone für ", "Crown for "), names(&S.crowned.borrow())); }
    say("Läuft nicht.", "Not running.").to_string()
}

// ---- the Use button as "BOO!"

/// Whom a BOO! would reach from here.
fn target() -> Option<PlayerControl> {
    if !running() { return None; }
    let me = now::me().filter(|m| ghost(m.PlayerId()))?;
    let host = now::am_host();
    let at = me.GetTruePosition();
    let mut best: Option<(PlayerControl, f32)> = None;
    for p in present() {
        let id = p.PlayerId();
        if p.same(me) || ghost(id) || host && !S.players.borrow().contains(&id) { continue; }
        let d = (at - p.GetTruePosition()).magnitude();
        if d < best.map_or(TOUCH_RANGE, |b| b.1) { best = Some((p, d)); }
    }
    best.map(|b| b.0)
}
fn click() {
    if !S.owned.get() || engine::real_time() < S.cooldown.get() { return; }
    let (Some(me), Some(t)) = (now::me(), now::player(S.current.get())) else { return };
    S.cooldown.set(engine::real_time() + 0.4);
    let id = t.PlayerId();
    if now::am_host() {
        host_touch(me.PlayerId(), id);
    } else if let Some(c) = now::client() {
        LOBBY.send_to(c.HostId(), TOUCH, |w| w.Write_Byte(id));
    }
}
/// TreatUse.KeyboardFree: E only when nobody types and no window of the game is open.
fn keyboard_free() -> bool {
    !(now::hud().is_some_and(|h| h.Chat().live().is_some_and(|c| c.IsOpenOrOpening()))
        || MapBehaviour::Instance().live().is_some_and(|m| m.IsOpen())
        || Minigame::Instance().alive())
}
fn button() {
    if !running() && !S.owned.get() { return; }
    let hud = now::hud();
    let found = hud.and_then(|h| h.UseButton().live()).and_then(|b| {
        let me = now::me()?;
        if !me.CanMove() || Minigame::Instance().alive() || !b.currentTarget().is_null() || ports::carving_open() { return None; }
        target().map(|t| (b, t))
    });
    let (Some(hud), Some((b, t))) = (hud, found) else { release(); return };
    if S.hooked.replace(b.0 as usize) != b.0 as usize {
        if let Some(k) = b.get::<PassiveButton>().live() { k.OnClick().AddListener(unity_action(click)); }
    }
    // the Use button on, the pet button off
    if let Some(u) = hud.UseButton().live() { if !u.gameObject().activeSelf() { u.gameObject().SetActive(true); } }
    if let Some(p) = hud.PetButton().live() { if p.gameObject().activeSelf() { p.gameObject().SetActive(false); } }
    let g = b.graphic();
    if S.width.get() < 0.0 && g.alive() && g.sprite().alive() { S.width.set(g.sprite().bounds().extents.x * 2.0); }
    b.SetEnabled();
    S.owned.set(true);
    S.current.set(t.PlayerId());
    paint(b);
    if Input::GetKeyDown(KeyCode::E) && keyboard_free() { click(); }
}
fn paint(b: UseButton) {
    let g = b.graphic();
    if g.alive() {
        let width = if S.width.get() > 0.0 { S.width.get() } else { 1.0 };
        let icon = picture("boo_button.png", 256, width * 0.95, draw_boo);
        if icon.alive() { g.set_sprite(icon); }
    }
    if let Some(l) = b.buttonLabelText().live() { if !l.text().is("BOO!") { l.set_text("BOO!"); } }
}
fn release() {
    S.current.set(u8::MAX);
    if !S.owned.replace(false) { return; }
    if let Some(b) = now::hud().and_then(|h| h.UseButton().live()) { b.SetTarget(IUsable::NULL); }
}
patch! { LATE = HudManager::M_Update, (this: HudManager); while { S.owned.get() } postfix @LAST {
    if let Some(b) = this.UseButton().live() {
        if !b.currentTarget().is_null() { S.owned.set(false); S.current.set(u8::MAX); return; }
        paint(b);
    }
} }

// ---- the pictures (C# `LobbyArt`): the file of the packages, else drawn here; `x`, `y` from the upper left corner, 0 to 1

fn picture(file: &str, size: i32, width: f32, draw: fn(f32, f32) -> Color) -> Sprite {
    let packed = SEASON.texture(&format!("hw2026.lobby.{file}")).live();
    let key = format!("lobby:{file}:{width:.3}:{}", packed.is_some());
    SEASON.made(&key, || {
        let t = packed.unwrap_or_else(|| ui::paint_colors(size, size, |x, y| draw(x / size as f32, y / size as f32)));
        Some(cut(t, whole(t), v2(0.5, 0.5), t.width() as f32 / width))
    })
}
fn edge(d: f32, soft: f32) -> f32 { (0.5 - d / soft).clamp(0.0, 1.0) }
fn draw_boo(x: f32, y: f32) -> Color {
    let px = 1.0 / 256.0;
    let hem = 0.80 + 0.04 * (x * std::f32::consts::PI * 8.0).sin();
    let d = if y < 0.45 { (x - 0.5).hypot(y - 0.45) - 0.32 } else { ((x - 0.5).abs() - (0.32 + (y - 0.45) * 0.12)).max(y - hem) };
    let a = edge(d, px * 2.0);
    if a <= 0.0 { return Color::CLEAR; }
    let dark = Color::new(0.12, 0.12, 0.18, 1.0);
    let mut c = Color::new(0.96, 0.97, 1.0, 1.0);
    let eye = |at: f32| (x - at).hypot(y - 0.42) - 0.05 < 0.0;
    let mouth = ((x - 0.5) / 0.07).hypot((y - 0.58) / 0.09) - 1.0 < 0.0;
    if d > -px * 7.0 || eye(0.40) || eye(0.60) || mouth { c = dark; }
    c.alpha(a)
}
fn draw_crown(x: f32, y: f32) -> Color {
    let px = 1.0 / 64.0;
    let band = ((x - 0.5).abs() - 0.40).max((y - 0.74).abs() - 0.12);
    let mut peaks = 1.0f32;
    for i in 0..3 {
        let t = (y - 0.18) / (0.66 - 0.18);
        if !(0.0..=1.0).contains(&t) { continue; }
        peaks = peaks.min((x - (0.20 + i as f32 * 0.30)).abs() - 0.14 * t);
    }
    let d = band.min(peaks);
    let a = edge(d, px * 1.5);
    if a <= 0.0 { return Color::CLEAR; }
    let mut c = Color::new(1.0, 0.82, 0.20, 1.0);
    if y > 0.70 && y < 0.78 && (x - 0.5).abs() < 0.06 { c = Color::new(0.86, 0.18, 0.24, 1.0); }
    if d > -px * 3.0 { c = Color::new(0.40, 0.24, 0.04, 1.0); }
    c.alpha(a)
}

il2::on_test! {
    // boo: state; boo start [me] | stop | touch <ghost> <target> | click
    "boo" => |a| {
        let byte = |i: usize| a.get(i).and_then(|x| x.parse::<u8>().ok()).unwrap_or(u8::MAX);
        let mut said = String::new();
        match a.first() {
            Some(x) if *x == "start" => {
                S.force_me.set(a.get(1).is_some_and(|x| *x == "me"));
                said = format!("start {:?}; ", host_start());
            }
            Some(x) if *x == "stop" => host_stop("test"),
            Some(x) if *x == "touch" => host_touch(byte(1), byte(2)),
            Some(x) if *x == "click" => click(),
            _ => {}
        }
        format!("{said}phase {} left {} s ghosts {:?} crowned {:?} dressed {:?} button {} target {:?}", S.phase.get(), seconds_left(), S.ghosts.borrow(), S.crowned.borrow(), S.dressed.borrow(), S.owned.get(), target().map(|p| p.PlayerId()))
    };
}
