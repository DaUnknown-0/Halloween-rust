//! Stairs: two places far apart that belong together. The screen goes dark while one walks.
use crate::{frame, place, uses};
use common::now;
use game::*;
use il2::prelude::*;

const DARK: f32 = 0.22;
const HOLD: f32 = 0.08;
const LIGHT: f32 = 0.3;
struct State { since: Cell<f32>, to: Cell<Vector2>, moved: Cell<bool>, veil: Held<SpriteRenderer> }
static S: MainCell<State> = MainCell::new(State { since: Cell::new(-1.0), to: Cell::new(Vector2::ZERO), moved: Cell::new(false), veil: Held::new(SpriteRenderer::NULL) });
static FEATURE: place::Feature = place::Feature::new("stairs", |d| !d.stairs.is_empty(), built, || { S.since.set(-1.0); if S.veil.get().alive() { UObject::Destroy(S.veil.get().gameObject()); } S.veil.set(SpriteRenderer::NULL); });
pub(crate) fn start() { place::add(&FEATURE) }
fn built() { for s in &place::map().stairs { for (at, to, label) in [(s.a, s.b, &s.label_a), (s.b, s.a, &s.label_b)] { uses::spot(at, 1.0, label, "task_stairs_button.png", move || go(to)); } } }
/// Takes the local player along.
pub fn go(to: Vector2) {
    let Some(me) = now::me().filter(|_| S.since.get() < 0.0) else { return };
    S.to.set(to); S.moved.set(false); S.since.set(engine::time());
    me.set_moveable(false);
    crate::figure::stop(me);
    WALK.wake();
}
every_frame! { WALK; while { S.since.get() >= 0.0 } {
    let t = engine::time() - S.since.get();
    let Some(me) = frame::me().filter(|m| !m.dead && !frame::meeting() && place::active()) else { return end() };
    veil(if t < DARK { t / DARK } else if t < DARK + HOLD { 1.0 } else { 1.0 - (t - DARK - HOLD) / LIGHT });
    if t >= DARK && !S.moved.replace(true) { me.who.NetTransform().RpcSnapTo(S.to.get() + v2(0.0, place::feet())); }
    if t >= DARK + HOLD + LIGHT { end(); }
} }
fn end() {
    S.since.set(-1.0);
    veil(0.0);
    if let Some(me) = now::me().filter(|m| m.Data().alive() && !now::meeting_or_exile()) { me.set_moveable(true); }
}
fn veil(a: f32) {
    let a = a.clamp(0.0, 1.0);
    if !S.veil.get().alive() {
        let Some(f) = now::hud().and_then(|h| h.FullScreen().live()).filter(|_| a > 0.0) else { return };
        let v = instantiate(f, f.transform().parent());
        v.set_name(Str::new("Atlas_StairsVeil"));
        v.set_enabled(true);
        S.veil.set(v);
    }
    let (v, on) = (S.veil.get(), a > 0.001);
    if v.gameObject().activeSelf() != on { v.gameObject().SetActive(on); }
    if on { v.set_color(Color::new(0.02, 0.02, 0.03, a)); }
}
