//! What the pentagram calls (C# HollowmereWorld.Summon and Cthulhu): a being rises, demons take whoever comes close, guardians bless.
//! The host picks the being and decides every kill, blessing and broken armour; the others only show it.
use crate::figure::Figure;
use crate::ritual::{self, depth, painted, thing, AT, CLEAR, PPM, STAR};
use crate::rules::{self, Being};
use crate::world::{alive_player, impostor};
use crate::{book, net, options, sound, world};
use atlas_base::art;
use atlas_base::prelude::*;
use common::kill_check;
use hw_base::{demon, ports, SEASON};
use std::rc::Rc;
use tor::{Helpers, MurderAttemptResult as Attempt, TheOtherRoles_Sheriff as Sheriff};

const SECS: f32 = 25.0;
const GHOST_SECS: f32 = 4.0;
const DEMON_REACH: f32 = 1.7;
const POISON_DELAY: f32 = 6.0;
const SUB_SUMMON: u8 = 33;
const SUB_VICTIM: u8 = 34;
const SUB_BLESSING: u8 = 35;
const SUB_ARMOR: u8 = 36;
const NOBODY: u8 = 255;
/// Ways to die, as they go over the net; 3, 5 and 6 are only news.
const FIRE: u8 = 0;
const POISON: u8 = 1;
const GHOST: u8 = 2;
const POISONED: u8 = 3;
const STORM: u8 = 4;
const PACT_SPENT: u8 = 5;
const PACT_REFUSED: u8 = 6;

pub const KEYS: [&str; 9] = ["diablo", "baal", "mephisto", "tyrael", "castiel", "bobby", "ghost", "cthulhu", "shadow_pact"];
pub const NAMES: [&str; 9] = ["Diablo", "Baal", "Mephisto", "Tyrael", "Castiel", "Bobby", "a restless ghost", "Cthulhu", "the Shadow Pact"];
const GLOWS: [(f32, f32, f32); 9] = [(1.0, 0.35, 0.15), (0.7, 0.35, 1.0), (0.45, 1.0, 0.35), (1.0, 0.9, 0.5), (0.75, 0.85, 1.0), (0.55, 0.85, 1.0), (0.8, 0.9, 1.0), (0.25, 0.95, 0.8), (0.55, 0.3, 0.9)];
pub fn glow_of(b: Being) -> Color { let c = GLOWS[b as usize]; Color::rgb(c.0, c.1, c.2) }

/// The being that is there.
struct Active {
    being: Being, at: f32,
    r: Gc<SpriteRenderer>, glow: Gc<SpriteRenderer>, wings: Held<SpriteRenderer>, figure: Option<Figure>,
    kills: Cell<u32>, next_kill: Cell<f32>, next_fire: Cell<f32>,
}
struct Fx { r: Gc<SpriteRenderer>, born: f32, v: Vector2, life: f32, color: Color, falls: bool }
struct Light { r: Gc<SpriteRenderer>, born: f32, from: Vector2, bend: Vector2 }
struct Body { who: u8, kind: u8, at: f32, hit: f32, smoke: f32 }
#[derive(Default)]
struct State {
    active: RefCell<Option<Rc<Active>>>,
    order: RefCell<Vec<u8>>, lighter: Cell<Option<u8>>,
    armor: RefCell<Vec<u8>>, graced: RefCell<Vec<u8>>, pact: RefCell<Vec<u8>>, claimed: RefCell<Vec<u8>>,
    grace_armed: Cell<bool>, meeting: Cell<bool>,
    poisoned: RefCell<Vec<(u8, f32)>>,
    bodies: RefCell<Vec<Body>>, halves: RefCell<Vec<(u8, Gc<Sprite>, Gc<Material>)>>,
    fx: RefCell<Vec<Fx>>, lights: RefCell<Vec<Light>>, light_color: Cell<Color>,
    ignited: Cell<f32>, asleep: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    active: RefCell::new(None), order: RefCell::new(Vec::new()), lighter: Cell::new(None),
    armor: RefCell::new(Vec::new()), graced: RefCell::new(Vec::new()), pact: RefCell::new(Vec::new()), claimed: RefCell::new(Vec::new()),
    grace_armed: Cell::new(false), meeting: Cell::new(false), poisoned: RefCell::new(Vec::new()), bodies: RefCell::new(Vec::new()), halves: RefCell::new(Vec::new()),
    fx: RefCell::new(Vec::new()), lights: RefCell::new(Vec::new()), light_color: Cell::new(Color::WHITE), ignited: Cell::new(-10.0), asleep: Cell::new(false),
});
fn active() -> Option<Rc<Active>> { S.active.borrow().clone() }
pub fn running() -> Option<Being> { S.active.borrow().as_ref().map(|a| a.being) }
pub fn ignited() -> f32 { S.ignited.get() }
/// When the figure struck last.
pub fn struck() -> f32 { active().and_then(|a| a.figure.as_ref().map(|f| f.strike_at.get())).unwrap_or(-10.0) }
/// Bobby keeps the stone angels asleep until the next meeting.
pub fn angels_asleep() -> bool { S.asleep.get() }
pub fn forget_order() { S.order.borrow_mut().clear(); }

