//! Which map is played. The host presses a button beside those of the game: in the lobby in the map picker, in Freeplay in the list of maps. Under the
//! button lies the Skeld, on which our map is built, so the lobby has to show our name and our picture instead of the Skeld's.
use crate::map::Def;
use crate::maps::{self, Entry, BUILT_IN};
use crate::{art, foreign, peers};
use common::now;
use game::*;
use il2::prelude::*;
use std::rc::Rc;

/// Call id of its own: number of the map, 0 none; above `BUILT_IN` also its key, because the numbers of others may differ.
const CHOICE: u8 = 236;
struct State {
    now: Cell<usize>, picked: Cell<f32>, pending: RefCell<Option<String>>, warned: RefCell<String>, send: Cell<f32>,
    /// Pictures of ours that are shown somewhere, so that one is not replaced by itself.
    logos: RefCell<Vec<usize>>,
    /// Which map, the picture of the game, and the one of ours that took its place.
    last: (Cell<usize>, Held<Sprite>, Held<Sprite>),
    /// Places where the name of the Skeld was a picture.
    names: RefCell<Vec<Gc<SpriteRenderer>>>, scan: Cell<(usize, f32)>, slow: Cell<f32>,
    picker: Held<GameOptionsMapPicker>, pane: Held<LobbyViewSettingsPane>, buttons: RefCell<Vec<Gc<PassiveButton>>>,
}
static S: MainCell<State> = MainCell::new(State {
    now: Cell::new(0), picked: Cell::new(-100.0), pending: RefCell::new(None), warned: RefCell::new(String::new()), send: Cell::new(5.0), logos: RefCell::new(Vec::new()), last: (Cell::new(0), Held::new(Sprite::NULL), Held::new(Sprite::NULL)), names: RefCell::new(Vec::new()),
    scan: Cell::new((usize::MAX, 0.0)), slow: Cell::new(0.0), picker: Held::new(GameOptionsMapPicker::NULL), pane: Held::new(LobbyViewSettingsPane::NULL), buttons: RefCell::new(Vec::new()),
});

pub fn entry() -> Option<Rc<Entry>> { maps::at(S.now.get()) }
pub fn key() -> Option<&'static str> { entry().map(|e| e.key) }
/// The chosen map, read and corrected. None: a map of the game, or the file is broken.
pub fn selected() -> Option<Rc<Def>> { if S.now.get() == 0 { None } else { maps::def(S.now.get()) } }
/// What the lobby calls it.
pub fn name() -> Option<String> { selected().map(|d| d.name.clone()).or_else(|| entry().and_then(|e| e.of?.title(e.key))).or_else(|| entry().map(|e| e.label.into())) }
/// Is the map under it still the Skeld?
pub fn on_skeld() -> bool { guard(|| GameOptionsManager::Instance().CurrentGameOptions().MapId() == MapNames::Skeld.0 as u8).unwrap_or(true) }

pub(crate) fn start() { if crate::lead::here() { common::rpc::register_legacy(CHOICE, receive); } }
/// In the DLL of a guest: Atlas says what the host chose. A map of somebody else is none for us.
pub(crate) fn told(key: &str) {
    if maps::number(key) > 0 { crate::live::fetch(key); }
    S.now.set(maps::number(key));
    S.slow.set(0.0);
}
/// The round begins: maps that others may have changed since are read again.
pub(crate) fn fresh() { if S.now.get() > BUILT_IN { maps::forget(); } }
/// A map was added. Has the host been waiting for it?
pub(crate) fn arrived(key: &str) {
    if !now::ship() && S.pending.borrow().as_ref().is_some_and(|p| p.eq_ignore_ascii_case(key)) { *S.pending.borrow_mut() = None; set(maps::number(key), false); }
    peers::again();
}
/// By number, 0 for the maps of the game.
pub fn set(n: usize, tell_all: bool) {
    let n = if n > maps::count() { 0 } else { n };
    let changed = S.now.replace(n) != n;
    if changed { info!("[Atlas/Select] map -> {}", key().unwrap_or("vanilla")); }
    if n > 0 { S.picked.set(engine::time()); }
    if changed { for g in common::atlas::guests::all() { g.chosen(key().unwrap_or_default()); } }
    if tell_all { tell(); }
    if changed { if let Err(e) = guard(refresh) { warning!("[Atlas/Select] lobby refresh: {e}"); } }
}
fn tell() {
    if !now::am_host() || now::free_play() { return; }
    let n = S.now.get();
    common::rpc::send_raw(CHOICE, -1, |w| { w.Write_Byte(n as u8); if n > BUILT_IN { w.Write_String(key().unwrap_or_default()); } });
}
fn receive(r: MessageReader, from: PlayerControl) {
    if !common::net::is_host(from) { return; }
    let mut n = r.ReadByte() as usize;
    *S.pending.borrow_mut() = None;
    if n > BUILT_IN {
        let key = if r.BytesRemaining() > 0 { r.ReadString().to_string() } else { String::new() };
        n = maps::number(&key);
        if n == 0 && !key.is_empty() {
            if *S.warned.borrow() != key { warning!("[Atlas/Select] host chose map '{key}', which is not installed here - staying on the Skeld"); *S.warned.borrow_mut() = key.clone(); }
            *S.pending.borrow_mut() = Some(key);
        }
    }
    set(n, false);
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); when { crate::lead::here() } postfix {
    if !now::am_host() { set(0, false); }
    S.warned.borrow_mut().clear();
    *S.pending.borrow_mut() = None;
    S.send.set(1.0);
} }
patch! { SOMEBODY = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, client: ClientData); when { crate::lead::here() } postfix { S.send.set(1.0); } }
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); when { crate::lead::here() } prefix @HIGH { tell(); Run } }

