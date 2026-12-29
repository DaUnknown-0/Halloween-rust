//! The Banshee (C# `Banshee` and `BansheeReveal`): a crewmate whose scream shows everybody where the living are.
use crate::button::{self, Button, Spec};
use crate::shared::*;
use hw_base::facade::{self, Seat};
use hw_base::options::{banshee as o, REVEAL};
use hw_base::BANSHEE;
use season::uc::{self, Made, Role, Team};
use tor::{CustomButton_ButtonPositions as Grid, RoleId, RoleInfo};

const COLOR: Color = Color::rgb(0.62, 0.80, 1.0);
const NONE: u8 = u8::MAX;
const SET: u8 = 0;
const SCREAM: u8 = 1;

static BANSHEE_ROLE: Role = Role {
    key: "banshee", name: "Banshee", color: COLOR, intro: "Scream to show everyone where everybody is", short: "Your scream reveals all living players - to everyone",
    team: Team::Crew, module: 237, draft: 237, rate: &o::RATE, min: None, gate: || true, ready: || SEASON.ready(),
    holder: || facade::holder(Seat::Banshee), take: set, made: Made::NEW,
};
struct State { active: Cell<bool>, screams: Cell<i32> }
static S: MainCell<State> = MainCell::new(State { active: Cell::new(false), screams: Cell::new(0) });

fn holder() -> Option<PlayerControl> { facade::holder(Seat::Banshee) }
fn mine() -> bool { S.active.get() && holder().is_some_and(|p| now::me().is_some_and(|m| m.PlayerId() == p.PlayerId())) }

pub(crate) fn start() {
    BANSHEE_ROLE.open();
    BANSHEE.on(SET, |_, r, from| { let id = r.ReadByte(); if common::net::require_host(from, "Banshee.Set") { set(id) } });
    BANSHEE.on(SCREAM, |_, r, from| {
        let seconds = r.ReadSingle();
        if common::net::require_owner_or_host(from, holder().unwrap_or(PlayerControl::NULL), "Banshee.Scream") { scream(seconds) }
    });
    BUTTON.open();
}
/// Banshee.SendSetBanshee
pub(crate) fn give(player: u8) {
    BANSHEE.send(SET, |w| w.Write_Byte(player));
    set(player);
}
fn set(player: u8) {
    let p = if player == NONE { None } else { now::player(player) };
    facade::seat(Seat::Banshee, p);
    let p = holder();
    S.active.set(p.is_some());
    S.screams.set(o::SCREAMS.num().round_ties_even() as i32);
    let Some(p) = p else { S.screams.set(0); return stop() };
    uc::claim(player, false);
    if mine() { BUTTON.reset(o::COOLDOWN.num(), 10.0); }
    SEASON.info(format!("[Banshee] The Banshee is {}.", common::people::name(p)));
}
fn send_scream(seconds: f32) {
    BANSHEE.send(SCREAM, |w| w.Write_Single(seconds));
    scream(seconds);
}
fn scream(seconds: f32) {
    let Some(b) = holder().filter(|_| S.active.get()) else { return };
    if now::meeting_or_exile() || !common::net::alive(b) { return; }
    if mine() { S.screams.set((S.screams.get() - 1).max(0)); }
    reveal(b, seconds.clamp(0.5, 6.0));
    SEASON.info(format!("[Banshee] scream ({seconds:.1} s)."));
}

static BUTTON: Button = Button::new(Spec {
    click: || {
        if !mine() || S.screams.get() <= 0 { return; }
        send_scream(hw_base::options::seconds(&o::REVEAL, &REVEAL));
        BUTTON.restart();
    },
    shown: || mine() && !now::i_am_dead(),
    usable: || button::i_can_move() && S.screams.get() > 0,
    meeting: || BUTTON.restart(),
    icon: || SEASON.sprite_ppu("hats.hw_banshee_icon.png", 200.0, v2(0.5, 0.5)),
    at: Grid::lowerRowRight, key: KeyCode::F, text: || say("SCHREIEN", "SCREAM"), effect: None,
    cooldown: || o::COOLDOWN.num(), first: || 10.0, also: None,
});
patch! { USES = HudManager::M_Update, (this: HudManager); while { S.active.get() } postfix @LOW {
    if mine() { BUTTON.label(&format!("{} ({})", say("SCHREIEN", "SCREAM"), S.screams.get())); }
} }
patch! { PICK = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix @LOW {
    if !BANSHEE_ROLE.rolled() { return; }
    let l: Vec<_> = now::players().into_iter().filter(|p| uc::plain_crewmate(*p)).collect();
    if let Some(p) = uc::choose(&l) { give(p.PlayerId()); }
} }
patch_tor! { NAMES = RoleInfo::M_getRoleInfoForPlayer, (p: PlayerControl, modifiers: bool) -> (result: tor::List_RoleInfo); postfix {
    if !S.active.get() || result.is_null() || !p.alive() || !holder().is_some_and(|x| x.same(p)) { return; }
    let info = BANSHEE_ROLE.info();
    let mut there = false;
    for (i, r) in result.to_vec().iter().enumerate() { if !r.is_null() && r.roleId() == RoleId::Crewmate { result.set(i, &info); there = true; } }
    if !there { result.insert(0, &info); }
} }
fn reset() {
    facade::seat(Seat::Banshee, None);
    S.active.set(false);
    S.screams.set(0);
    stop();
}
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset() } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset() } }