/// A new round, or the world goes: nothing stays.
pub fn reset() {
    let a = S.active.borrow_mut().take();
    if let Some(a) = a { destroy(&a); }
    for l in [&S.armor, &S.graced, &S.pact, &S.claimed, &S.order] { l.borrow_mut().clear(); }
    S.lighter.set(None);
    S.grace_armed.set(false);
    S.meeting.set(false);
    S.asleep.set(false);
    S.poisoned.borrow_mut().clear();
    S.bodies.borrow_mut().clear();
    S.halves.borrow_mut().clear();
    for r in S.fx.take().iter().map(|f| f.r.get()).chain(S.lights.take().iter().map(|l| l.r.get())) { if r.alive() { UObject::Destroy(r.gameObject()); } }
}
fn destroy(a: &Active) {
    for r in [a.r.get(), a.glow.get(), a.wings.get()] { if r.alive() { UObject::Destroy(r.gameObject()); } }
}

/// Host: candle `k` of the ritual (0 to 4, as C# counts the tips) was lit by this player.
pub fn candle_lit(k: usize, who: u8) {
    if options::SUMMONING.sel() == 2 { return; }
    const NUMBER: [u8; 5] = [1, 4, 2, 5, 3];
    if let Some(&n) = NUMBER.get(k) { let mut o = S.order.borrow_mut(); if !o.contains(&n) { o.push(n); } }
    S.lighter.set(Some(who));
}

// ---------------------------------------------------------------------------------------------- the summoning

/// Host: all five burn.
pub fn host_start() {
    let who = S.lighter.get();
    let lighter = now::players().into_iter().find(|p| Some(p.PlayerId()) == who);
    let order = S.order.borrow().clone();
    let being = rules::pick(options::SUMMONING.sel(), &order, who.is_some_and(book::has_read), lighter.is_some_and(impostor), |n| Random::Range_Int32_Int32(0, n as i32) as usize);
    let summoner = who.unwrap_or(NOBODY);
    net::tell(SUB_SUMMON, |w| { w.Write_Byte(being as u8); w.Write_Byte(summoner); });
    start_summon(being, summoner);
    host_effects(being, summoner);
}
pub fn being_sprite(b: Being) -> Sprite {
    if b == Being::ShadowPact { return Sprite::NULL; }
    let mut key = KEYS[b as usize];
    if b == Being::Ghost && !SEASON.has("hw2026.villa_summon.summon_ghost.png") { key = "bobby"; }
    let file = format!("hw2026.villa_summon.summon_{key}.png");
    SEASON.made(&format!("{file}#being"), || {
        let t = SEASON.texture(&file).live()?;
        Some(art::cut(t, art::whole(t), v2(0.5, 0.03), t.height() as f32 / 2.6))
    })
}
fn start_summon(being: Being, summoner: u8) {
    let Some(r) = ritual::ritual().filter(|r| r.root.alive()) else { return };
    if let Some(a) = S.active.borrow_mut().take() { destroy(&a); }
    let now = engine::time();
    S.ignited.set(now);
    let (root, layer) = (r.root.get(), r.layer);
    let glow = thing(root, layer, "SummonGlow", ritual::floor_glow(), v3(AT.x, AT.y, place::FLOOR_Z - 1.5));
    glow.transform().set_localScale(v3(ritual::SCALE, ritual::SCALE, 1.0));
    glow.set_color(glow_of(being).alpha(0.0));
    let feet = AT + v2(0.0, -0.2);
    let body = thing(root, layer, "SummonBeing", being_sprite(being), v3(feet.x, feet.y, depth(feet.y)));
    body.set_color(if being == Being::Ghost { Color::new(0.8, 0.9, 1.0, 0.75) } else { Color::WHITE });
    let figure = Figure::start(being, KEYS[being as usize], body);
    let wings = Held::new(SpriteRenderer::NULL);
    let kills = if being.is_demon() { Random::Range_Int32_Int32(2, 4) as u32 } else { 0 };
    if being == Being::Bobby { S.asleep.set(true); }
    if being == Being::Castiel { wings.set(castiel_entrance(root, layer)); }
    play_voice(if being == Being::ShadowPact { "ghost" } else { KEYS[being as usize] });
    if now::me().is_some_and(|m| m.PlayerId() == summoner) && being != Being::Ghost { toast(&format!("You summoned {}.", NAMES[being as usize])); }
    info!("[Halloween/Villa] summoning: {}{}", NAMES[being as usize], if figure.is_some() { " (figure)" } else { "" });
    *S.active.borrow_mut() = Some(Rc::new(Active { being, at: now, r: Gc::new(body), glow: Gc::new(glow), wings, figure, kills: Cell::new(kills), next_kill: Cell::new(now + 1.2), next_fire: Cell::new(0.0) }));
}
fn play_voice(key: &str) {
    let clip = sound::clip(&format!("summon_{key}"), || sound::summon_pcm(key));
    let vol = now::me().map_or(1.0, |m| (1.15 - (m.GetTruePosition() - AT).magnitude() / 18.0).clamp(0.0, 1.0));
    if clip.alive() && vol > 0.05 { common::assets::play(clip, vol); }
}

