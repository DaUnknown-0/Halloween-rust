//! The open grave of the graveyard (C# HollowmereWorld.Grave): after the first meeting with a dead player it is taken. A headstone
//! with the name, for some a laptop or their pet. Also the two task fixes of the manor that live there in C#: no asteroids without
//! a console, and the boiler pressure takes one pass.
use crate::sound::{self, Noise};
use atlas_base::uses::Spot;
use atlas_base::{art, props, uses};
use atlas_base::prelude::*;
use std::rc::Rc;

/// SHA-256 of the account ids and friend codes C# knows for the two.
const OWNERS: [&str; 2] = [
    "d10f0e308524211c45d93ec3300efca28e35488ea35598196c67b1ababb7fc19",
    "cf2eab42fba217e7af4237f7a3bcd35402f2790602e07d92c6344096701480c6",
];
const FRIENDS: [&str; 2] = [
    "6000e7a041af292fa9c437cf6d85c0c0d813f67d354b55298fe25f5cb9c8a124",
    "646c6a52f202d55d7d40ebd1c2f998647e45116f73281b9b6669952243df6bc2",
];
const NAME_AT: Vector2 = v2(0.495, 0.665);
const MOUND_AT: Vector2 = v2(0.5, 0.36);
/// Middle and size of the screen inside the picture of the laptop.
const SCREEN: (Vector2, Vector2) = (v2(0.495, 0.69), v2(0.74, 0.49));
const COLS: usize = 40;
const ROWS: usize = 26;
const PET_REACH: f32 = 1.3;
const PET_JOY: f32 = 1.8;

struct Matrix { tex: Gc<Texture2D>, px: Vec<u8>, head: Vec<f32>, speed: Vec<f32>, next: f32, noise: Noise }
struct Pet { go: Gc<GameObject>, base: Vector3, scale: Vector3 }
struct Heart { go: Gc<GameObject>, born: f32, dx: f32 }
struct Grave {
    r: Gc<SpriteRenderer>, shown: Cell<bool>, saw_meeting: Cell<bool>, calm_since: Cell<f32>, next_look: Cell<f32>,
    friend: RefCell<Option<(Gc<Sprite>, Gc<Material>)>>, matrix: RefCell<Option<Matrix>>, pet: RefCell<Option<Pet>>, hearts: RefCell<Vec<Heart>>, joy: Cell<f32>, spot: RefCell<Option<Spot>>,
}
struct State { grave: RefCell<Option<Rc<Grave>>>, trimmed: Cell<bool>, next_valve: Cell<f32>, heart: Held<Sprite> }
static S: MainCell<State> = MainCell::new(State { grave: RefCell::new(None), trimmed: Cell::new(false), next_valve: Cell::new(0.0), heart: Held::new(Sprite::NULL) });
fn grave() -> Option<Rc<Grave>> { S.grave.borrow().clone() }

pub fn build() {
    gone();
    S.trimmed.set(false);
    trim_tasks();
    let Some((_, r, _)) = props::of_kind("offenes_grab").into_iter().next() else { return };
    *S.grave.borrow_mut() = Some(Rc::new(Grave { r: Gc::new(r), shown: Cell::new(false), saw_meeting: Cell::new(false), calm_since: Cell::new(-1.0), next_look: Cell::new(0.0),
        friend: RefCell::new(None), matrix: RefCell::new(None), pet: RefCell::new(None), hearts: RefCell::new(Vec::new()), joy: Cell::new(-1.0), spot: RefCell::new(None) }));
}
pub fn gone() {
    let grave = S.grave.borrow_mut().take();
    if let Some(s) = grave.as_ref().and_then(|g| g.spot.borrow_mut().take()) { s.remove(); }
}