// ---------------------------------------------------------------------------------------------- the lobby shows our map

fn logo(width: f32) -> Sprite {
    let Some((e, b)) = entry().and_then(|e| e.button.map(|b| (e.clone(), b))) else { return Sprite::NULL };
    let s = art::button(&e, b, width);
    if s.alive() && !ours(s) { S.logos.borrow_mut().push(s.0 as usize); }
    s
}
fn ours(s: Sprite) -> bool { S.logos.borrow().contains(&(s.0 as usize)) }
/// Puts our picture where the name or the picture of the Skeld is.
fn dress(r: SpriteRenderer) {
    let Some(s) = r.live().and_then(|r| r.sprite().live()).filter(|s| !ours(*s)) else { return };
    // the same picture again: the game puts it back in every frame
    let known = S.last.0.get() == S.now.get() && S.last.1.get().same(s) && S.last.2.get().alive();
    let mine = if known { S.last.2.get() } else { logo(s.bounds().extents.x * 2.0) };
    if !mine.alive() { return; }
    r.set_sprite(mine);
    if !known { S.last.0.set(S.now.get()); S.last.1.set(s); S.last.2.set(mine); }
}
fn undress(g: GameStartManager) { g.UpdateMapImage(MapNames(GameOptionsManager::Instance().CurrentGameOptions().MapId() as i32)); }
patch! { BANNER = GameStartManager::M_Update, (this: GameStartManager); when { crate::lead::here() } while { S.now.get() > 0 } postfix { dress(this.MapImage()) } }
fn refresh() {
    let Some(g) = now::lobby_screen() else { return };
    S.slow.set(0.0);
    if S.now.get() > 0 { dress(g.MapImage()); } else { undress(g); }
    let pane = UObject::find::<LobbyViewSettingsPane>(false);
    if pane.alive() && pane.isActiveAndEnabled() { pane.RefreshTab(); }
}
patch! { TAB = LobbyViewSettingsPane::M_DrawNormalTab, (this: LobbyViewSettingsPane); when { crate::lead::here() } postfix { S.pane.set(this); if S.now.get() > 0 { rename(this); } } }
fn rename(pane: LobbyViewSettingsPane) {
    let (skeld, ours) = (crate::names::text(StringNames::MapNameSkeld), name().unwrap_or_default());
    if skeld.is_empty() || *skeld == *ours { return; }
    for t in pane.all_in_children::<TextMeshPro>(true).iter().filter(|t| t.alive()) { let s = t.text().to_string(); if s.contains(&*skeld) { t.set_text(s.replace(&*skeld, &ours)); } }
}
every_frame! { LOBBY @4; while { now::lobby() } {
    let t = engine::time();
    if !crate::lead::here() {
        if t >= S.slow.get() { S.slow.set(t + 0.5); if let Err(e) = guard(|| ahead(t)) { warning!("[Atlas/Preload] {e}"); } }
        return;
    }
    if S.now.get() > 0 {
        S.names.borrow_mut().retain(|r| r.alive());
        for r in S.names.borrow().iter() { dress(**r); }
    }
    if t < S.slow.get() { return; }
    S.slow.set(t + 0.5);
    if now::am_host() {
        S.send.set(S.send.get() - 0.5);
        if S.send.get() <= 0.0 { S.send.set(5.0); tell(); }
        if S.now.get() > 0 && t - S.picked.get() > 2.0 && !on_skeld() { info!("[Atlas/Select] lobby map is no longer the Skeld - Atlas map choice cleared."); set(0, true); }
    }
    if let Err(e) = guard(looks) { warning!("[Atlas/Select] lobby visuals: {e}"); S.slow.set(t + 5.0); }
    if let Err(e) = guard(|| ahead(t)) { warning!("[Atlas/Preload] {e}"); }
} }
fn looks() {
    let g = now::lobby_screen();
    if S.now.get() == 0 { if let Some(g) = g.filter(|g| g.MapImage().live().and_then(|b| b.sprite().live()).is_some_and(ours)) { undress(g); } return; }
    let picker = S.picker.get().live();
    let picking = picker.filter(|p| p.isActiveAndEnabled());
    let viewing = S.pane.get().live().filter(|p| p.isActiveAndEnabled());
    if let Some(p) = picking {
        dress(p.MapName());
        if let Some(b) = p.selectedButton().live().filter(|b| b.Button().alive() && !b.name().to_string().starts_with("Atlas_")) { b.Button().SelectButton(false); }
        mark(S.now.get());
    }
    if let Some(p) = viewing { rename(p); }
    let state = S.now.get() * 4 + picking.is_some() as usize + viewing.is_some() as usize * 2;
    let t = engine::time();
    if S.scan.get().0 == state && t < S.scan.get().1 { return; }
    S.scan.set((state, t + 5.0));
    let Some(g) = g else { return };
    let Some(skeld) = g.AllMapIcons().iter().find(|m| !m.is_null() && m.Name() == MapNames::Skeld).map(|m| m.NameImage()).filter(|s| s.alive()) else { return };
    let roots = [Some(g.gameObject()), g.LobbyInfoPane().live().map(|p| p.gameObject()), picker.map(|p| p.gameObject())];
    for r in roots.into_iter().flatten().flat_map(|o| o.all_in_children::<SpriteRenderer>(true).iter().collect::<Vec<_>>()) {
        if r.alive() && r.sprite().same(skeld) { if !S.names.borrow().iter().any(|n| n.same(r)) { S.names.borrow_mut().push(Gc::new(r)); } dress(r); }
    }
}

