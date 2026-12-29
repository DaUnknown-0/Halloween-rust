//! Haunted Killers (C# `HwHauntedKiller`): who killed here sees the ghost of the victim rise when they come back after a meeting.
//! Only the killer sees it: nothing is sent.
use crate::shared::*;
use common::stream;
use hw_base::facade;
use hw_base::options::haunted_killer as o;
use season::art::{cut, whole};
use season::canvas::Canvas;
use season::calm;
use season::dice::Seeded;
use tor::Helpers;

const RANGE: [f32; 5] = [1.0, 1.5, 2.0, 2.5, 3.0];
const COOLDOWN: f32 = 30.0;
const ROUND_GRACE: f32 = 10.0;
const RISE: f32 = 0.35;
const JUMP: f32 = 0.55;
const FADE: f32 = 0.5;
const HEIGHT: f32 = 1.1;

#[derive(Clone, Copy)]
struct Kill { victim: u8, spot: Vector2, body: Color, meeting: i32 }
struct Scare { go: Held<GameObject>, picture: Held<SpriteRenderer>, spot: Vector2, body: Color, started: f32, jumped: bool, peaked: bool }
struct State { kills: RefCell<Vec<Kill>>, meetings: Cell<i32>, blocked_until: Cell<f32>, next_scare: Cell<f32>, scare: RefCell<Option<Scare>>, scares: Cell<u32>, force: Cell<bool> }
static S: MainCell<State> = MainCell::new(State {
    kills: RefCell::new(Vec::new()), meetings: Cell::new(0), blocked_until: Cell::new(0.0), next_scare: Cell::new(0.0), scare: RefCell::new(None), scares: Cell::new(0), force: Cell::new(false),
});

fn enabled() -> bool { S.force.get() || o::ON.bool() }
fn reach() -> f32 { RANGE[(o::RANGE.sel().max(0) as usize).min(RANGE.len() - 1)] }

patch! { KILL = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { enabled() } postfix {
    if !this.alive() || !target.alive() || this.same(target) { return; }
    if !now::me().is_some_and(|m| m.PlayerId() == this.PlayerId()) { return; }
    let Some(d) = now::data(target).filter(|d| d.IsDead()) else { return };
    let colors = Palette::PlayerColors();
    let body = colors.slice().get(d.DefaultOutfit().ColorId().max(-1) as usize).copied().map_or(Color::rgb(0.75, 1.0, 0.85), Color::from);
    remember(target.PlayerId(), target.GetTruePosition(), body);
} }
fn remember(victim: u8, spot: Vector2, body: Color) {
    let mut kills = S.kills.borrow_mut();
    kills.retain(|k| k.victim != victim);
    kills.push(Kill { victim, spot, body, meeting: S.meetings.get() });
    drop(kills);
    SEASON.info(format!("[Halloween/Mechanics] haunt: kill of {victim} remembered at {:.1},{:.1} (meeting {}).", spot.x, spot.y, S.meetings.get()));
}

