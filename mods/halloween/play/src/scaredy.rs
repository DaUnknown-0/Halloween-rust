//! The Scaredy-Cat (C# `HwScaredyCat`): a modifier that screams out loud when its carrier sees a body.
use crate::shared::*;
use hw_base::facade::{self, Seat};
use hw_base::options::{scaredy as o, seconds, SCAREDY_COOLDOWN, SCAREDY_MARK};
use hw_base::MECHANICS;
use season::art::{cut, whole};
use season::canvas::Canvas;
use season::uc::{self, Made, Role, Team};
use std::collections::BTreeSet;
use tor::{RoleId, RoleInfo};

const COLOR: Color = Color::rgb(1.0, 0.82, 0.25);
const NONE: u8 = u8::MAX;
const SET: u8 = 0;
const SAW: u8 = 1;
const SCREAM: u8 = 2;
/// Its number in the lists of The Other Roles.
const SENTINEL: u8 = 238;
const BANNER_LIFE: f32 = 4.0;

// only counts as a modifier: it stands neither in the draft nor in the grid of the Guesser
static SCAREDY: Role = Role {
    key: "scaredy", name: "Scaredy-Cat", color: COLOR, intro: "You scream when you see a body", short: "Screams at every body",
    team: Team::Modifier, module: 241, draft: 0, rate: &o::RATE, min: None, gate: || true, ready: || SEASON.ready(),
    holder: || facade::holder(Seat::Scaredy), take: set, made: Made::NEW,
};
struct Mark { who: u8, start: f32, until: f32, sprite: Held<SpriteRenderer> }
struct State {
    active: Cell<bool>,
    /// The bodies the carrier has seen here, and those the host has screamed for.
    seen: RefCell<BTreeSet<u8>>, screamed: RefCell<BTreeSet<u8>>,
    last_scream: Cell<f32>, next_look: Cell<f32>, marks: RefCell<Vec<Mark>>,
    banner: (Held<GameObject>, Held<SpriteRenderer>, Held<TextMeshPro>), banner_at: Cell<f32>,
    count: Cell<u32>, text: RefCell<String>,
}
static S: MainCell<State> = MainCell::new(State {
    active: Cell::new(false), seen: RefCell::new(BTreeSet::new()), screamed: RefCell::new(BTreeSet::new()), last_scream: Cell::new(-100.0), next_look: Cell::new(0.0), marks: RefCell::new(Vec::new()),
    banner: (Held::new(GameObject::NULL), Held::new(SpriteRenderer::NULL), Held::new(TextMeshPro::NULL)), banner_at: Cell::new(-100.0), count: Cell::new(0), text: RefCell::new(String::new()),
});

fn carrier() -> Option<PlayerControl> { facade::holder(Seat::Scaredy) }
fn mine() -> bool { S.active.get() && carrier().is_some_and(|p| now::me().is_some_and(|m| m.PlayerId() == p.PlayerId())) }