pub fn tick() {
    if !S.trimmed.get() { trim_tasks(); }
    let now = engine::time();
    if now >= S.next_valve.get() {
        S.next_valve.set(now + 0.5);
        one_pass_valve();
    }
    let Some(g) = grave().filter(|g| g.r.alive()) else { return };
    if g.shown.get() { return animate(&g, now); }
    remember_pet(&g, now);
    if MeetingHud::Instance().alive() || ExileController::Instance().alive() {
        g.saw_meeting.set(true);
        g.calm_since.set(-1.0);
        return;
    }
    if !g.saw_meeting.get() { return; }
    if g.calm_since.get() < 0.0 { g.calm_since.set(now); return; }
    if now - g.calm_since.get() < 1.0 { return; }
    g.saw_meeting.set(false);
    let first = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| d.IsDead() && !d.Disconnected())).min_by_key(|p| p.PlayerId());
    if let Some(p) = first {
        if let Err(e) = guard(|| show(&g, p, matches(p, &OWNERS))) { warning!("[Halloween/Villa] grave egg failed: {e}"); }
    }
}

// ---------------------------------------------------------------------------------------------- tasks

/// Tasks without a console in the manor are taken out of the lists of the ship.
fn trim_tasks() {
    let Some(ship) = ShipStatus::Instance().live() else { return };
    S.trimmed.set(true);
    let large = crate::map::variant().0;
    let out = |t: NormalPlayerTask| t.alive() && (t.TaskType() == TaskTypes::ClearAsteroids || large && t.TaskType() == TaskTypes::AlignEngineOutput);
    let mut removed = 0;
    let mut keep = |a: Arr<NormalPlayerTask>| -> Option<Arr<NormalPlayerTask>> {
        if a.is_null() { return None; }
        let kept: Vec<NormalPlayerTask> = a.iter().filter(|t| !out(*t)).collect();
        if kept.len() == a.len() { return None; }
        removed += a.len() - kept.len();
        Some(Arr::refs(&kept))
    };
    if let Some(a) = keep(ship.CommonTasks()) { ship.set_CommonTasks(a); }
    if let Some(a) = keep(ship.ShortTasks()) { ship.set_ShortTasks(a); }
    if let Some(a) = keep(ship.LongTasks()) { ship.set_LongTasks(a); }
    if removed > 0 { info!("[Halloween/Villa] removed {removed} task(s) without console (Clear Asteroids, large: Align Engine Output)"); }
}
fn one_pass_valve() {
    if let Some(ship) = ShipStatus::Instance().live() {
        for list in [ship.CommonTasks(), ship.ShortTasks(), ship.LongTasks()] {
            if list.is_null() { continue; }
            for t in list.iter() { if t.alive() && t.TaskType() == TaskTypes::ResetBreakers && t.MaxStep() > 1 { t.set_MaxStep(1); } }
        }
    }
    let Some(me) = now::me() else { return };
    let mine = me.myTasks();
    if mine.is_null() { return; }
    for t in mine.iter() {
        if !t.alive() || t.TaskType() != TaskTypes::ResetBreakers { continue; }
        let Some(n) = t.cast::<NormalPlayerTask>().some() else { continue };
        if n.IsComplete() || n.taskStep() != 0 || n.MaxStep() <= 1 { continue; }
        n.set_MaxStep(1);
        n.set_ShowTaskStep(false);
        info!("[Halloween/Villa] boiler pressure: one pass instead of several");
    }
}

// ---------------------------------------------------------------------------------------------- the grave

