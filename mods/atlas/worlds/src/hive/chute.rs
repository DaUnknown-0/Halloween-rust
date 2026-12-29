//! With two floors: from the crown one slides down to the well. The host lets one, the screen turns golden for the way.
use super::*;
use atlas_base::figure;

const FADE: f32 = 0.25;
const HOLD: f32 = 0.15;
const GLIDE: f32 = 0.45;
/// Seconds until the same player may again.
const REST: f32 = 2.0;
struct State { since: Cell<f32>, moved: Cell<bool>, wait: Cell<f32>, rest: RefCell<BTreeMap<u8, f32>>, veil: Held<SpriteRenderer> }
static S: MainCell<State> = MainCell::new(State { since: Cell::new(-1.0), moved: Cell::new(false), wait: Cell::new(0.0), rest: RefCell::new(BTreeMap::new()), veil: Held::new(SpriteRenderer::NULL) });
static F: Feature = Feature::new("hive slide", |d| d.hive.as_ref().is_some_and(|h| h.chute.is_some()), || if let Some([top, ..]) = way() { uses::spot(top, 1.0, "SLIDE", "task_hive_slide_button.png", ask); }, || {
    if slides() { end(); }
    S.wait.set(0.0);
    S.rest.borrow_mut().clear();
    if S.veil.get().alive() { UObject::Destroy(S.veil.get().gameObject()); }
    S.veil.set(SpriteRenderer::NULL);
});
pub fn start() { place::add(&F) }
pub fn slides() -> bool { S.since.get() >= 0.0 }
fn way() -> Option<[Vector2; 3]> { place::map().hive.as_ref()?.chute }

pub fn ask() {
    let Some(me) = now::me().filter(|_| F.live() && !slides() && engine::time() >= S.wait.get()) else { return };
    S.wait.set(engine::time() + 2.0);
    if now::am_host() { asked(me); } else { rpc::send(OP, |w| w.Write_Byte(ASK)); }
}
/// Host.
pub fn asked(from: PlayerControl) {
    let Some([top, ..]) = way().filter(|_| F.live() && !now::meeting_or_exile() && from.alive() && !from.inVent()) else { return };
    let held = if from.AmOwner() { !from.CanMove() } else { !from.moveable() || from.onLadder() || from.inMovingPlat() };
    let id = from.PlayerId();
    if held || !uses::host_near(from, top, 1.0) || S.rest.borrow().get(&id).is_some_and(|t| clock() < *t) { return; }
    S.rest.borrow_mut().insert(id, clock() + REST);
    steps::moved(id);
    if from.AmOwner() { begin(from); }
    rpc::send(OP, |w| { w.Write_Byte(SLIDE); w.Write_Byte(id); });
}
pub fn allowed(id: u8) {
    steps::moved(id);
    let (Some(me), Some([top, ..])) = (frame::me().filter(|m| m.who.PlayerId() == id), way()) else { return };
    if frame::free() && (me.at - top).magnitude() < 1.35 { begin(me.who); }
}
fn begin(me: PlayerControl) {
    if slides() { return; }
    S.since.set(engine::time());
    S.moved.set(false);
    me.set_moveable(false);
    figure::stop(me);
    RUN.wake();
}
fn body(feet: Vector2) -> Vector2 { feet + v2(0.0, place::feet()) }
/// How golden the screen is after `t` seconds.
fn gold(t: f32) -> f32 { (if t < FADE { t / FADE } else { 1.0 - (t - FADE - HOLD) / FADE }).clamp(0.0, 1.0) }
every_frame! { RUN @8; while { slides() } {
    stay();
    let t = engine::time() - S.since.get();
    let (Some(me), Some([_, bottom, exit])) = (frame::me().filter(|m| F.live() && !m.dead && !frame::meeting()), way()) else { return end() };
    veil(gold(t));
    if t < FADE { return; }
    if !S.moved.replace(true) { me.who.NetTransform().RpcSnapTo(body(bottom)); }
    let t = t - FADE - HOLD;
    if t >= 0.0 { figure::put(me.who, body(Vector2::lerp(bottom, exit, (t / GLIDE).min(1.0)))); }
    if t >= GLIDE.max(FADE) { me.who.NetTransform().RpcSnapTo(body(exit)); end(); }
} }
fn end() {
    S.since.set(-1.0);
    veil(0.0);
    if let Some(me) = now::me().filter(|m| now::data(*m).is_some() && !now::meeting_or_exile()) { me.set_moveable(true); figure::stop(me); }
}
fn veil(a: f32) {
    if !S.veil.get().alive() {
        let Some(f) = now::hud().and_then(|h| h.FullScreen().live()).filter(|_| a > 0.0) else { return };
        let v = instantiate(f, f.transform().parent());
        v.set_name(Str::new("Atlas_ChuteVeil"));
        v.set_enabled(true);
        S.veil.set(v);
    }
    let (v, on) = (S.veil.get(), a > 0.001);
    if v.gameObject().activeSelf() != on { v.gameObject().SetActive(on); }
    if on { v.set_color(Color::new(0.55, 0.33, 0.05, a)); }
}
#[cfg(test)]
#[test]
fn golden() { assert_eq!([gold(0.0), gold(0.125), gold(0.3), gold(0.525), gold(0.9)].map(|a| (a * 100.0).round()), [0.0, 50.0, 100.0, 50.0, 0.0]); }