pub fn tick() {
    let now = engine::time();
    meeting_tick();
    body_tick(now);
    fx_tick(now);
    lights_tick(now);
    host_poison(now);
    if !S.armor.borrow().is_empty() { kill_check::watch("the armour"); }
    let Some(a) = active() else { return };
    let t = now - a.at;
    let dur = if a.being == Being::Ghost { GHOST_SECS } else { SECS };
    let (rise, sink) = (t.clamp(0.0, 1.0), (t - dur).clamp(0.0, 1.0));
    let r = a.r.get();
    if let Some(f) = &a.figure {
        f.tick(r, now, t, dur);
        if t < dur && f.spark(now, t) {
            let at = AT + v2(rand(-0.8, 0.8), rand(-0.35, 0.3));
            spawn(spark(), at, v2(rand(-0.25, 0.25), rand(0.8, if t < 1.4 { 3.2 } else { 1.5 })), Color::lerp(glow_of(a.being), Color::WHITE, 0.35), 0.0, 1.1, false);
        }
    } else if r.alive() {
        r.transform().set_localScale(v3(1.0, (rise * (1.0 - sink)).max(0.01), 1.0));
        let bob = if matches!(a.being, Being::Mephisto | Being::Ghost | Being::Bobby) { 0.08 * (t * 2.2).sin() } else { 0.0 };
        let feet = AT + v2(0.0, -0.2 + bob);
        r.transform().set_localPosition(v3(feet.x, feet.y, depth(AT.y - 0.2)));
    }
    if a.glow.alive() { a.glow.set_color(glow_of(a.being).alpha((0.7 + 0.3 * (t * 6.0).sin()) * rise * (1.0 - sink))); }
    if a.wings.get().alive() { a.wings.get().set_color(Color::new(0.0, 0.0, 0.0, 0.55 * (t / 0.6).clamp(0.0, 1.0) * ((2.6 - t) / 0.8).clamp(0.0, 1.0))); }
    fire(&a, now, t, dur);
    if now::am_host() && a.kills.get() > 0 && t > 1.0 && t < dur && now >= a.next_kill.get() {
        a.next_kill.set(now + 0.25);
        demon_kill(&a);
    }
    if t > dur + 1.0 { end(); }
}
fn end() {
    let Some(a) = S.active.borrow_mut().take() else { return };
    destroy(&a);
    if let Some(r) = ritual::ritual() { r.all_out(); }
    forget_order();
    sound::WHOOSH.play(0.4);
}
/// Flames under Diablo and Baal (still pictures only), stormfire around Cthulhu.
fn fire(a: &Active, now: f32, t: f32, dur: f32) {
    if now < a.next_fire.get() { return; }
    if a.figure.is_none() && matches!(a.being, Being::Diablo | Being::Baal) {
        a.next_fire.set(now + 0.12);
        spawn(puff(), AT + v2(rand(-0.6, 0.6), rand(-0.3, 0.2)), v2(0.0, 0.9), Color::new(1.0, 0.45, 0.1, 0.8), 0.0, 1.2, false);
    }
    if a.being != Being::Cthulhu { return; }
    if a.figure.is_none() {
        a.next_fire.set(now + 0.4);
        storm(AT + v2(rand(-0.6, 0.6), rand(-0.2, 0.2)));
    } else if t < dur {
        a.next_fire.set(now + rand(0.5, 0.9));
        let w = rand(-0.6, 0.45);
        let side = if Random::value() < 0.5 { -1.0 } else { 1.0 };
        storm(AT + v2(side * STAR.x * 1.12 * w.cos(), STAR.y * 1.12 * w.sin() + 0.35));
    }
}
fn storm(at: Vector2) {
    let file = "hw2026.villa_summon.summon_cthulhu_fire.png";
    let s = SEASON.made(&format!("{file}#fire"), || { let t = SEASON.texture(file).live()?; Some(art::cut(t, art::whole(t), v2(0.5, 0.5), t.height() as f32 / 1.8)) });
    spawn(s, at + v2(0.0, 0.5), Vector2::ZERO, Color::WHITE, 0.0, 0.32, false);
}

// ---------------------------------------------------------------------------------------------- what the host does