fn matches(p: PlayerControl, hashes: &[&str]) -> bool {
    now::data(p).is_some_and(|d| [d.Puid().to_string(), d.FriendCode().to_string()].iter()
        .any(|id| !id.is_empty() && hashes.contains(&::kit::hex(&::kit::sha256(id.as_bytes())).as_str())))
}
/// The pet of the friend, as long as he lives: it may sit at his grave.
fn remember_pet(g: &Grave, now: f32) {
    if now < g.next_look.get() { return; }
    g.next_look.set(now + 2.0);
    let Some(p) = now::players().into_iter().find(|p| now::data(*p).is_some_and(|d| !d.IsDead()) && matches(*p, &FRIENDS)) else { return };
    let Some(r) = p.cosmetics().live().and_then(|c| c.currentPet().live()).and_then(|pet| pet.get_in_children::<SpriteRenderer>(false).live()) else { return };
    if r.sprite().alive() { *g.friend.borrow_mut() = Some((Gc::new(r.sprite()), Gc::new(r.sharedMaterial()))); }
}
fn child(parent: SpriteRenderer, name: &str, sprite: Sprite, at: Vector3, order: i32) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(parent.gameObject().layer());
    let t = go.transform();
    t.SetParent_Transform_Boolean(parent.transform(), false);
    t.set_localPosition(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r.set_sortingLayerID(parent.sortingLayerID());
    r.set_sortingOrder(parent.sortingOrder() + order);
    r
}
fn egg(name: &str, pivot: Vector2, ppu: f32) -> Sprite {
    let tex = crate::res::texture(&format!("hw2026.villa_egg.{name}"));
    if !tex.alive() { return Sprite::NULL; }
    let s = art::cut(tex, art::whole(tex), pivot, ppu);
    game::keep(s);
    s
}
fn show(g: &Grave, p: PlayerControl, owner: bool) {
    let r = g.r.get();
    let old = r.sprite();
    if !old.alive() { return; }
    let (rect, pix, ppu) = (old.rect(), old.pivot(), old.pixelsPerUnit());
    let pivot = v2(pix.x / rect.width, pix.y / rect.height);
    let filled = egg("egg_grave_filled.png", pivot, ppu);
    if !filled.alive() { return; }
    r.set_sprite(filled);
    g.shown.set(true);
    let at = |frac: Vector2, z: f32| v3((frac.x - pivot.x) * rect.width / ppu, (frac.y - pivot.y) * rect.height / ppu, z);
    let name = common::people::name(p);
    inscription(r, at(NAME_AT, -0.001), v2(rect.width * 0.29 / ppu, rect.height * if owner { 0.26 } else { 0.2 } / ppu),
        &if owner { format!("R.I.P.\n{name}\n<size=78%>still coding</size>") } else { format!("R.I.P.\n{name}") });
    if owner { laptop(g, r, at(MOUND_AT, -0.002)); }
    let friend = g.friend.borrow().as_ref().filter(|f| f.0.alive()).map(|f| (f.0.get(), f.1.get()));
    if let Some((sprite, material)) = friend.filter(|_| matches(p, &FRIENDS)) {
        let pet = child(r, "GravePet", sprite, at(v2(0.86, 0.74), -0.003), 3);
        let t = pet.transform();
        t.set_localScale(t.localScale() * 0.6);
        if material.alive() { pet.set_sharedMaterial(material); }
        let base = t.localPosition();
        *g.pet.borrow_mut() = Some(Pet { go: Gc::new(pet.gameObject()), base, scale: t.localScale() });
        let spot = uses::spot(r.transform().TransformPoint(base).xy(), PET_REACH, "PET", "task_villa_btn_pet.png", pet_pet);
        *g.spot.borrow_mut() = Some(spot);
    }
    info!("[Halloween/Villa] the open grave is taken now");
}
fn inscription(parent: SpriteRenderer, at: Vector3, size: Vector2, words: &str) {
    let go = GameObject::named("GraveInscription");
    go.set_layer(parent.gameObject().layer());
    let tr = go.transform();
    tr.SetParent_Transform_Boolean(parent.transform(), false);
    tr.set_localPosition(at);
    let t = go.add::<TextMeshPro>();
    let font = TMP_Settings::defaultFontAsset();
    if font.alive() { t.set_font(font); }
    t.set_fontStyle(FontStyles::Bold);
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_enableWordWrapping(false);
    t.set_enableAutoSizing(true);
    t.set_fontSizeMin(0.3);
    t.set_fontSizeMax(1.3);
    t.set_lineSpacing(-12.0);
    t.set_color(Color::new(22.0 / 255.0, 22.0 / 255.0, 28.0 / 255.0, 1.0));
    t.set_outlineWidth(0.12);
    t.set_outlineColor(Color32 { r: 215, g: 215, b: 222, a: 200 });
    t.rectTransform().set_sizeDelta(size);
    t.set_text(Str::new(words));
    if let Some(m) = go.get::<MeshRenderer>().live() {
        m.set_sortingLayerID(parent.sortingLayerID());
        m.set_sortingOrder(parent.sortingOrder() + 1);
    }
}
fn laptop(g: &Grave, parent: SpriteRenderer, at: Vector3) {
    let body = egg("egg_laptop.png", v2(0.5, 0.5), 1.0);
    if !body.alive() { return; }
    let (w, h) = (body.rect().width, body.rect().height);
    let lap = child(parent, "GraveLaptop", body, at, 2);
    lap.transform().set_localScale(v3(0.55 / w, 0.55 / w, 1.0));
    let tex = Texture2D::new_Int32_Int32_TextureFormat_Boolean(COLS as i32, ROWS as i32, TextureFormat::RGBA32, false);
    tex.set_filterMode(FilterMode::Point);
    tex.set_wrapMode(TextureWrapMode::Clamp);
    game::keep(tex);
    let mut noise = Noise::new(engine::frame_count() as u32);
    let head = (0..COLS).map(|_| noise.value() * ROWS as f32).collect();
    let speed = (0..COLS).map(|_| 0.35 + noise.value() * 0.75).collect();
    let mut m = Matrix { tex: Gc::new(tex), px: [0, 0, 0, 255].repeat(COLS * ROWS), head, speed, next: 0.0, noise };
    step(&mut m);
    let sprite = art::cut(tex, art::whole(tex), v2(0.5, 0.5), 1.0);
    game::keep(sprite);
    let screen = child(lap, "GraveLaptopScreen", sprite, v3((SCREEN.0.x - 0.5) * w, (SCREEN.0.y - 0.5) * h, -0.0005), 1);
    screen.transform().set_localScale(v3(SCREEN.1.x * w / COLS as f32, SCREEN.1.y * h / ROWS as f32, 1.0));
    *g.matrix.borrow_mut() = Some(m);
}
/// Green letters falling down the screen.
fn step(m: &mut Matrix) {
    for c in m.px.chunks_exact_mut(4) {
        c[0] = (c[0] as f32 * 0.82) as u8;
        c[1] = (c[1] as f32 * 0.86) as u8;
        c[2] = (c[2] as f32 * 0.82) as u8;
    }
    for x in 0..COLS {
        m.head[x] -= m.speed[x];
        if m.head[x] < -6.0 {
            m.head[x] = ROWS as f32 + m.noise.value() * 8.0;
            m.speed[x] = 0.35 + m.noise.value() * 0.75;
        }
        let y = m.head[x].round() as i32;
        if y < 0 || y >= ROWS as i32 { continue; }
        let y = y as usize;
        let bright = m.noise.value() < 0.85;
        m.px[(y * COLS + x) * 4..][..4].copy_from_slice(&if bright { [190, 255, 190, 255] } else { [0, 0, 0, 255] });
        if y + 1 < ROWS && m.noise.value() < 0.7 { m.px[((y + 1) * COLS + x) * 4..][..4].copy_from_slice(&[40, 220, 70, 255]); }
    }
    let tex = m.tex.get();
    tex.LoadRawTextureData(bytes(&m.px));
    tex.Apply_Boolean_Boolean(false, false);
}