// ---------------------------------------------------------------------------------------------- buttons

const OURS: &str = "Atlas_";
// From left to right, two in a row, below those of the game.
patch! { FREEPLAY = FreeplayPopover::M_Show, (this: FreeplayPopover); when { crate::lead::here() } prefix @LOW { if let Err(e) = guard(|| freeplay(this)) { error!("[Atlas/Select] freeplay buttons failed: {e}"); } Run } }
patch! { FREEPLAY_PRESS = FreeplayPopover::M_OnMapButtonPressed, (this: FreeplayPopover, button: FreeplayPopoverButton); when { crate::lead::here() } prefix {
    set(if button.alive() { button.name().to_string().strip_prefix(OURS).map_or(0, maps::number) } else { 0 }, false);
    Run
} }
/// Different values, small ones first; what lies closer than a finger counts as one.
fn steps(v: impl Iterator<Item = f32>) -> Vec<f32> { let mut l: Vec<f32> = Vec::new(); for x in v { if !l.iter().any(|y| (x - y).abs() < 0.05) { l.push(x); } } l.sort_by(f32::total_cmp); l }
fn freeplay(p: FreeplayPopover) {
    let all: Vec<FreeplayPopoverButton> = p.all_in_children::<FreeplayPopoverButton>(true).iter().filter(|b| b.alive()).collect();
    if all.is_empty() || all.iter().any(|b| b.name().to_string().starts_with(OURS)) { return; }
    let at: Vec<Vector3> = all.iter().map(|b| b.transform().localPosition()).collect();
    let skeld = all.iter().rev().copied().find(|b| b.map() == MapNames::Skeld).unwrap_or(all[0]);
    let (cols, rows) = (steps(at.iter().map(|p| p.x)), steps(at.iter().map(|p| p.y)));
    let (left, right) = (cols[0], cols[cols.len() - 1]);
    let row = if rows.len() > 1 { rows[1] - rows[0] } else { 0.8 };
    let maps = maps::all();
    let mut list: Vec<FreeplayPopoverButton> = p.buttons().iter().collect();
    for (i, e) in maps.iter().enumerate() {
        let b = instantiate(skeld, skeld.transform().parent());
        b.set_name(format!("{OURS}{}", e.key));
        let x = if cols.len() < 2 { left + (i as f32 - 1.0) * 2.6 } else if i % 2 == 1 { right } else if i + 1 == maps.len() { (left + right) / 2.0 } else { left };
        b.transform().set_localPosition(v3(x, rows[0] - row * (i / 2 + 1) as f32, skeld.transform().localPosition().z));
        if !face(b.gameObject(), e) { letters(b.gameObject(), e.label, p.gameObject()); }
        b.set_OnPressEvent(skeld.OnPressEvent());
        list.push(b);
    }
    p.set_buttons(Arr::refs(&list));
    info!("[Atlas/Select] freeplay: {} map buttons added ({} in the menu)", maps.len(), list.len());
}
/// Our picture instead of the frame and the name on it.
fn face(o: GameObject, e: &Entry) -> bool {
    let (Some(file), Some(logo)) = (e.button, o.get::<SpriteRenderer>().live()) else { return false };
    let mut width = 0f32;
    for r in o.all_in_children::<SpriteRenderer>(true).iter().filter(|r| r.alive() && !r.same(logo) && r.sprite().alive()) {
        let w = if r.drawMode() != SpriteDrawMode::Simple { r.size().x } else { r.sprite().bounds().extents.x * 2.0 };
        width = width.max(w * r.transform().localScale().x.abs());
        r.set_enabled(false);
    }
    if width <= 0.01 && logo.sprite().alive() { width = logo.sprite().bounds().extents.x * 2.2; }
    let s = art::button(e, file, width);
    if !s.alive() { return false; }
    logo.set_sprite(s);
    logo.set_color(Color::WHITE);
    true
}
/// For a map without a picture of its own.
fn letters(o: GameObject, text: &str, font_of: GameObject) {
    for r in o.all_in_children::<SpriteRenderer>(true).iter() { let c = r.color(); r.set_color(Color::new(c.r * 0.09, c.g * 0.2, c.b * 0.12, c.a)); }
    for t in o.all_in_children::<TextMeshPro>(true).iter() { t.gameObject().SetActive(false); }
    let go = crate::place::child(o, "Atlas_Label", o.layer());
    go.transform().set_localPosition(v3(0.0, 0.0, -1.0));
    let t = go.add::<TextMeshPro>();
    if let Some(f) = font_of.get_in_children::<TextMeshPro>(true).live() { t.set_font(f.font()); t.set_fontSharedMaterial(f.fontSharedMaterial()); }
    t.set_text(text);
    t.set_fontSize(3.2);
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_color(Color::WHITE);
    t.set_enableWordWrapping(false);
    t.set_fontStyle(FontStyles::Bold);
    if let Some(r) = o.get_in_children::<SpriteRenderer>(true).live() { t.set_sortingLayerID(r.sortingLayerID()); t.set_sortingOrder(r.sortingOrder() + 5); }
}