pub(crate) fn start() {
    SCAREDY.open();
    MECHANICS.on(SET, |_, r, from| { let id = r.ReadByte(); if common::net::require_host(from, "Scaredy.Set") { set(id) } });
    MECHANICS.on(SAW, |_, r, from| { let body = r.ReadByte(); if now::am_host() { host_saw(from, body) } });
    MECHANICS.on(SCREAM, |_, r, from| {
        let (who, body, room) = (r.ReadByte(), r.ReadByte(), r.ReadByte());
        if common::net::require_host(from, "Scaredy.Scream") { scream(who, body, room) }
    });
}
/// HwScaredyCat.SendSet
pub(crate) fn give(player: u8) {
    MECHANICS.send(SET, |w| w.Write_Byte(player));
    set(player);
}
fn set(player: u8) {
    let p = if player == NONE { None } else { now::player(player) };
    facade::seat(Seat::Scaredy, p);
    let p = carrier();
    S.active.set(p.is_some());
    S.seen.borrow_mut().clear();
    let Some(p) = p else { return };
    SEASON.info(format!("[Halloween/Mechanics] Scaredy-Cat is {}.", common::people::name(p)));
    if mine() { SEASON.step("Scaredy/reveal", uc::reveal); }
}
patch! { PICK = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix @LOW {
    if !now::am_host() || S.active.get() || !SCAREDY.on() || crate::zombie::on() || !SEASON.ready() || !uc::chance(o::RATE.sel() as f32 / 10.0) { return; }
    let l: Vec<_> = now::players().into_iter().filter(|p| candidate(*p)).collect();
    if let Some(p) = uc::choose(&l) { give(p.PlayerId()); }
} }
fn candidate(p: PlayerControl) -> bool {
    uc::alive(p) && !season::place::impostor(p) && !uc::has_modifier(p)
        && !RoleInfo::getRoleInfoForPlayer(p, false).to_vec().into_iter().find(|r| !r.is_null()).is_some_and(|r| r.isNeutral())
}
/// Its own number: whoever covers the Crewmate with his role leaves it standing.
fn info() -> RoleInfo {
    static INFO: MainCell<std::cell::OnceCell<RoleInfo>> = MainCell::new(std::cell::OnceCell::new());
    INFO.get_or_init(|| RoleInfo::new("Scaredy-Cat", COLOR, "You scream when you see a body", "Screams at every body", RoleId(SENTINEL as _), false, true)).clone()
}
patch_tor! { NAMES = RoleInfo::M_getRoleInfoForPlayer, (p: PlayerControl, modifiers: bool) -> (result: tor::List_RoleInfo); postfix {
    if !S.active.get() || !modifiers || result.is_null() || !p.alive() || !carrier().is_some_and(|x| x.same(p)) { return; }
    let info = info();
    if !result.contains(&info) { result.add(&info); }
} }