fn living() -> Vec<PlayerControl> { now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead() && !d.Disconnected())).collect() }
fn host_effects(being: Being, summoner: u8) {
    let alive = living();
    let crew: Vec<PlayerControl> = alive.iter().copied().filter(|p| !impostor(*p)).collect();
    match being {
        Being::Ghost => {
            if options::UNREAD_SUMMON.sel() == 0 && alive.iter().any(|p| p.PlayerId() == summoner) { host_kill(summoner, GHOST); }
        }
        Being::Tyrael => host_bless(0, &crew),
        Being::Castiel => host_bless(1, &crew),
        Being::Bobby => (),
        Being::ShadowPact => {
            let Some(caller) = alive.iter().copied().find(|p| p.PlayerId() == summoner && impostor(*p)) else { return };
            let first = !S.claimed.borrow().contains(&summoner);
            if first { S.claimed.borrow_mut().push(summoner); host_bless(2, &[caller]); }
            else { tell_victim(summoner, PACT_REFUSED); pact_refused(summoner); }
        }
        _ => host_bless(0, &alive.iter().copied().filter(|p| impostor(*p)).collect::<Vec<_>>()),
    }
}
fn tell_victim(who: u8, kind: u8) { net::tell(SUB_VICTIM, |w| { w.Write_Byte(who); w.Write_Byte(kind); }); }
fn demon_kill(a: &Active) {
    for p in living() {
        if a.kills.get() == 0 { return; }
        let id = p.PlayerId();
        if p.inVent() || crate::dixi::protects(p) || (p.GetTruePosition() - AT).magnitude() > DEMON_REACH || S.poisoned.borrow().iter().any(|x| x.0 == id) { continue; }
        a.kills.set(a.kills.get() - 1);
        if S.pact.borrow().contains(&id) {
            tell_victim(id, PACT_SPENT);
            pact_spent(id);
        } else if a.being == Being::Mephisto {
            S.poisoned.borrow_mut().push((id, engine::time() + POISON_DELAY));
            tell_victim(id, POISONED);
            mark_poisoned(id);
        } else {
            host_kill(id, if a.being == Being::Cthulhu { STORM } else { FIRE });
        }
    }
}
/// The poison works after some seconds, or when a meeting begins.
fn host_poison(now: f32) {
    if S.poisoned.borrow().is_empty() || !now::am_host() { return; }
    let meeting = MeetingHud::Instance().alive();
    let due: Vec<u8> = {
        let mut l = S.poisoned.borrow_mut();
        let due = l.iter().filter(|x| meeting || now >= x.1).map(|x| x.0).collect();
        l.retain(|x| !(meeting || now >= x.1));
        due
    };
    for id in due { host_kill(id, POISON); }
}
/// A player dies without a killer: he is his own.
pub fn die(p: PlayerControl) {
    if now::free_play() { p.MurderPlayer(p, MurderResultFlags::Succeeded); } else { Helpers::MurderPlayer_PlayerControl_PlayerControl_Boolean(p, p, false); }
}
fn host_kill(id: u8, kind: u8) {
    let Some(p) = living().into_iter().find(|p| p.PlayerId() == id) else { return };
    tell_victim(id, kind);
    note_victim(id, kind);
    mark_victim(id, kind);
    let how = match kind { FIRE => "fire", POISON => "poison", STORM => "stormfire", _ => "ghost" };
    match guard(|| die(p)) {
        Ok(()) => info!("[Halloween/Villa] summoning: {} killed with {how}", common::people::name(p)),
        Err(e) => warning!("[Halloween/Villa] summon kill failed: {e}"),
    }
}
/// 0 armour until the next meeting, 1 grace against the next vote, 2 the pact.
fn host_bless(kind: u8, who: &[PlayerControl]) {
    let ids: Vec<u8> = who.iter().map(|p| p.PlayerId()).collect();
    net::tell(SUB_BLESSING, |w| { w.Write_Byte(kind); w.Write_Byte(ids.len() as u8); for id in &ids { w.Write_Byte(*id); } });
    apply_blessing(kind, &ids);
}
pub fn apply_blessing(kind: u8, ids: &[u8]) {
    let list = match kind { 0 => &S.armor, 1 => &S.graced, 2 => &S.pact, _ => return };
    for id in ids { let mut l = list.borrow_mut(); if !l.contains(id) { l.push(*id); } }
    // on every PC: any of them may be the killer
    if kind == 0 && !ids.is_empty() { kill_check::ensure("the armour (blessing)", false); }
    if !now::me().is_some_and(|m| ids.contains(&m.PlayerId())) { return; }
    bless_lights(kind);
    toast(match kind { 0 => "A blessing armours you until the next meeting.", 1 => "Castiel's grace will shield you from the next vote.", _ => "The Shadow Pact shields you from one demonic attack until the next meeting." });
}

