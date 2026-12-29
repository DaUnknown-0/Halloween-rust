//! A victim of the angels is not quite here: the body slips through time, and before it can be reported everybody walks back a few seconds
//! (C# HollowmereWorld.AngelBody).
use crate::angels::{self, Angels};
use crate::{net, options, res};
use atlas_base::place;
use atlas_base::prelude::*;
use tor::{GameHistory, TimeMaster};

pub const SUB_REWIND: u8 = 16;
const THERE: f32 = 5.0;
const GONE: f32 = 5.0;
const SLIP: f32 = 0.5;
const CYCLE: f32 = THERE + SLIP + GONE + SLIP;
const SLACK: f32 = 0.35;
const FRAMES: usize = 10;
const WIDE: f32 = 1.25;

struct Body {
    body: Gc<DeadBody>,
    since: f32,
    looks: Vec<(Gc<SpriteRenderer>, Color)>,
    parts: Vec<(Gc<Transform>, Vector3)>,
    shown: f32,
    next_look: f32,
    vortex: Gc<SpriteRenderer>,
}
struct Rewind { path: Vec<(Vector3, bool)>, at: usize, from: f32, len: f32 }
#[derive(Clone, Copy)]
struct Waiting { reporter: u8, body: u8, until: f32 }
struct State {
    bodies: RefCell<Vec<Body>>,
    scan: Cell<f32>,
    vortex: RefCell<Vec<Gc<Sprite>>>,
    rewind: RefCell<Option<Rewind>>,
    held: Cell<Option<Waiting>>,
    passing: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State { bodies: RefCell::new(Vec::new()), scan: Cell::new(0.0), vortex: RefCell::new(Vec::new()), rewind: RefCell::new(None), held: Cell::new(None), passing: Cell::new(false) });

/// How much of the body is there at this age.
pub fn slip_at(age: f32) -> f32 {
    let mut t = age % CYCLE;
    if t < THERE { return 1.0; }
    t -= THERE;
    if t < SLIP { return 1.0 - t / SLIP; }
    t -= SLIP;
    if t < GONE { return 0.0; }
    (t - GONE) / SLIP
}
pub fn busy() -> bool { S.rewind.borrow().is_some() || S.held.get().is_some() }
fn rewinding() -> bool { S.rewind.borrow().is_some() }

pub fn start() { net::on(SUB_REWIND, rewind_told); }

/// The pictures of the vortex over a body that comes or goes.
pub fn load() {
    free_vortex();
    let mut made = Vec::new();
    for i in 1..=FRAMES {
        let t = res::texture(&format!("villa_angel_zeit_{i:02}.png"));
        if !t.alive() { for s in made { destroy_picture(s); } return; }
        let s = Sprite::Create_Texture2D_Rect_Vector2_Single_UInt32_SpriteMeshType(t, Rect::new(0.0, 0.0, t.width() as f32, t.height() as f32), v2(0.5, 0.5), t.width() as f32 / WIDE, 0, SpriteMeshType::FullRect);
        game::keep(s);
        made.push(s);
    }
    info!("[Halloween/Villa] body vortex: {} pictures", made.len());
    *S.vortex.borrow_mut() = made.into_iter().map(Gc::new).collect();
}
fn destroy_picture(s: Sprite) {
    if !s.alive() { return; }
    let t = s.texture();
    UObject::Destroy(s);
    if t.alive() { UObject::Destroy(t); }
}
fn free_vortex() { for s in S.vortex.take() { destroy_picture(s.get()); } }

pub fn gone() {
    for mut b in S.bodies.take() {
        if b.body.alive() { show(&mut b, 1.0, engine::time()); }
        if b.vortex.alive() { UObject::Destroy(b.vortex.gameObject()); }
    }
    free_vortex();
    stop();
    S.held.set(None);
}
/// The round is reset.
pub fn forget() { stop(); S.held.set(None); }

pub fn tick(_a: &Angels) {
    rewind_tick();
    held_tick();
    bodies_tick();
}

// ---------------------------------------------------------------------------------------------- the bodies