every_frame! { TICK; while { S.active.get() || !S.marks.borrow().is_empty() || S.banner_at.get() >= 0.0 } {
    marks();
    banner();
    look();
} }
/// The carrier looks around five times a second.
fn look() {
    if !mine() || !season::place::in_round() || now::meeting_or_exile() { return; }
    let (Some(me), Some(data)) = (now::me(), now::my_data()) else { return };
    if !uc::alive(me) || engine::time() < S.next_look.get() { return; }
    S.next_look.set(engine::time() + 0.2);
    let radius = ShipStatus::Instance().live().map_or(3.0, |s| s.CalculateLightRadius(data));
    let at = me.GetTruePosition();
    for body in UObject::find_all::<DeadBody>(false).iter() {
        if !body.alive() { continue; }
        let id = body.ParentId();
        if S.seen.borrow().contains(&id) || !visible(body) { continue; }
        let there = body.TruePosition();
        if (there - at).magnitude() > radius || PhysicsHelpers::AnythingBetween(at, there, Constants::ShadowMask(), false) { continue; }
        S.seen.borrow_mut().insert(id);
        SEASON.info(format!("[Halloween/Mechanics] carrier sees body {id} at {:.1} u (light {radius:.1}).", (there - at).magnitude()));
        if now::am_host() { host_saw(me, id) } else { MECHANICS.send(SAW, |w| w.Write_Byte(id)); }
    }
}
/// A body that lies under the floor of a costume or has faded is none.
fn visible(body: DeadBody) -> bool {
    if !body.gameObject().activeInHierarchy() { return false; }
    let renderers = body.bodyRenderers();
    if renderers.is_empty() { return true; }
    if renderers.iter().any(|r| r.alive() && r.enabled() && r.color().a > 0.2) { return true; }
    body.transform().Find("ColdCase_Snowman").live().is_some_and(|t| t.gameObject().activeInHierarchy())
}
fn host_saw(from: PlayerControl, body: u8) {
    let Some(c) = carrier().filter(|c| S.active.get() && from.alive() && from.PlayerId() == c.PlayerId()) else {
        SEASON.warn(format!("[Halloween/Mechanics] scaredy: saw from non-carrier {:?}", from.live().map(|p| p.PlayerId())));
        return;
    };
    if !uc::alive(c) || now::meeting_or_exile() || S.screamed.borrow().contains(&body) { return; }
    if engine::time() - S.last_scream.get() < seconds(&o::COOLDOWN, &SCAREDY_COOLDOWN) { SEASON.info("[Halloween/Mechanics] scaredy: scream refused (cooldown)."); return; }
    let Some(dead) = UObject::find_all::<DeadBody>(false).iter().find(|b| b.alive() && b.ParentId() == body) else {
        SEASON.info(format!("[Halloween/Mechanics] scaredy: body {body} not found on the host."));
        return;
    };
    let radius = match (ShipStatus::Instance().live(), now::data(c)) { (Some(s), Some(d)) => s.CalculateLightRadius(d), _ => 3.0 };
    let at = c.GetTruePosition();
    let far = (dead.TruePosition() - at).magnitude();
    if far > radius * 1.3 + 0.75 { SEASON.info(format!("[Halloween/Mechanics] scaredy: body {body} too far ({far:.1} > {radius:.1}).")); return; }
    S.screamed.borrow_mut().insert(body);
    S.last_scream.set(engine::time());
    let room = season::place::room_at(at).map_or(NONE, |r| r.RoomId().0 as u8);
    let id = c.PlayerId();
    MECHANICS.send(SCREAM, |w| { w.Write_Byte(id); w.Write_Byte(body); w.Write_Byte(room); });
    scream(id, body, room);
}
fn scream(who: u8, body: u8, room: u8) {
    let Some(p) = now::player(who) else { return };
    S.count.set(S.count.get() + 1);
    let mut marks_now = S.marks.take();
    marks_now.retain(|m| m.who != who || { drop_mark(m); false });
    let go = GameObject::named("ScaredyMark");
    go.set_layer(11);
    UObject::DontDestroyOnLoad(go);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(exclaim());
    let t = engine::time();
    marks_now.push(Mark { who, start: t, until: t + seconds(&o::MARK, &SCAREDY_MARK), sprite: Held::new(r) });
    *S.marks.borrow_mut() = marks_now;
    let text = match season::place::room_name(room) {
        None => say("Jemand kreischt ganz in der Nähe!", "Someone screams nearby!").to_string(),
        Some(n) => if de() { format!("Jemand kreischt in {n}!") } else { format!("Someone screams in {n}!") },
    };
    SEASON.info(format!("[Halloween/Mechanics] scream: carrier {who}, body {body}, room {room} -> \"{text}\""));
    show_banner(&text);
    *S.text.borrow_mut() = text;
    shriek(p);
    marks();
}
fn drop_mark(m: &Mark) { if let Some(r) = m.sprite.get().live() { UObject::Destroy(r.gameObject()); } }
fn marks() {
    if S.marks.borrow().is_empty() { return; }
    let mut list = S.marks.take();
    let t = engine::time();
    list.retain(|m| {
        let (Some(p), Some(r)) = (now::player(m.who), m.sprite.get().live()) else { drop_mark(m); return false };
        if t >= m.until || now::meeting_or_exile() { drop_mark(m); return false; }
        let (age, left) = (t - m.start, m.until - t);
        let pop = if age < 0.25 { 0.2 + 1.05 * age / 0.25 } else if age < 0.4 { 1.25 - 0.25 * (age - 0.25) / 0.15 } else { 1.0 };
        let wobble = (age * 22.0).sin() * 6.0 * (1.2 - age * 0.4).clamp(0.0, 1.0);
        let at = p.transform().position();
        r.transform().set_position(v3(at.x, at.y + 0.95 + 0.04 * (age * 9.0).sin(), at.z - 0.02));
        r.transform().set_localScale(Vector3::ONE * pop);
        r.transform().set_localRotation(Quaternion::euler_z(wobble));
        r.set_color(Color::new(1.0, 1.0, 1.0, (left / 0.4).clamp(0.0, 1.0)));
        r.set_enabled(!p.inVent());
        true
    });
    *S.marks.borrow_mut() = list;
}
fn show_banner(text: &str) {
    let Some(hud) = now::hud() else { return };
    let (root, icon_r, label) = (&S.banner.0, &S.banner.1, &S.banner.2);
    if root.get().live().is_none() {
        let go = GameObject::named("ScaredyBanner");
        go.set_layer(season::hud::LAYER);
        go.transform().SetParent_Transform_Boolean(hud.transform(), false);
        let ig = GameObject::named("icon");
        ig.set_layer(season::hud::LAYER);
        ig.transform().SetParent_Transform_Boolean(go.transform(), false);
        let r = ig.add::<SpriteRenderer>();
        r.set_sprite(icon());
        r.set_sortingOrder(305);
        root.set(go);
        icon_r.set(r);
        label.set(TextMeshPro::NULL);
        if let Some(t) = season::hud::text("ScaredyBannerText") {
            t.transform().SetParent_Transform_Boolean(go.transform(), false);
            t.set_alignment(TextAlignmentOptions::Left);
            t.rectTransform().set_pivot(v2(0.0, 0.5));
            t.rectTransform().set_sizeDelta(v2(12.0, 1.0));
            t.set_sortingOrder(305);
            label.set(t);
        }
    }
    if let Some(t) = label.get().live() { t.set_text(format!("<color=#FFD040>{text}</color>")); }
    if let Some(go) = root.get().live() { go.SetActive(true); }
    S.banner_at.set(engine::time());
    banner();
}
fn banner() {
    let (root, icon, label) = (&S.banner.0, &S.banner.1, &S.banner.2);
    let Some(root) = root.get().live().filter(|r| engine::active_self(*r)) else { S.banner_at.set(-100.0); return };
    let age = engine::time() - S.banner_at.get();
    let Some(cam) = season::hud::camera().filter(|_| age <= BANNER_LIFE && !now::meeting()) else { root.SetActive(false); S.banner_at.set(-100.0); return };
    let alpha = (age / 0.15).clamp(0.0, 1.0) * (1.0 - ((age - (BANNER_LIFE - 0.6)) / 0.6).clamp(0.0, 1.0));
    let width = label.get().live().map_or(3.0, |t| (t.preferredWidth() * 0.6).min(7.0));
    let at = cam.ViewportToWorldPoint(v3(0.5, 0.72, 10.0));
    let shake = if age < 0.5 { (age * 60.0).sin() * 0.04 * (1.0 - age / 0.5) } else { 0.0 };
    let x = at.x - (width + 0.75) * 0.5 + shake;
    if let Some(i) = icon.get().live() {
        i.transform().set_position(v3(x + 0.3, at.y, -62.0));
        i.transform().set_localScale(Vector3::ONE * 0.6);
        i.set_color(Color::new(1.0, 1.0, 1.0, alpha));
    }
    if let Some(t) = label.get().live() {
        t.transform().set_position(v3(x + 0.75, at.y, -62.0));
        t.transform().set_localScale(Vector3::ONE * 0.6);
        t.set_alpha(alpha);
    }
}
/// Quieter the farther away he is.
fn shriek(from: PlayerControl) {
    static OWN: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    let clip = SEASON.cue("scaredycat").get().live().or_else(|| OWN.get().live()).unwrap_or_else(|| {
        let mut noise = season::dice::Seeded::new(11);
        let (mut phase, mut phase2, mut low) = (0.0f64, 0.0f64, 0.0f32);
        const TAU: f64 = std::f64::consts::TAU;
        let c = season::hud::make_clip("scaredy_shriek", 0.75, |t, len| {
            let u = t / len;
            let f = if u < 0.12 { 900.0 + 850.0 * (u / 0.12) } else { 1750.0 - 600.0 * ((u - 0.12) / 0.88) } * (1.0 + 0.05 * (std::f32::consts::TAU * 13.0 * t).sin());
            phase += TAU * f as f64 / 44100.0;
            phase2 += TAU * f as f64 * 1.5 / 44100.0;
            let envelope = (t / 0.02).clamp(0.0, 1.0) * ((len - t) / 0.3).clamp(0.0, 1.0);
            low += (noise.unit() as f32 * 2.0 - 1.0 - low) * 0.25;
            envelope * (0.45 * phase.sin() as f32 + 0.15 * phase2.sin() as f32 + 0.2 * low)
        });
        OWN.set(c);
        c
    });
    let volume = now::me().map_or(0.8, |me| { let d = (me.GetTruePosition() - from.GetTruePosition()).magnitude(); 0.85 + (0.3 - 0.85) * (d / 12.0).clamp(0.0, 1.0) });
    season::hud::play(clip, volume, 0.0);
}