every_frame! { TICK; while { S.scare.borrow().is_some() || !S.kills.borrow().is_empty() } { tick() } }
fn tick() {
    if S.scare.borrow().is_some() { animate(); return; }
    if !enabled() { return; }
    if !season::place::in_round() || now::meeting_or_exile() || now::intro() { S.blocked_until.set(engine::time() + ROUND_GRACE); return; }
    if engine::time() < S.blocked_until.get() || engine::time() < S.next_scare.get() { return; }
    let Some(me) = now::me() else { return };
    if !common::net::alive(me) || me.inVent() || Minigame::Instance().alive() || !me.CanMove() { return; }
    let (at, reach, meetings) = (me.GetTruePosition(), reach(), S.meetings.get());
    let found = S.kills.borrow().iter().position(|k| k.meeting < meetings && (at - k.spot).sqr_magnitude() <= reach * reach);
    let Some(i) = found else { return };
    let k = S.kills.borrow_mut().remove(i);
    S.next_scare.set(engine::time() + COOLDOWN);
    begin(k);
}
fn begin(k: Kill) {
    let sprite = ghost_sprite();
    if !sprite.alive() { return; }
    let go = GameObject::named("Hw_HauntGhost");
    go.set_layer(now::me().map_or(8, |m| m.gameObject().layer()));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r.set_sortingOrder(5000);
    facade::haunt(go);
    let scare = Scare { go: Held::new(GameObject::NULL), picture: Held::new(SpriteRenderer::NULL), spot: k.spot, body: k.body.lerp(Color::WHITE, 0.45), started: engine::time(), jumped: false, peaked: false };
    scare.go.set(go);
    scare.picture.set(r);
    *S.scare.borrow_mut() = Some(scare);
    S.scares.set(S.scares.get() + 1);
    SEASON.info(format!("[Halloween/Mechanics] haunt: ghost of {} rises.", k.victim));
    animate();
}
fn animate() {
    if now::meeting_or_exile() { stop(); return; }
    // taken out while it runs: jump and flash call into the game
    let Some(mut s) = S.scare.take() else { return };
    let (Some(go), Some(picture)) = (s.go.get().live(), s.picture.get().live()) else {
        *S.scare.borrow_mut() = Some(s);
        stop();
        return;
    };
    let t = engine::time() - s.started;
    let cam = Camera::main().live();
    let center = cam.map_or(s.spot, |c| { let p = c.transform().position(); v2(p.x, p.y) });
    let screen = cam.map_or(6.0, |c| c.orthographicSize() * 2.0);
    let big = screen * 0.85 / HEIGHT;
    let (mut pos, scale, alpha) = if t < RISE {
        let p = t / RISE;
        (s.spot + v2(0.0, -0.35 + 0.5 * p), 1.0, 0.8 * p)
    } else if t < RISE + JUMP {
        if !s.jumped { s.jumped = true; jump(); }
        let p = (t - RISE) / JUMP;
        let e = p * p;
        ((s.spot + v2(0.0, 0.15)).lerp(center, e), 1.0 + (big - 1.0) * e, 0.9)
    } else if t < RISE + JUMP + FADE {
        if !s.peaked { s.peaked = true; peak(); }
        let p = (t - RISE - JUMP) / FADE;
        (center, big * (1.0 + 0.35 * p), 0.9 * (1.0 - p))
    } else {
        *S.scare.borrow_mut() = Some(s);
        stop();
        return;
    };
    pos.x += (t * 9.0).sin() * 0.03 * scale;
    go.transform().set_position(v3(pos.x, pos.y, -40.0));
    go.transform().set_localScale(v3(scale, scale, 1.0));
    picture.set_color(s.body.alpha(alpha));
    *S.scare.borrow_mut() = Some(s);
}
fn jump() {
    if !calm::on() {
        if let Some(c) = now::hud().and_then(|h| h.PlayerCam().live()) { c.ShakeScreen(0.5, 0.6); }
    }
    if o::SOUND.bool() && !stream::mute_sound() { season::hud::play(wail(), 0.9, 0.0); }
}
fn peak() {
    let color = if calm::on() { Color::new(0.05, 0.05, 0.08, 0.6) } else { Color::new(0.9, 0.1, 0.15, 0.55) };
    SEASON.step("Halloween/Mechanics flash", || Helpers::showFlash(color, 0.45, ""));
}
fn stop() {
    let Some(s) = S.scare.take() else { return };
    facade::haunt(GameObject::NULL);
    if let Some(go) = s.go.get().live() { UObject::Destroy(go); }
}