fn is_me(id: u8) -> bool { now::me().is_some_and(|m| m.PlayerId() == id) }
fn pact_refused(id: u8) { if is_me(id) { toast("The pact can only be claimed once per game."); } }
fn pact_spent(id: u8) {
    S.pact.borrow_mut().retain(|x| *x != id);
    figure_strike(id);
    if is_me(id) { toast("The Shadow Pact absorbed a demonic attack. Its protection is spent."); }
}
fn player(id: u8) -> Option<PlayerControl> { now::players().into_iter().find(|p| p.PlayerId() == id) }
fn figure_strike(id: u8) -> (f32, f32) {
    let now = engine::time();
    let (Some(a), Some(p), Some(r)) = (active(), player(id), ritual::ritual()) else { return (now, now) };
    match &a.figure { Some(f) if r.root.alive() => f.strike(p.GetTruePosition(), a.at, r.root.get(), r.layer), _ => (now, now) }
}
fn mark_poisoned(id: u8) {
    let Some(p) = player(id) else { return };
    figure_strike(id);
    for r in p.gameObject().all_in_children::<SpriteRenderer>(false).iter() { if r.alive() { r.set_color(Color::lerp(r.color(), Color::rgb(0.6, 1.0, 0.5), 0.35)); } }
    if is_me(id) { toast("Mephisto's poison burns in your veins..."); }
}
/// Before he dies: how his body will look.
fn note_victim(id: u8, kind: u8) {
    let now = engine::time();
    let (hit, smoke) = if kind == POISON { (now, now) } else { figure_strike(id) };
    { let mut l = S.bodies.borrow_mut(); l.retain(|b| b.who != id); l.push(Body { who: id, kind, at: now, hit, smoke }); }
    if kind == GHOST { if let Err(e) = guard(|| capture_half(id)) { warning!("[Halloween/Villa] top half failed: {e}"); } }
    if kind == STORM && !active().is_some_and(|a| a.figure.is_some()) { if let Some(p) = player(id) { storm(p.GetTruePosition()); } }
}
/// The scene of the being on the victim's screen, and he counts as taken by a demon.
fn mark_victim(id: u8, kind: u8) {
    let scene = match kind { POISON => "mephisto", GHOST => "ghost", STORM => "cthulhu", _ => if running() == Some(Being::Baal) { "baal" } else { "diablo" } };
    demon::took_with(id, &format!("summon_{scene}"));
}

// ---------------------------------------------------------------------------------------------- bodies

/// The upper half of the victim of the ghost, for later beside the body.
fn capture_half(id: u8) {
    let Some(body) = player(id).and_then(|p| p.cosmetics().live()).and_then(|c| c.currentBodySprite().BodySprite().live()) else { return };
    let Some(s) = body.sprite().live() else { return };
    let r = s.textureRect();
    let top = Sprite::Create_Texture2D_Rect_Vector2_Single(s.texture(), Rect::new(r.x, r.y + r.height * 0.45, r.width, r.height * 0.55), v2(0.5, 0.1), s.pixelsPerUnit());
    game::keep(top);
    let m = Material::new_Material(body.material());
    let mut l = S.halves.borrow_mut();
    l.retain(|h| h.0 != id);
    l.push((id, Gc::new(top), Gc::new(m)));
}
fn body_tick(now: f32) {
    if !S.bodies.borrow().iter().any(|b| now >= b.hit) { return; }
    let found: Vec<DeadBody> = UObject::find_all::<DeadBody>(false).iter().filter(|b| b.alive()).collect();
    let due: Vec<Body> = {
        let mut l = S.bodies.borrow_mut();
        let all = std::mem::take(&mut *l);
        let (due, rest): (Vec<Body>, Vec<Body>) = all.into_iter().partition(|b| now >= b.hit && found.iter().any(|d| d.ParentId() == b.who));
        *l = rest.into_iter().filter(|b| now - b.at <= 6.0 || now < b.hit).collect();
        due
    };
    for b in due {
        let Some(d) = found.iter().copied().find(|d| d.ParentId() == b.who) else { continue };
        if let Err(e) = guard(|| dress_body(d, &b, now)) { warning!("[Halloween/Villa] body look failed: {e}"); }
    }
}
fn dress_body(body: DeadBody, b: &Body, now: f32) {
    let tint = |c: Color| for r in body.gameObject().all_in_children::<SpriteRenderer>(false).iter() { if r.alive() { r.set_color(c.alpha(r.color().a)); } };
    let at = body.transform().position().xy();
    match b.kind {
        FIRE | STORM => {
            tint(Color::rgb(0.2, 0.16, 0.14));
            for i in 0..10 {
                spawn(puff(), at + v2(rand(-0.3, 0.3), 0.1), v2(rand(-0.1, 0.1), 0.5), Color::new(0.25, 0.25, 0.25, 0.7), (b.smoke - now).max(0.0) + i as f32 * 0.35, 2.5, false);
            }
        }
        POISON => tint(Color::rgb(0.55, 0.9, 0.45)),
        GHOST => {
            let half = S.halves.borrow().iter().find(|h| h.0 == b.who).map(|h| (h.1.get(), h.2.get()));
            let Some((top, material)) = half.filter(|h| h.0.alive()) else { return };
            let go = GameObject::named("SplitTop");
            go.set_layer(body.gameObject().layer());
            let t = go.transform();
            t.SetParent_Transform_Boolean(body.transform(), false);
            t.set_localPosition(v3(0.62, 0.05, -0.0005));
            t.set_localRotation(Quaternion::euler_z(-78.0));
            let r = go.add::<SpriteRenderer>();
            r.set_sprite(top);
            if material.alive() { r.set_material(material); }
            if let Some(d) = player(b.who).and_then(now::data) { PlayerMaterial::SetColors(d.DefaultOutfit().ColorId(), r); }
        }
        _ => (),
    }
}

// ---------------------------------------------------------------------------------------------- sparks and lights