// ---- the pictures: the file of the packages, drawn here until that has come

fn picture(file: &str, width: f32, pivot: Vector2, draw: fn() -> Canvas) -> Sprite {
    let packed = SEASON.texture(&format!("hw2026.scaredy.{file}")).live();
    SEASON.made(&format!("scaredy:{file}:{}", packed.is_some()), || {
        let t = packed.unwrap_or_else(|| draw().texture());
        Some(cut(t, whole(t), pivot, t.width() as f32 / width))
    })
}
fn exclaim() -> Sprite { picture("scaredy_exclaim.png", 0.6, v2(0.5, 0.1), draw_exclaim) }
fn icon() -> Sprite { picture("scaredy_icon.png", 1.0, v2(0.5, 0.5), draw_icon) }
fn draw_exclaim() -> Canvas {
    let mut c = Canvas::new(128, 128);
    let ink = Color::new(0.18, 0.10, 0.05, 1.0);
    let burst = |c: &mut Canvas, outer: (f32, f32), inner: (f32, f32), color: Color| {
        for i in 0..12 {
            let a0 = i as f32 * std::f32::consts::TAU / 12.0;
            let (a1, a2) = (a0 + std::f32::consts::PI / 12.0, a0 + std::f32::consts::TAU / 12.0);
            c.tri(64.0, 70.0, 64.0 + a0.cos() * outer.0, 70.0 + a0.sin() * outer.1, 64.0 + a1.cos() * inner.0, 70.0 + a1.sin() * inner.1, color);
            c.tri(64.0, 70.0, 64.0 + a1.cos() * inner.0, 70.0 + a1.sin() * inner.1, 64.0 + a2.cos() * outer.0, 70.0 + a2.sin() * outer.1, color);
        }
    };
    burst(&mut c, (62.0, 56.0), (40.0, 36.0), ink);
    burst(&mut c, (55.0, 49.0), (34.0, 30.0), Color::new(1.0, 0.85, 0.2, 1.0));
    c.disc(64.0, 70.0, 34.0, Color::new(1.0, 0.92, 0.45, 1.0));
    let red = Color::new(0.85, 0.12, 0.08, 1.0);
    c.tri(52.0, 100.0, 76.0, 100.0, 64.0, 58.0, red);
    c.disc(64.0, 100.0, 12.0, red);
    c.disc(64.0, 45.0, 7.5, red);
    c
}
fn draw_icon() -> Canvas {
    let mut c = Canvas::new(128, 128);
    let dark = Color::new(0.16, 0.10, 0.06, 1.0);
    let white = Color::WHITE;
    c.disc(64.0, 64.0, 60.0, dark);
    c.disc(64.0, 64.0, 55.0, Color::new(1.0, 0.82, 0.25, 1.0));
    c.tri(26.0, 70.0, 40.0, 112.0, 56.0, 84.0, dark);
    c.tri(102.0, 70.0, 88.0, 112.0, 72.0, 84.0, dark);
    c.disc(64.0, 60.0, 36.0, dark);
    c.disc(50.0, 66.0, 10.0, white);
    c.disc(78.0, 66.0, 10.0, white);
    c.disc(50.0, 66.0, 3.5, dark);
    c.disc(78.0, 66.0, 3.5, dark);
    c.ellipse(64.0, 42.0, 7.0, 9.0, Color::new(0.85, 0.2, 0.25, 1.0));
    c.line(30.0, 50.0, 48.0, 52.0, 2.0, white);
    c.line(98.0, 50.0, 80.0, 52.0, 2.0, white);
    c
}

/// Marks and banner go, the role stays.
fn clear() {
    for m in S.marks.take() { drop_mark(&m); }
    if let Some(r) = S.banner.0.get().live() { r.SetActive(false); }
    S.banner_at.set(-100.0);
}
fn reset() {
    clear();
    facade::seat(Seat::Scaredy, None);
    S.active.set(false);
    S.seen.borrow_mut().clear();
    S.screamed.borrow_mut().clear();
    S.last_scream.set(-100.0);
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix { clear() } }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset() } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset() } }
patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix { reset() } }

il2::on_test! {
    // scaredy: state
    "scaredy" => |_| format!("active {} carrier {:?} screams {} text '{}' marks {}", S.active.get(), carrier().map(|p| p.PlayerId()), S.count.get(), S.text.borrow(), S.marks.borrow().len());
}
