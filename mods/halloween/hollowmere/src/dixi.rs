//! The portable toilet of the crew camp (C# HollowmereWorld.Dixi): one hides in it, unseen and safe, for a while. Everybody checks
//! what the others say about themselves (where they stand, for how long).
use crate::{net, options};
use atlas_base::uses::Spot;
use atlas_base::{art, props, uses};
use atlas_base::prelude::*;
use std::rc::Rc;

const SUB: u8 = 40;
const REACH: f32 = 0.9;
const DOOR_OPEN: f32 = 0.55;
const HOLD_RANGE: f32 = 2.5;
const LIMIT_GRACE: f32 = 2.0;
const WAIT_GRACE: f32 = 4.0;
const NOBODY: u8 = u8::MAX;
const LIMITS: [f32; 7] = [10.0, 15.0, 20.0, 30.0, 45.0, 60.0, 0.0];

struct Cabin { at: Vector2, spot: Spot, r: Gc<SpriteRenderer>, closed: Gc<Sprite>, open: Held<Sprite>, inside: Cell<bool>, entered: Cell<f32>, ready: Cell<f32>, shut_at: Cell<f32> }
struct State {
    cabin: RefCell<Option<Rc<Cabin>>>,
    /// Who sits in there, since when; who came out when.
    hiders: RefCell<Vec<(u8, f32)>>, left: RefCell<Vec<(u8, f32)>>,
    /// The target of the murder that was just refused.
    blocked: Cell<u8>, peephole: Held<GameObject>, peep: Held<Sprite>,
}
static S: MainCell<State> = MainCell::new(State { cabin: RefCell::new(None), hiders: RefCell::new(Vec::new()), left: RefCell::new(Vec::new()),
    blocked: Cell::new(NOBODY), peephole: Held::new(GameObject::NULL), peep: Held::new(Sprite::NULL) });
fn cabin() -> Option<Rc<Cabin>> { S.cabin.borrow().clone() }
fn on() -> bool { !options::DIXI_HIDE.created() || options::DIXI_HIDE.bool() }
/// Seconds one may stay, 0 as long as one likes.
fn limit() -> f32 { if !options::DIXI_TIME.created() { 20.0 } else { LIMITS[(options::DIXI_TIME.sel().max(0) as usize).min(LIMITS.len() - 1)] } }
fn pause() -> f32 { if options::DIXI_COOLDOWN.created() { options::DIXI_COOLDOWN.num() } else { 30.0 } }
fn hides(id: u8) -> bool { S.hiders.borrow().iter().any(|h| h.0 == id) }
/// Nobody and nothing kills this player now.
pub fn protects(p: PlayerControl) -> bool { p.alive() && on() && hides(p.PlayerId()) && cabin().is_some() }
fn meeting() -> bool { MeetingHud::Instance().alive() || ExileController::Instance().alive() }
fn dead(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| d.IsDead()) }

pub fn start() { net::on(SUB, told); }

pub fn build() {
    gone();
    let Some((_, r, at)) = props::of_kind("dixi").into_iter().next() else { return };
    let at = at + v2(0.0, -0.5);
    let spot = uses::spot(at, REACH, "HIDE", "task_villa_btn_secret.png", press).held().in_front();
    *S.cabin.borrow_mut() = Some(Rc::new(Cabin { at, spot, closed: Gc::new(r.sprite()), r: Gc::new(r), open: Held::new(Sprite::NULL), inside: Cell::new(false),
        entered: Cell::new(0.0), ready: Cell::new(0.0), shut_at: Cell::new(0.0) }));
}
pub fn gone() {
    for p in now::players() { if hides(p.PlayerId()) { pet(p, true); } }
    S.hiders.borrow_mut().clear();
    S.left.borrow_mut().clear();
    S.blocked.set(NOBODY);
    peephole(false);
    let cabin = S.cabin.borrow_mut().take();
    let Some(c) = cabin else { return };
    if c.inside.get() { if let Some(me) = now::me() { me.set_moveable(true); } }
    c.spot.remove();
}