/// The map picker of the lobby with our buttons in it. `vanilla` and `maps`: button and what it stands for.
pub struct Picker { pub picker: GameOptionsMapPicker, pub vanilla: Vec<(PassiveButton, MapNames)>, pub maps: Vec<(PassiveButton, &'static str, &'static str)> }
static LOOKERS: MainCell<RefCell<Vec<fn(&Picker)>>> = MainCell::new(RefCell::new(Vec::new()));
/// Called whenever the picker was filled.
pub fn on_picker(f: fn(&Picker)) { LOOKERS.borrow_mut().push(f) }
patch! { PICKER = GameOptionsMapPicker::M_Initialize, (this: GameOptionsMapPicker, layer: i32); when { crate::lead::here() } postfix { if let Err(e) = guard(|| picker(this)) { error!("[Atlas/Select] lobby buttons failed: {e}"); } } }
fn head(p: GameOptionsMapPicker) {
    if let Some(b) = p.selectedButton().live().and_then(|b| b.Button().live()) { b.SelectButton(false); }
    dress(p.MapName());
}
fn mark(n: usize) { for (i, b) in S.buttons.borrow().iter().enumerate() { if b.alive() { b.SelectButton(i + 1 == n); } } }
fn picker(p: GameOptionsMapPicker) {
    let mut all: Vec<MapSelectButton> = p.all_in_children::<MapSelectButton>(true).iter().filter(|b| b.alive()).collect();
    if all.is_empty() || all.iter().any(|b| b.name().to_string().starts_with(OURS)) { return; }
    let icons: Vec<MapIconByName> = p.AllMapIcons().iter().filter(|m| !m.is_null()).collect();
    let Some(skeld) = icons.iter().copied().find(|m| m.Name() == MapNames::Skeld) else { warning!("[Atlas/Select] lobby picker: no Skeld entry"); return };
    let x = |b: &MapSelectButton| b.transform().localPosition().x;
    all.sort_by(|a, b| x(a).total_cmp(&x(b)));
    let (first, last) = (all[0], all[all.len() - 1]);
    for b in &all { if let Some(b) = b.Button().live() { UnityEvent(b.OnClick().0).AddListener(unity_action(|| { set(0, true); mark(0); })); } }
    let step = if all.len() > 1 { (x(&last) - x(&first)) / (all.len() - 1) as f32 } else { 1.0 };
    let vanilla = all.iter().filter_map(|b| { let s = b.MapIcon().live()?.sprite(); Some((b.Button(), icons.iter().find(|m| m.MapIcon().alive() && m.MapIcon().same(s))?.Name())) }).collect();
    let mut maps = Vec::new();
    for (i, e) in maps::all().iter().enumerate() {
        let b = instantiate(first, first.transform().parent());
        b.set_name(format!("{OURS}{}", e.key));
        b.transform().set_localPosition(last.transform().localPosition() + v3(step * (i + 1) as f32, 0.0, 0.0));
        if let (Some(r), Some(file)) = (b.MapIcon().live().filter(|r| r.sprite().alive()), e.icon) { let s = art::button(e, file, r.sprite().bounds().extents.x * 2.0); if s.alive() { r.set_sprite(s); } }
        all.push(b);
        let Some(press) = b.Button().live() else { continue };
        press.set_OnClick(Button_ButtonClickedEvent::new());
        let (picker, skeld) = (Gc::new(p), Gc::new(skeld));
        UnityEvent(press.OnClick().0).AddListener(unity_action(move || {
            if let Err(e) = guard(|| picker.SelectMap_MapIconByName(skeld.get())) { error!("[Atlas/Select] select skeld failed: {e}"); }
            set(i + 1, true);
            mark(i + 1);
            head(picker.get());
        }));
        maps.push((press, e.key, e.label));
    }
    *S.buttons.borrow_mut() = maps.iter().map(|m| Gc::new(m.0)).collect();
    if let Err(e) = guard(|| fit(p, &all, step)) { warning!("[Atlas/Select] lobby picker fit: {e}"); }
    S.picker.set(p);
    let told = Picker { picker: p, vanilla, maps };
    for f in LOOKERS.borrow().clone() { if let Err(e) = guard(|| f(&told)) { warning!("[Atlas/Select] map hints: {e}"); } }
    mark(S.now.get());
    if S.now.get() > 0 { head(p); }
}
/// How many columns, rows and what scale: `n` buttons `step` apart where only `room` is free.
fn grid(n: usize, step: f32, room: f32) -> Option<(usize, usize, f32)> {
    let need = (n - 1) as f32 * step;
    if room >= need { return None; }
    let (mut rows, mut s) = (1, room / need);
    if s < 0.8 {
        let most = 2.max((room / (step * 0.8)).floor() as i32 + 1) as usize;
        rows = n.div_ceil(most);
        let per = n.div_ceil(rows);
        s = if per > 1 { room / ((per - 1) as f32 * step) } else { 1.0 }.min(1.0).min(1.6 / rows as f32);
    }
    Some((n.div_ceil(rows), rows, s.clamp(0.4, 1.0)))
}
fn fit(p: GameOptionsMapPicker, all: &[MapSelectButton], step: f32) -> Option<()> {
    if all.len() < 2 || step <= 0.0 { return None; }
    let from = all[0].transform().localPosition();
    let b = p.ButtonClickMask().live()?.bounds();
    let right = all[0].transform().parent().InverseTransformPoint(b.center + b.extents).x;
    let (cols, rows, s) = grid(all.len(), step, right - from.x - step * 0.5)?;
    for (i, b) in all.iter().enumerate() {
        let t = b.transform();
        t.set_localPosition(v3(from.x + (i % cols) as f32 * step * s, from.y + ((rows - 1) as f32 / 2.0 - (i / cols) as f32) * step * s, t.localPosition().z));
        t.set_localScale(t.localScale() * s);
    }
    info!("[Atlas/Select] lobby picker: fitted into {rows} row(s) of up to {cols}, scale {s:.2}");
    Some(())
}