fn rand(a: f32, b: f32) -> f32 { a + (b - a) * Random::value() }
fn round(key: &str, size: i32, alpha: fn(f32) -> f32) -> Sprite {
    let mid = size as f32 / 2.0;
    painted(key, size, size, v2(0.5, 0.5), PPM, move |x, y| {
        let d = (x as f32 - mid).hypot(y as f32 - mid) / mid;
        Color::new(1.0, 1.0, 1.0, alpha(d))
    })
}
fn puff() -> Sprite { round("puff", 48, |d| (1.0 - d).clamp(0.0, 1.0).powi(2)) }
fn spark() -> Sprite { round("spark", 12, |d| (1.2 - d).clamp(0.0, 1.0)) }
fn wings() -> Sprite {
    painted("wings", 672, 352, v2(0.5, 0.2), PPM, |x, y| {
        let (u, v) = ((x as f32 - 336.0) / 336.0, y as f32 / 352.0);
        let au = u.abs();
        if au < 0.08 { return CLEAR; }
        let top = 0.35 + 0.6 * (((au - 0.08) / 0.92).clamp(0.0, 1.0) * core::f32::consts::PI * 0.85).sin() * (1.0 - au * 0.35);
        let feathers = 0.12 + 0.25 * au + 0.06 * (au * 26.0).sin().abs();
        if v > top || v < feathers { return CLEAR; }
        Color::new(0.0, 0.0, 0.0, ((top - v) * 12.0).clamp(0.0, 1.0) * ((v - feathers) * 12.0).clamp(0.0, 1.0))
    })
}
fn spawn(s: Sprite, at: Vector2, v: Vector2, color: Color, delay: f32, life: f32, falls: bool) {
    let Some(r) = ritual::ritual().filter(|r| r.root.alive() && s.alive()) else { return };
    let sr = thing(r.root.get(), r.layer, "SummonFx", s, v3(at.x, at.y, depth(at.y - 2.0)));
    sr.set_color(color.alpha(0.0));
    S.fx.borrow_mut().push(Fx { r: Gc::new(sr), born: engine::time() + delay, v, life, color, falls });
}
fn fx_tick(now: f32) {
    if S.fx.borrow().is_empty() { return; }
    let dt = engine::delta_time();
    S.fx.borrow_mut().retain(|f| {
        if !f.r.alive() { return false; }
        let t = now - f.born;
        if t < 0.0 { return true; }
        if t > f.life { UObject::Destroy(f.r.gameObject()); return false; }
        let v = if f.falls { v2(f.v.x, f.v.y - 4.0 * t) } else { f.v };
        let tr = f.r.transform();
        let p = tr.localPosition();
        tr.set_localPosition(v3(p.x + v.x * dt, p.y + v.y * dt, p.z));
        let a = (t / 0.1).clamp(0.0, 1.0) * ((f.life - t) / (f.life * 0.6)).clamp(0.0, 1.0);
        f.r.set_color(f.color.alpha(f.color.a * a));
        let size = if f.falls { 1.0 } else { 1.0 + t * 0.8 };
        tr.set_localScale(v3(size, size, 1.0));
        true
    });
}
/// Castiel comes with a flicker, sparks from the candles of the house and the shadow of wings.
fn castiel_entrance(root: GameObject, layer: i32) -> SpriteRenderer {
    if let Some(w) = world::world() {
        w.flicker(2.6);
        for at in w.candle_places().into_iter().filter(|p| (*p - AT).magnitude() <= 9.0) {
            for i in 0..12 {
                spawn(spark(), at + v2(0.0, 1.2), v2(rand(-1.6, 1.6), rand(-0.4, 1.8)), Color::rgb(1.0, 0.9, 0.55), 0.55 + i as f32 * 0.02, 0.8, true);
            }
        }
    }
    let r = thing(root, layer, "CastielWings", wings(), v3(AT.x, AT.y + 2.7, depth(AT.y - 3.0)));
    r.set_color(Color::new(0.0, 0.0, 0.0, 0.0));
    r
}
/// Lights that fly from the circle to the one who is blessed.
fn bless_lights(kind: u8) {
    let (Some(me), Some(r)) = (now::me(), ritual::ritual().filter(|r| r.root.alive())) else { return };
    S.light_color.set(glow_of(match kind { 2 => Being::ShadowPact, 1 => Being::Castiel, _ => running().unwrap_or(Being::Tyrael) }));
    let at = me.GetTruePosition();
    let dir = AT - at;
    let far = dir.magnitude().min(6.0);
    let from = if far < 0.05 { at } else { at + dir * (far / dir.magnitude()) };
    let now = engine::time();
    for i in 0..9 {
        let sr = thing(r.root.get(), r.layer, "BlessLight", puff(), v3(at.x, at.y, depth(at.y - 2.0)));
        sr.set_color(Color::new(1.0, 1.0, 1.0, 0.0));
        S.lights.borrow_mut().push(Light { r: Gc::new(sr), born: now + 0.9 + i as f32 * 0.09, from: from + v2(0.0, 0.9), bend: v2(rand(-1.3, 1.3), rand(0.2, 1.5)) });
    }
}
fn lights_tick(now: f32) {
    if S.lights.borrow().is_empty() { return; }
    let me = now::me();
    let color = S.light_color.get();
    S.lights.borrow_mut().retain(|l| {
        if !l.r.alive() { return false; }
        let t = (now - l.born) / 0.8;
        let Some(me) = me.filter(|_| t <= 1.45) else { UObject::Destroy(l.r.gameObject()); return false };
        if t < 0.0 { return true; }
        let to = me.GetTruePosition() + v2(0.0, 0.45);
        let u = t.clamp(0.0, 1.0);
        let u = u * u * (3.0 - 2.0 * u);
        let p = l.from + (to - l.from) * u + l.bend * (4.0 * u * (1.0 - u) * 0.6);
        let end = ((t - 1.0) / 0.45).clamp(0.0, 1.0);
        let size = if end > 0.0 { 0.7 + 2.6 * end } else { 0.55 };
        let tr = l.r.transform();
        tr.set_localPosition(v3(p.x, p.y, depth(p.y - 2.0)));
        tr.set_localScale(v3(size, size, 1.0));
        l.r.set_color(color.alpha((t * 6.0).clamp(0.0, 1.0) * if end > 0.0 { 0.35 * (1.0 - end) } else { 0.95 }));
        true
    });
}