fn bodies_tick() {
    let now = engine::time();
    if angels::any_victim() && now >= S.scan.get() {
        S.scan.set(now + 0.2);
        if options::ANGEL_TIME_BODIES.bool() {
            for db in UObject::find_all::<DeadBody>(false).iter().filter(|d| d.alive()) {
                if !angels::victim(db.ParentId()) || S.bodies.borrow().iter().any(|b| b.body.alive() && b.body.same(db)) { continue; }
                let t = db.transform();
                let parts = (0..t.childCount()).map(|c| { let c = t.GetChild(c); (Gc::new(c), c.localScale()) }).collect();
                let mut b = Body { body: Gc::new(db), since: now, looks: Vec::new(), parts, shown: 1.0, next_look: 0.0, vortex: Gc::new(SpriteRenderer::NULL) };
                look(&mut b);
                S.bodies.borrow_mut().push(b);
            }
        }
    }
    let rewinding = rewinding();
    let mut bodies = S.bodies.borrow_mut();
    bodies.retain_mut(|b| {
        if !b.body.alive() {
            if b.vortex.alive() { UObject::Destroy(b.vortex.gameObject()); }
            return false;
        }
        let age = now - b.since;
        let there = if rewinding || b.body.Reported() { 1.0 } else { slip_at(age) };
        show(b, there, now);
        swirl(b, there, age % CYCLE > THERE + SLIP + GONE);
        true
    });
}
/// Its renderers with their own colours.
fn look(b: &mut Body) {
    for sr in b.body.all_in_children::<SpriteRenderer>(true).iter().filter(|r| r.alive()) {
        if !b.looks.iter().any(|l| l.0.alive() && l.0.same(sr)) { b.looks.push((Gc::new(sr), sr.color())); }
    }
}
fn show(b: &mut Body, there: f32, now: f32) {
    if there >= 1.0 && b.shown >= 1.0 { return; }
    let again = b.shown >= 1.0 || now >= b.next_look;
    if there == b.shown && !again { return; }
    if again { b.next_look = now + 0.1; look(b); }
    b.shown = there;
    let k = ((there - 0.2) / 0.6).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    for (t, scale) in &b.parts { if t.alive() { t.set_localScale(*scale * (0.2 + 0.8 * k)); } }
    for (sr, color) in &b.looks {
        if !sr.alive() { continue; }
        let mut c = *color;
        c.r *= 0.45 + 0.55 * k;
        c.a *= k;
        sr.set_color(c);
    }
    if let Some(col) = b.body.myCollider().live() { col.set_enabled(there >= 1.0); }
}
fn swirl(b: &mut Body, there: f32, coming: bool) {
    let pictures = S.vortex.borrow();
    if !(there > 0.0 && there < 1.0 && pictures.len() == FRAMES) {
        if b.vortex.alive() && b.vortex.enabled() { b.vortex.set_enabled(false); }
        return;
    }
    if !b.vortex.alive() {
        let go = place::child(place::world(), "AngelBodyVortex", b.body.gameObject().layer());
        b.vortex = Gc::new(go.add::<SpriteRenderer>());
    }
    b.vortex.set_enabled(true);
    let i = ((if coming { there } else { 1.0 - there }) * FRAMES as f32) as usize;
    b.vortex.set_sprite(pictures[i.min(FRAMES - 1)].get());
    let at = b.body.transform().position();
    b.vortex.transform().set_position(v3(at.x - 0.1, at.y - 0.12, at.z + 0.0005));
}

// ---------------------------------------------------------------------------------------------- back before the report