pub fn tick() {
    let Some(c) = cabin() else { return };
    let now = engine::time();
    if !S.hiders.borrow().is_empty() {
        let mut out = Vec::new();
        for p in now::players() {
            let id = p.PlayerId();
            if !hides(id) { continue; }
            if !now::mine(p) {
                if let Some(why) = overstays(&c, p) {
                    info!("[Halloween/Villa] dixi: player {id} out ({why})");
                    out.push(p);
                    continue;
                }
                if p.Visible() { p.set_Visible(false); }
            }
            pet(p, false);
        }
        for p in out { take_out(p.PlayerId(), p); }
    }
    if c.shut_at.get() > 0.0 && now >= c.shut_at.get() {
        c.shut_at.set(0.0);
        door(&c, false);
    }
    let Some(me) = now::me().filter(|m| now::data(*m).is_some()) else { return };
    if c.inside.get() {
        let limit = limit();
        let left = limit - (now - c.entered.get());
        if meeting() || dead(me) || limit > 0.0 && left <= 0.0 || !on() || now - c.entered.get() > 1.0 && (me.GetTruePosition() - c.at).magnitude() > HOLD_RANGE {
            return leave(&c);
        }
        if me.moveable() { me.set_moveable(false); }
        stop(me);
        c.spot.radius(1000.0);
        c.spot.on(true);
        c.spot.ready(true);
        c.spot.label(&if limit > 0.0 { format!("LEAVE {}", left.ceil() as i32) } else { "LEAVE".to_string() });
        return;
    }
    c.spot.radius(REACH);
    let there = on() && !meeting() && !dead(me);
    c.spot.on(there);
    if !there { return; }
    let wait = c.ready.get() - now;
    c.spot.ready(wait <= 0.0);
    c.spot.label(&if wait > 0.0 { format!("WAIT {}", wait.ceil() as i32) } else { "HIDE".to_string() });
}
fn press() {
    let Some(c) = cabin() else { return };
    if c.inside.get() { leave(&c); } else { enter(&c); }
}
fn enter(c: &Cabin) {
    let now = engine::time();
    let Some(me) = now::me().filter(|m| !dead(*m) && now >= c.ready.get()) else { return };
    c.inside.set(true);
    c.entered.set(now);
    me.set_moveable(false);
    stop(me);
    me.NetTransform().RpcSnapTo(c.at);
    S.hiders.borrow_mut().push((me.PlayerId(), now));
    tell(me.PlayerId(), true);
    open_door(c);
    peephole(true);
    crate::sound::CLACK.play(0.7);
    info!("[Halloween/Villa] dixi: hiding (limit {:.0}s)", limit());
}
fn leave(c: &Cabin) {
    if !c.inside.replace(false) { return; }
    c.ready.set(engine::time() + pause());
    if let Some(me) = now::me() {
        me.set_moveable(true);
        S.hiders.borrow_mut().retain(|h| h.0 != me.PlayerId());
        pet(me, true);
        tell(me.PlayerId(), false);
    }
    open_door(c);
    peephole(false);
    crate::sound::CREAK.play(0.6);
    info!("[Halloween/Villa] dixi: out again");
}
fn tell(id: u8, inside: bool) { net::tell(SUB, |w| { w.Write_Byte(id); w.Write_Byte(inside as u8); }); }
fn told(_: u8, r: MessageReader, from: PlayerControl) {
    let (id, inside) = (r.ReadByte(), r.ReadBoolean());
    if !from.alive() || from.PlayerId() != id { return; }
    if inside {
        if let Some(no) = refusal(from) { warning!("[Halloween/Villa] dixi: hiding of player {id} not accepted ({no})"); return; }
        if hides(id) { return; }
        S.hiders.borrow_mut().push((id, engine::time()));
    } else if !take_out(id, from) { return; }
    if let Some(c) = cabin() { open_door(&c); }
}
fn refusal(p: PlayerControl) -> Option<String> {
    let Some(c) = cabin() else { return Some("no toilet here".into()) };
    if !on() { return Some("option off".into()); }
    if now::data(p).is_none_or(|d| d.IsDead()) { return Some("dead".into()); }
    if meeting() { return Some("meeting".into()); }
    let d = (p.GetTruePosition() - c.at).magnitude();
    if d > HOLD_RANGE { return Some(format!("{d:.1} units away")); }
    let id = p.PlayerId();
    if S.left.borrow().iter().any(|l| l.0 == id && engine::time() - l.1 < pause() - WAIT_GRACE) { return Some("cooldown".into()); }
    None
}
fn overstays(c: &Cabin, p: PlayerControl) -> Option<&'static str> {
    if !on() { return Some("option off"); }
    if dead(p) { return Some("dead"); }
    if MeetingHud::Instance().alive() { return Some("meeting"); }
    let id = p.PlayerId();
    let t = S.hiders.borrow().iter().find(|h| h.0 == id).map_or(0.0, |h| engine::time() - h.1);
    let limit = limit();
    if limit > 0.0 && t > limit + LIMIT_GRACE { return Some("time is up"); }
    if t > 1.0 && (p.GetTruePosition() - c.at).magnitude() > HOLD_RANGE { return Some("walked away"); }
    None
}
fn take_out(id: u8, p: PlayerControl) -> bool {
    let was = hides(id);
    S.hiders.borrow_mut().retain(|h| h.0 != id);
    if !was { return false; }
    let mut left = S.left.borrow_mut();
    left.retain(|l| l.0 != id);
    left.push((id, engine::time()));
    drop(left);
    if p.alive() {
        pet(p, true);
        if now::data(p).is_some() && (!dead(p) || now::me().is_some_and(dead)) { p.set_Visible(true); }
    }
    true
}