// ---------------------------------------------------------------------------------------------- meetings end it

fn meeting_tick() {
    let meeting = frame::meeting();
    if meeting && !S.meeting.get() {
        S.armor.borrow_mut().clear();
        S.pact.borrow_mut().clear();
        S.grace_armed.set(!S.graced.borrow().is_empty());
        S.asleep.set(false);
        if running().is_some() { end(); }
        book::close();
    }
    if !meeting && S.meeting.get() && S.grace_armed.get() { S.graced.borrow_mut().clear(); S.grace_armed.set(false); }
    S.meeting.set(meeting);
}

// Castiel's grace: the vote does not take him.
patch! { GRACE = MeetingHud::M_RpcVotingComplete, (this: MeetingHud, states: Arr<MeetingHud_VoterState>, exiled: NetworkedPlayerInfo, tie: bool); while { !S.graced.borrow().is_empty() } prefix @HIGH {
    if exiled.is_null() || exiled.IsDead() || ritual::ritual().is_none() { return Run; }
    let id = exiled.PlayerId();
    if !S.graced.borrow().contains(&id) { return Run; }
    info!("[Halloween/Villa] summoning: Castiel's grace kept {} in the game (host)", exiled.PlayerName().to_string());
    S.graced.borrow_mut().retain(|x| *x != id);
    exiled = NetworkedPlayerInfo::NULL;
    tie = false;
    Run
} }
// Mephisto's poison works before a meeting that somebody else calls.
patch! { POISON_FIRST = PlayerControl::M_StartMeeting, (this: PlayerControl, target: NetworkedPlayerInfo); while { !S.poisoned.borrow().is_empty() } prefix @LAST {
    if this.alive() && !MeetingHud::Instance().alive() && alive_player(this) && now::am_host() {
        let reporter = this.PlayerId();
        let due: Vec<u8> = S.poisoned.borrow().iter().map(|x| x.0).filter(|id| *id != reporter).collect();
        S.poisoned.borrow_mut().retain(|x| x.0 == reporter);
        for id in due { if let Err(e) = guard(|| host_kill(id, POISON)) { warning!("[Halloween/Villa] poison before meeting failed: {e}"); } }
    }
    Run
} }

// ---------------------------------------------------------------------------------------------- the armour