fn seconds() -> f32 { TimeMaster::rewindTime().clamp(1.0, 10.0) / 2.0 }
fn rewind_start() {
    let Some(me) = now::me() else { return };
    if rewinding() || MeetingHud::Instance().alive() { return; }
    let list = GameHistory::localPlayerPositions();
    let path: Vec<(Vector3, bool)> = if list.is_null() { Vec::new() } else {
        list.to_vec().iter().map(|t| (thunk!("get|System.Tuple{UnityEngine.Vector3,bool}|Item1" => Vector3, t => &Managed), thunk!("get|System.Tuple{UnityEngine.Vector3,bool}|Item2" => bool, t => &Managed))).collect()
    };
    let (count, len) = (path.len(), seconds());
    *S.rewind.borrow_mut() = Some(Rewind { path, at: 0, from: engine::time(), len });
    if let Some(map) = MapBehaviour::Instance().live() { map.Close(); }
    if let Some(game) = Minigame::Instance().live() { game.ForceClose(); }
    me.set_moveable(false);
    if me.inVent() {
        if let (Some(data), Some(ship)) = (now::data(me).filter(|d| !d.IsDead()), ShipStatus::Instance().live()) {
            for vent in ship.AllVents().iter() {
                let (mut can, mut could) = (false, false);
                vent.CanUse(data, &mut can, &mut could);
                if can { me.MyPhysics().RpcExitVent(vent.Id()); vent.SetButtons(false); break; }
            }
        }
    }
    if let Some(screen) = now::hud().and_then(|h| h.FullScreen().live()) {
        screen.set_color(Color::new(0.0, 0.5, 0.8, 0.3));
        screen.set_enabled(true);
        screen.gameObject().SetActive(true);
    }
    info!("[Halloween/Villa] rewind before the report: {count} positions, {len:.1} s");
}
fn rewind_tick() {
    let Some(me) = now::me() else { return stop() };
    let step = {
        let mut r = S.rewind.borrow_mut();
        let Some(r) = r.as_mut() else { return };
        let p = (engine::time() - r.from) / r.len;
        if p >= 1.0 || MeetingHud::Instance().alive() { None } else {
            let mut to = (p * r.path.len() as f32) as usize;
            to = to.min(r.path.len().saturating_sub(1));
            if to < r.at || r.path.is_empty() { Some(None) } else {
                r.at = to;
                while to > 0 && !r.path[to].1 && r.path.iter().any(|x| x.1) { to -= 1; }
                Some(r.path[to].1.then_some(r.path[to].0))
            }
        }
    };
    let Some(place) = step else { return stop() };
    me.set_moveable(false);
    if let Some(at) = place { me.transform().set_position(at); }
}
fn stop() {
    if S.rewind.borrow_mut().take().is_none() { return; }
    if let Some(screen) = now::hud().and_then(|h| h.FullScreen().live()) { screen.set_enabled(false); }
    if !MeetingHud::Instance().alive() { if let Some(me) = now::me() { me.set_moveable(true); } }
}
fn held_tick() {
    let Some(h) = S.held.get() else { return };
    if engine::time() < h.until { return; }
    S.held.set(None);
    if !now::am_host() || MeetingHud::Instance().alive() { return; }
    let p = now::players().into_iter().find(|p| p.PlayerId() == h.reporter && now::data(*p).is_some_and(|d| !d.Disconnected())).or_else(now::me);
    let body = GameData::Instance().live().and_then(|g| g.GetPlayerById(h.body).live());
    let (Some(p), Some(body)) = (p, body) else { return };
    S.passing.set(true);
    let done = guard(|| p.ReportDeadBody(body));
    S.passing.set(false);
    if let Err(e) = done { warning!("[Halloween/Villa] the report of an angel victim: {e}"); }
}
/// The report of an angel victim waits until everybody has walked back.
fn may_report(reporter: PlayerControl, target: NetworkedPlayerInfo) -> bool {
    if S.passing.get() || angels::now_here().is_none() { return true; }
    if S.held.get().is_some() { return false; }
    let Some(target) = target.live() else { return true };
    if !reporter.alive() || !options::ANGEL_TIME_BODIES.bool() || !angels::victim(target.PlayerId()) { return true; }
    if MeetingHud::Instance().alive() || ExileController::Instance().alive() { return true; }
    if !now::am_host() { return false; }
    S.held.set(Some(Waiting { reporter: reporter.PlayerId(), body: target.PlayerId(), until: engine::time() + seconds() + SLACK }));
    net::tell(SUB_REWIND, |_| {});
    rewind_start();
    false
}
patch! { REPORT = PlayerControl::M_ReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { angels::any_victim() }
    prefix @LOW {
        if il2::hook::skipped() { return Skip; }
        if may_report(this, target) { Run } else { Skip }
    }
}
fn rewind_told(_: u8, _: MessageReader, from: PlayerControl) {
    if angels::now_here().is_some() && net::require_host(from, "Hollowmere.AngelRewind") { rewind_start(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slips_and_returns() {
        assert_eq!((slip_at(0.0), slip_at(4.9), slip_at(5.25), slip_at(7.0), slip_at(10.75), slip_at(11.1)), (1.0, 1.0, 0.5, 0.0, 0.5, 1.0));
    }
}