// ---- what everybody sees after a scream

struct Mark { id: u8, dot: Held<SpriteRenderer>, ring: Held<SpriteRenderer>, arrow: Option<tor::Arrow> }
struct Reveal { until: Cell<f32>, started: Cell<f32>, source: Cell<u8>, root: Held<GameObject>, wave: Held<SpriteRenderer>, marks: RefCell<Vec<Mark>> }
static SHOWN: MainCell<Reveal> = MainCell::new(Reveal {
    until: Cell::new(0.0), started: Cell::new(0.0), source: Cell::new(NONE), root: Held::new(GameObject::NULL), wave: Held::new(SpriteRenderer::NULL), marks: RefCell::new(Vec::new()),
});

fn reveal(from: PlayerControl, seconds: f32) {
    stop();
    SHOWN.source.set(from.PlayerId());
    SHOWN.started.set(engine::time());
    SHOWN.until.set(engine::time() + seconds);
    wail();
}
fn stop() {
    SHOWN.until.set(0.0);
    SHOWN.source.set(NONE);
    for m in SHOWN.marks.take() { if let Some(a) = m.arrow { if a.arrow().alive() { UObject::Destroy(a.arrow()); } } }
    if let Some(root) = SHOWN.root.get().live() { UObject::Destroy(root); }
    SHOWN.root.set(GameObject::NULL);
    SHOWN.wave.set(SpriteRenderer::NULL);
}
fn disc(ring: bool) -> Sprite {
    SEASON.made(if ring { "banshee:ring" } else { "banshee:disc" }, || {
        const N: i32 = 128;
        let t = common::ui::paint(N, N, |x, y| {
            let (dx, dy) = (x / N as f32 * 2.0 - 1.0, y / N as f32 * 2.0 - 1.0);
            let r = dx.hypot(dy);
            if ring { (1.0 - (r - 0.88).abs() / 0.1).clamp(0.0, 1.0) } else { ((1.0 - r) / 0.12).clamp(0.0, 1.0) }
        });
        Some(season::art::cut(t, season::art::whole(t), v2(0.5, 0.5), N as f32))
    })
}
fn sprite(root: GameObject, name: &str, s: Sprite, order: i32) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(season::hud::LAYER);
    go.transform().SetParent_Transform_Boolean(root.transform(), false);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    r.set_sortingOrder(order);
    r
}
/// Where a place in the world stands on the hud, and whether it is on the screen.
fn to_ui(world: Vector3) -> Option<(Vector3, bool)> {
    let (main, ui) = (Camera::main().live()?, season::hud::camera()?);
    let at = main.WorldToViewportPoint(world);
    let p = ui.ViewportToWorldPoint(v3(at.x, at.y, 10.0));
    Some((p.with_z(-50.0), at.x > -0.05 && at.x < 1.05 && at.y > -0.05 && at.y < 1.05))
}
every_frame! { TICK; while { SHOWN.until.get() > 0.0 } {
    if engine::time() >= SHOWN.until.get() || now::meeting() || now::hud().is_none() { return stop(); }
    if let Err(e) = guard(draw) { SEASON.warn(format!("[Banshee] reveal failed: {e}")); stop(); }
} }
fn draw() {
    let root = match SHOWN.root.get().live() {
        Some(root) => root,
        None => {
            let root = GameObject::named("BansheeReveal");
            root.set_layer(season::hud::LAYER);
            UObject::DontDestroyOnLoad(root);
            SHOWN.root.set(root);
            SHOWN.wave.set(sprite(root, "wave", disc(true), 200));
            root
        }
    };
    let (t, left) = (engine::time() - SHOWN.started.get(), SHOWN.until.get() - engine::time());
    let fade = (left / 0.4).clamp(0.0, 1.0) * (t / 0.15).clamp(0.0, 1.0);
    let pulse = 1.0 + 0.12 * (t * 12.0).sin();
    let source = now::player(SHOWN.source.get());
    if let Some(wave) = SHOWN.wave.get().live() {
        match source.and_then(|s| to_ui(v3(s.GetTruePosition().x, s.GetTruePosition().y, 0.0))) {
            Some((at, true)) => {
                let k = (t / 0.8).clamp(0.0, 1.0);
                wave.transform().set_position(at);
                wave.transform().set_localScale(Vector3::ONE * (0.5 + 8.5 * k));
                wave.set_color(COLOR.alpha((1.0 - k) * 0.8));
            }
            _ => wave.set_color(Color::CLEAR),
        }
    }
    let me = now::me();
    let living: Vec<_> = now::players().into_iter().filter(|p| common::net::alive(*p)).collect();
    let mut marks = SHOWN.marks.take();
    for p in &living {
        let id = p.PlayerId();
        if !marks.iter().any(|m| m.id == id) {
            let arrow = (!me.is_some_and(|m| m.same(*p))).then(|| tor::Arrow::new(Color::WHITE));
            marks.push(Mark { id, dot: Held::new(sprite(root, &format!("dot{id}"), disc(false), 202)), ring: Held::new(sprite(root, &format!("ring{id}"), disc(true), 201)), arrow });
        }
    }
    for m in &marks {
        let (Some(dot), Some(ring)) = (m.dot.get().live(), m.ring.get().live()) else { continue };
        let Some(p) = living.iter().copied().find(|p| p.PlayerId() == m.id) else {
            dot.set_enabled(false);
            ring.set_enabled(false);
            if let Some(a) = &m.arrow { if a.arrow().alive() { a.arrow().SetActive(false); } }
            continue;
        };
        let colors = Palette::PlayerColors();
        let color = p.cosmetics().live().map(|c| c.ColorId()).or_else(|| now::data(p).map(|d| d.DefaultOutfit().ColorId())).unwrap_or(-1);
        let body = colors.slice().get(color as usize).copied().map_or(Color::WHITE, Color::from);
        let banshee = m.id == SHOWN.source.get();
        let at = p.GetTruePosition();
        let world = v3(at.x, at.y + 0.35, 0.0);
        let Some((ui, there)) = to_ui(world) else { continue };
        dot.transform().set_position(ui);
        dot.transform().set_localScale(Vector3::ONE * 0.2);
        dot.set_color(body.alpha(0.7 * fade));
        ring.transform().set_position(ui + v3(0.0, 0.0, 0.01));
        ring.transform().set_localScale(Vector3::ONE * (if banshee { 0.75 } else { 0.5 } * pulse));
        ring.set_color(if banshee { COLOR.alpha(fade) } else { Color::WHITE.alpha(0.85 * fade) });
        dot.set_enabled(there);
        ring.set_enabled(there);
        if let Some(a) = &m.arrow {
            if !a.arrow().alive() { continue; }
            a.Update_Vector3_Nullable(world, &Managed::NULL);
            if let Some(i) = a.image().live() { i.set_color(if banshee { COLOR } else { body }); }
            a.arrow().SetActive(!there);
        }
    }
    *SHOWN.marks.borrow_mut() = marks;
}
fn wail() {
    static OWN: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    let clip = SEASON.cue("banshee").get().live().or_else(|| OWN.get().live()).unwrap_or_else(|| {
        let mut noise = season::dice::Seeded::new(5);
        let (mut phase, mut phase2, mut low) = (0.0f64, 0.0f64, 0.0f32);
        const TAU: f64 = std::f64::consts::TAU;
        let c = season::hud::make_clip("banshee_wail", 1.6, |t, len| {
            let u = t / len;
            let s = u * u * (3.0 - 2.0 * u);
            let f = (900.0 - 480.0 * s) * (1.0 + 0.035 * (std::f32::consts::TAU * 6.5 * t).sin());
            phase += TAU * f as f64 / 44100.0;
            phase2 += TAU * f as f64 * 2.01 / 44100.0;
            let envelope = (t / 0.12).clamp(0.0, 1.0) * ((len - t) / 0.5).clamp(0.0, 1.0);
            low += (noise.unit() as f32 * 2.0 - 1.0 - low) * 0.08;
            envelope * (0.55 * phase.sin() as f32 + 0.18 * phase2.sin() as f32 + 0.22 * low)
        });
        OWN.set(c);
        c
    });
    season::hud::play(clip, 0.9, 0.0);
}

il2::on_test! {
    // banshee: state; banshee scream [seconds]
    "banshee" => |a| {
        if a.first() == Some(&"scream") { send_scream(a.get(1).and_then(|x| x.parse().ok()).unwrap_or_else(|| hw_base::options::seconds(&o::REVEAL, &REVEAL))); }
        format!("active {} holder {:?} screams {} reveal left {:.1} marks {} timer {:.1}", S.active.get(), holder().map(|p| p.PlayerId()), S.screams.get(), SHOWN.until.get() - engine::time(), SHOWN.marks.borrow().len(), BUTTON.timer())
    };
}