fn armored(id: u8) -> bool { S.armor.borrow().contains(&id) }
/// The armour of `target` stopped a kill; `show`: the killer is here.
fn break_armor(target: PlayerControl, show: bool) {
    let id = target.PlayerId();
    S.armor.borrow_mut().retain(|x| *x != id);
    net::tell(SUB_ARMOR, |w| w.Write_Byte(id));
    if show {
        target.ShowFailedMurder();
        toast("A blessing armoured your target. The armour is broken now.");
    }
    info!("[Halloween/Villa] summoning: the armour stopped a kill on {}", common::people::name(target));
}
/// A sheriff who would die himself does not break the armour.
fn counts_as_attempt(killer: PlayerControl, target: PlayerControl) -> bool {
    let sheriff = Sheriff::sheriff();
    if !sheriff.alive() || !killer.same(sheriff) { return true; }
    (Helpers::isEvil(target) && Sheriff::canKillNeutrals()) || Helpers::isKiller(target)
}
patch_tor! { ATTEMPT = tor::Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, block_rewind: bool, ignore_blank: bool, ignore_dead: bool, ignore_medic: bool) -> (result: Attempt);
    while { !S.armor.borrow().is_empty() } postfix @LOW {
    if result != Attempt::PerformKill && result != Attempt::DelayVampireKill { return; }
    if !killer.alive() || !target.alive() || killer.same(target) || !armored(target.PlayerId()) || !counts_as_attempt(killer, target) { return; }
    break_armor(target, now::me().is_some_and(|m| m.same(killer)));
    result = Attempt::BlankKill;
} }
patch_tor! { CHECK = tor::Helpers::M_checkArmored, (target: PlayerControl, break_shield: bool, show_shield: bool, additional: bool) -> (result: bool);
    while { !S.armor.borrow().is_empty() } postfix {
    if result || !target.alive() || !additional || !armored(target.PlayerId()) { return; }
    if break_shield {
        let id = target.PlayerId();
        S.armor.borrow_mut().retain(|x| *x != id);
        net::tell(SUB_ARMOR, |w| w.Write_Byte(id));
        info!("[Halloween/Villa] summoning: the armour stopped a kill on {} (armour check)", common::people::name(target));
    }
    if show_shield { target.ShowFailedMurder(); }
    result = true;
} }
/// The kill button when the patches on the kill check are lost and cannot be set again: then the button holds the kill itself.
fn click(b: KillButton) {
    if !season::kill_gate::click_counts(b) { return; }
    let (Some(me), Some(target)) = (now::me(), b.currentTarget().live()) else { return };
    if target.same(me) || !armored(target.PlayerId()) { return; }
    kill_check::ensure("the armour (kill button)", false);
    if !kill_check::lost() { return; }
    warning!("[Halloween/Villa] armour: the kill check could not be set again, the kill button holds the kill");
    break_armor(target, true);
    b.set_currentTarget(PlayerControl::NULL);
    me.SetKillTimer(GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown());
}
patch! { CLICK = KillButton::M_DoClick, (this: KillButton); while { !S.armor.borrow().is_empty() } prefix @FIRST { click(this); Run } }

// ---------------------------------------------------------------------------------------------- messages

fn summon_told(_: u8, m: MessageReader, from: PlayerControl) {
    let (being, summoner) = (m.ReadByte() as usize, m.ReadByte());
    let Some(r) = ritual::ritual().filter(|_| being < rules::ALL.len()) else { return };
    if !net::require_host(from, "Hollowmere.Summon") { return; }
    for k in 0..5 { r.set_lit(k, true); }
    start_summon(rules::ALL[being], summoner);
}
fn victim_told(_: u8, m: MessageReader, from: PlayerControl) {
    let (id, kind) = (m.ReadByte(), m.ReadByte());
    if ritual::ritual().is_none() || !net::require_host(from, "Hollowmere.SummonVictim") { return; }
    match kind {
        POISONED => mark_poisoned(id),
        PACT_SPENT => pact_spent(id),
        PACT_REFUSED => pact_refused(id),
        FIRE..=STORM => { note_victim(id, kind); mark_victim(id, kind); }
        _ => (),
    }
}
fn blessing_told(_: u8, m: MessageReader, from: PlayerControl) {
    let kind = m.ReadByte();
    let n = m.ReadByte();
    let ids: Vec<u8> = (0..n).map(|_| m.ReadByte()).collect();
    if ritual::ritual().is_none() || !net::require_host(from, "Hollowmere.Blessing") { return; }
    apply_blessing(kind, &ids);
}
fn armor_told(_: u8, m: MessageReader, from: PlayerControl) {
    let id = m.ReadByte();
    if !from.alive() || (from.PlayerId() != id && !common::net::is_host(from) && !ports::outbreak_runs() && !season::kill_gate::may_kill(from)) {
        warning!("[Halloween/Villa] summoning: broken armour of {id} reported by {} ignored", common::people::name(from));
        return;
    }
    if !armored(id) { return; }
    S.armor.borrow_mut().retain(|x| *x != id);
    if is_me(id) { toast("Your armour stopped an attack. It is broken now."); }
}
pub fn start() {
    net::on(SUB_SUMMON, summon_told);
    net::on(SUB_VICTIM, victim_told);
    net::on(SUB_BLESSING, blessing_told);
    net::on(SUB_ARMOR, armor_told);
}

pub use season::toast::show as toast;
use season::toast as line;
pub fn gone() {
    reset();
    line::gone();
}

/// A kill attempt as TOR makes it, of the local player on the nearest other one.
#[cfg(debug_assertions)]
pub fn test_attempt() -> String {
    let Some(me) = now::me() else { return "no player".into() };
    let near = living().into_iter().filter(|p| !p.same(me))
        .min_by(|a, b| (a.GetTruePosition() - me.GetTruePosition()).sqr_magnitude().total_cmp(&(b.GetTruePosition() - me.GetTruePosition()).sqr_magnitude()));
    let Some(target) = near else { return "nobody".into() };
    let before = armored(target.PlayerId());
    let result = Helpers::checkMuderAttempt(me, target, false, false, false, false);
    format!("armoured {before}, attempt on {} gives {}, armoured after {}", common::people::name(target), result.0, armored(target.PlayerId()))
}
#[cfg(debug_assertions)]
pub fn state() -> String {
    format!("running {:?} order {:?} armor {:?} graced {:?} pact {:?} poisoned {}", running(), S.order.borrow(), S.armor.borrow(), S.graced.borrow(), S.pact.borrow(), S.poisoned.borrow().len())
}