/// The grave of an owner with the local player in it, to look at the laptop.
#[cfg(debug_assertions)]
pub fn test_show() -> String {
    let (Some(g), Some(me)) = (grave(), now::me()) else { return "no grave here".into() };
    show(&g, me, true);
    format!("shown, laptop {}", g.matrix.borrow().is_some())
}

// ---------------------------------------------------------------------------------------------- the pet at the grave

fn animate(g: &Grave, now: f32) {
    if let Some(m) = g.matrix.borrow_mut().as_mut() {
        if m.tex.alive() && now >= m.next { m.next = now + 0.07; step(m); }
    }
    let pet = g.pet.borrow();
    let Some(pet) = pet.as_ref().filter(|p| p.go.alive()) else { return };
    let joy = now < g.joy.get();
    let s = (now * if joy { 11.0 } else { 5.0 }).sin();
    let hop = s.abs() * if joy { 0.22 } else { 0.12 };
    let squash = if joy { 1.0 - 0.18 * (1.0 - s.abs()) } else { 1.0 };
    let go = pet.go.get();
    let t = go.transform();
    t.set_localPosition(pet.base + v3(0.0, hop, 0.0));
    t.set_localScale(v3(pet.scale.x * (2.0 - squash), pet.scale.y * squash, pet.scale.z));
    if let Some(r) = go.get::<SpriteRenderer>().live() { r.set_flipX(now.rem_euclid(6.0) > 3.0); }
    hearts(g, t.parent(), pet.base, now);
}
fn hearts(g: &Grave, parent: Transform, base: Vector3, now: f32) {
    if !parent.alive() { return; }
    let mut list = g.hearts.borrow_mut();
    list.retain(|h| {
        if !h.go.alive() { return false; }
        let t = (now - h.born) / 1.4;
        if t < 0.0 { return true; }
        let go = h.go.get();
        if t >= 1.0 { UObject::Destroy(go); return false; }
        if !go.activeSelf() { go.SetActive(true); }
        let world = parent.TransformPoint(base) + v3(h.dx + (t * 9.0 + h.dx * 10.0).sin() * 0.08, 0.45 + t * 0.9, -0.01);
        go.transform().set_position(world);
        let size = (0.25 + 0.15 * t) / parent.lossyScale().x.abs().max(0.001);
        go.transform().set_localScale(v3(size, size, 1.0));
        if let Some(r) = go.get::<SpriteRenderer>().live() { r.set_color(Color::new(1.0, 1.0, 1.0, 1.0 - t * t)); }
        true
    });
}
fn pet_pet() {
    let Some(g) = grave() else { return };
    let pet = g.pet.borrow();
    let Some(go) = pet.as_ref().filter(|p| p.go.alive()).map(|p| p.go.get()) else { return };
    let now = engine::time();
    g.joy.set(now + PET_JOY);
    let under = go.get::<SpriteRenderer>();
    let mut noise = Noise::new(engine::frame_count() as u32);
    for k in 0..4 {
        let h = GameObject::named("GravePetHeart");
        h.set_layer(go.layer());
        h.transform().SetParent_Transform_Boolean(go.transform().parent(), false);
        let r = h.add::<SpriteRenderer>();
        r.set_sprite(heart());
        if under.alive() {
            r.set_sortingLayerID(under.sortingLayerID());
            r.set_sortingOrder(under.sortingOrder() + 1);
        }
        h.SetActive(false);
        g.hearts.borrow_mut().push(Heart { go: Gc::new(h), born: now + k as f32 * 0.25, dx: noise.signed() * 0.25 });
    }
    sound::CHIME.play(0.5);
}
fn heart() -> Sprite {
    if S.heart.get().alive() { return S.heart.get(); }
    let inside = |u: f32, v: f32| (u * u + v * v - 1.0).powi(3) - u * u * v * v * v < 0.0;
    let tex = common::ui::paint_colors(32, 32, |x, from_top| {
        let (u, v) = (x / 32.0 * 2.6 - 1.3, (32.0 - from_top) / 32.0 * 2.6 - 1.15);
        if !inside(u, v) { Color::new(0.0, 0.0, 0.0, 0.0) }
        else if !inside(u / 0.8, (v - 0.04) / 0.8) { Color::new(120.0 / 255.0, 24.0 / 255.0, 48.0 / 255.0, 1.0) }
        else { Color::new(240.0 / 255.0, 80.0 / 255.0, 115.0 / 255.0, 1.0) }
    });
    let s = art::cut(tex, art::whole(tex), v2(0.5, 0.5), 32.0);
    game::keep(s);
    S.heart.set(s);
    s
}