// ---------------------------------------------------------------------------------------------- pictures ahead of the round

/// Two seconds after the choice the pictures of the map are unpacked on other threads and handed to the graphics card one by one, so the round
/// starts without a halt. Another choice throws them away.
struct Ahead { of: Cell<Option<(usize, i32)>>, since: Cell<f32>, begun: Cell<bool>, left: RefCell<std::collections::VecDeque<String>>, next: Cell<f32>, from: Cell<(f32, usize)> }
static A: MainCell<Ahead> = MainCell::new(Ahead { of: Cell::new(None), since: Cell::new(0.0), begun: Cell::new(false), left: RefCell::new(std::collections::VecDeque::new()), next: Cell::new(0.0), from: Cell::new((0.0, 0)) });
fn ahead(t: f32) {
    // the Amberhive is another map with two floors
    let of = (S.now.get(), crate::options::amberhive_floors());
    if A.of.get() != Some(of) { if A.of.replace(Some(of)).is_some_and(|o| o.1 != of.1) { maps::forget(); } A.since.set(t); A.begun.set(false); A.left.borrow_mut().clear(); }
    if t - A.since.get() < 2.0 { return; }
    let d = selected();
    foreign::preload(d.as_deref());
    if A.begun.replace(true) { return; }
    let Some(d) = d else { return art::release() };
    art::release_others(&d.prefix);
    let mut l: Vec<String> = Vec::new();
    let mut add = |n: String| if !l.contains(&n) { l.push(n) };
    d.floor.iter().for_each(|f| add(art::floor_name(&d, f.index)));
    d.props.iter().for_each(|p| add(art::props_name(&d, p.cut.atlas)));
    d.blocks.iter().for_each(|b| add(art::consoles_name(&d, b.1.cut.atlas)));
    d.scroll.iter().filter(|s| art::exists(&s.file)).for_each(|s| add(s.file.clone()));
    A.from.set((t, l.len()));
    *A.left.borrow_mut() = l.into();
    LOAD.wake();
}
every_frame! { LOAD @16; while { now::lobby() } {
    let mut l = A.left.borrow_mut();
    if l.is_empty() { return; }
    il2::frame::stay();
    let packed = l.iter().take(2).map(|n| art::prepare(n)).collect::<Vec<_>>()[0];
    if !art::prepared(&l[0]) || (!packed && engine::time() < A.next.get()) { return; }
    let name = l.pop_front().unwrap_or_default();
    let done = l.is_empty();
    drop(l);
    art::picture(&name);
    A.next.set(engine::time() + 0.25);
    if done { let (t, n) = A.from.get(); info!("[Atlas/Preload] {}: {n} texture(s) ready after {:.1} s", key().unwrap_or("-"), engine::time() - t); }
} }
/// Is there anything left to load?
pub fn loaded() -> bool { A.begun.get() && A.left.borrow().is_empty() }
/// A correction arrived.
pub(crate) fn corrected() { maps::forget(); A.of.set(None); peers::again(); }

il2::on_test! {
    // `do tormods atlas_map museum`: chooses the map in the lobby, anything unknown one of the game
    "atlas_map" => |a| { set(maps::number(a.first().copied().unwrap_or("")), true); key().unwrap_or("vanilla").to_string() };
    // which one is chosen, which one stands, and what keeps the host from starting
    "atlas_now" => |_| format!("chosen {}, stands {}", key().unwrap_or("vanilla"), common::atlas::key().unwrap_or("none"));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_row_of_buttons() {
        assert_eq!(grid(6, 1.0, 5.0), None);
        let (cols, rows, s) = grid(6, 1.0, 4.5).unwrap();
        assert_eq!((cols, rows), (6, 1)); assert!((s - 0.9).abs() < 1e-6);
        let (cols, rows, s) = grid(12, 1.0, 5.0).unwrap();
        assert_eq!((cols, rows), (6, 2)); assert!((s - 0.8).abs() < 1e-6);
        assert_eq!(steps([1.0, -1.0, 1.02, 3.0].into_iter()), [-1.0, 1.0, 3.0]);
    }
}