fn wail() -> AudioClip {
    static OWN: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    OWN.get().live().unwrap_or_else(|| {
        let mut noise = Seeded::new(18);
        let (mut phase, mut phase2, mut low) = (0.0f64, 0.0f64, 0.0f32);
        const TAU: f64 = std::f64::consts::TAU;
        let c = season::hud::make_clip("haunt_wail", 1.1, |t, len| {
            let u = t / len;
            let f = if u < 0.15 { 420.0 + (1900.0 - 420.0) * (u / 0.15) } else { 1900.0 + (700.0 - 1900.0) * ((u - 0.15) / 0.85) } * (1.0 + 0.07 * (std::f32::consts::TAU * 7.0 * t).sin());
            phase += TAU * f as f64 / 44100.0;
            phase2 += TAU * f as f64 * 1.01 / 44100.0;
            low += (noise.unit() as f32 * 2.0 - 1.0 - low) * 0.18;
            let envelope = (t / 0.03).clamp(0.0, 1.0) * ((len - t) / 0.45).clamp(0.0, 1.0);
            envelope * (0.38 * phase.sin() as f32 + 0.22 * phase2.sin() as f32 + 0.3 * low)
        });
        OWN.set(c);
        c
    })
}

/// The file of the packages, drawn here until that has come.
fn ghost_sprite() -> Sprite {
    let packed = SEASON.texture("hw2026.haunt.haunt_ghost.png").live();
    SEASON.made(if packed.is_some() { "haunt:ghost" } else { "haunt:ghost drawn" }, || {
        let t = packed.unwrap_or_else(|| draw().texture());
        Some(cut(t, whole(t), v2(0.5, 0.5), t.width() as f32 / (HEIGHT * 0.8)))
    })
}
fn draw() -> Canvas {
    let mut c = Canvas::new(160, 200);
    let body = Color::new(1.0, 1.0, 1.0, 0.92);
    let rim = Color::new(1.0, 1.0, 1.0, 0.45);
    c.ellipse(80.0, 130.0, 66.0, 64.0, rim);
    c.rect(14.0, 40.0, 146.0, 130.0, rim);
    c.ellipse(80.0, 130.0, 60.0, 58.0, body);
    c.rect(20.0, 44.0, 140.0, 130.0, body);
    for i in 0..5 { c.disc(32.0 + i as f32 * 24.0, 44.0, 12.0, body); }
    let ink = Color::new(0.06, 0.06, 0.09, 1.0);
    c.ellipse(58.0, 132.0, 11.0, 16.0, ink);
    c.ellipse(102.0, 132.0, 11.0, 16.0, ink);
    c.ellipse(80.0, 92.0, 15.0, 21.0, ink);
    c
}

fn reset() {
    S.kills.borrow_mut().clear();
    S.meetings.set(0);
    S.blocked_until.set(0.0);
    S.next_scare.set(0.0);
    stop();
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix { S.meetings.set(S.meetings.get() + 1); stop(); } }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset() } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset() } }
patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix { reset() } }

il2::on_test! {
    // hwhaunt: state; hwhaunt force | go (to the first crime scene) | unblock | kill <victim> (the killer's own, at the victim's place)
    "hwhaunt" => |a| {
        match a.first() {
            Some(x) if *x == "force" => S.force.set(true),
            Some(x) if *x == "go" => { if let (Some(m), Some(at)) = (now::me(), S.kills.borrow().first().map(|k| k.spot)) { m.NetTransform().RpcSnapTo(at) } }
            Some(x) if *x == "unblock" => { S.blocked_until.set(0.0); S.next_scare.set(0.0) }
            Some(x) if *x == "kill" => {
                if let Some(p) = a.get(1).and_then(|x| x.parse::<u8>().ok()).and_then(now::player) { remember(p.PlayerId(), p.GetTruePosition(), Color::rgb(1.0, 0.3, 0.3)) }
            }
            _ => {}
        }
        format!("on {} kills {} meetings {} scares {} running {}", enabled(), S.kills.borrow().len(), S.meetings.get(), S.scares.get(), S.scare.borrow().is_some())
    };
}