fn stop(p: PlayerControl) { if let Some(b) = p.MyPhysics().live().and_then(|m| m.body().live()) { b.set_velocity(Vector2::ZERO); } }
fn pet(p: PlayerControl, shown: bool) {
    let Some(pet) = p.cosmetics().live().and_then(|c| c.currentPet().live()) else { return };
    for r in pet.all_in_children::<Renderer>(true).iter() { if r.alive() && r.enabled() != shown { r.set_enabled(shown); } }
}
fn open_door(c: &Cabin) { if door(c, true) { c.shut_at.set(engine::time() + DOOR_OPEN); } }
fn door(c: &Cabin, open: bool) -> bool {
    let (r, closed) = (c.r.get(), c.closed.get());
    if !r.alive() || !closed.alive() { return false; }
    if open && !c.open.get().alive() {
        let tex = crate::res::texture("hw2026.villa_extra.dixi_open.png");
        if !tex.alive() { return false; }
        let (rect, pivot) = (closed.rect(), closed.pivot());
        let s = art::cut(tex, art::whole(tex), v2(pivot.x / rect.width, pivot.y / rect.height), tex.height() as f32 / (closed.bounds().extents.y * 2.0).max(0.01));
        game::keep(s);
        c.open.set(s);
    }
    r.set_sprite(if open { c.open.get() } else { closed });
    true
}
/// Black around a small round hole: one looks out through the vent.
fn peephole(shown: bool) {
    let have = S.peephole.get();
    if have.alive() { UObject::Destroy(have); }
    S.peephole.set(GameObject::NULL);
    if !shown { return; }
    let Some(hud) = now::hud() else { return };
    if !S.peep.get().alive() {
        let tex = common::ui::paint_colors(480, 480, |x, y| {
            let d = (v2(x, y) - v2(240.0, 240.0)).magnitude();
            Color::new(6.0 / 255.0, 8.0 / 255.0, 14.0 / 255.0, ((d - 16.0) / 8.0).clamp(0.0, 1.0))
        });
        let s = art::cut(tex, art::whole(tex), v2(0.5, 0.5), 160.0);
        game::keep(s);
        S.peep.set(s);
    }
    let go = GameObject::named("DixiPeephole");
    go.set_layer(5);
    let t = go.transform();
    t.SetParent_Transform_Boolean(hud.transform(), false);
    t.set_localPosition(v3(0.0, 0.0, 5.0));
    t.set_localScale(v3(5.0, 5.0, 1.0));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(S.peep.get());
    r.set_sortingOrder(-5);
    S.peephole.set(go);
}

/// A dummy is put into the toilet and murdered: it has to live.
#[cfg(debug_assertions)]
pub fn test_kill() -> String {
    let Some(me) = now::me() else { return "no player".into() };
    let Some(dummy) = now::players().into_iter().find(|p| !p.same(me) && !dead(*p)) else { return "no dummy".into() };
    S.hiders.borrow_mut().push((dummy.PlayerId(), engine::time()));
    let protected = protects(dummy);
    me.MurderPlayer(dummy, MurderResultFlags::Succeeded);
    let out = format!("protected {protected}, dead after the kill {}", dead(dummy));
    S.hiders.borrow_mut().retain(|h| h.0 != dummy.PlayerId());
    out
}

// ---------------------------------------------------------------------------------------------- nothing kills whoever hides

patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); prefix {
    let refuse = target.alive() && !target.same(this) && protects(target);
    S.blocked.set(if refuse { target.PlayerId() } else { NOBODY });
    if !refuse { return Run; }
    info!("[Halloween/Villa] dixi: murder of {} by {} blocked (hiding)", common::people::name(target), common::people::name(this));
    Skip
} }
// TOR's own work after a murder runs even when the murder did not happen.
patch_tor! { TOR_AFTER = tor::MurderPlayerPatch::M_Postfix, (killer: PlayerControl, target: PlayerControl); while { S.blocked.get() != NOBODY } prefix @FIRST {
    if !target.alive() || target.PlayerId() != S.blocked.get() || dead(target) { return Run; }
    if let Some(d) = now::data(killer) {
        if tor::MurderPlayerPatch::resetToCrewmate() { if let Some(r) = d.Role().live() { r.set_TeamType(RoleTeamTypes::Crewmate); } }
        if tor::MurderPlayerPatch::resetToDead() { d.set_IsDead(true); }
    }
    Skip
} }
patch_tor! { ATTEMPT = tor::Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, block_rewind: bool, ignore_blank: bool, ignore_dead: bool, ignore_medic: bool) -> (result: tor::MurderAttemptResult);
    while { !S.hiders.borrow().is_empty() } postfix {
    if result != tor::MurderAttemptResult::PerformKill && result != tor::MurderAttemptResult::DelayVampireKill { return; }
    if !protects(target) { return; }
    result = tor::MurderAttemptResult::SuppressKill;
    info!("[Halloween/Villa] dixi: kill on {} blocked (hiding)", common::people::name(target));
} }
