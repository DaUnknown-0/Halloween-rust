//! The camera of the player: further away on a lookout, shaken by a rex. Shadows and HUD follow.
use crate::place;
use common::now;
use game::*;
use il2::prelude::*;

struct Shadow { of: Gc<ShadowCollab>, size: f32, scale: Vector3 }
struct State { base: Cell<f32>, now: Cell<f32>, by: Cell<Vector2>, hud_at: Cell<f32>, hud: Cell<f32>, shadows: RefCell<Vec<Shadow>>, cameras: RefCell<Vec<Gc<Camera>>> }
static S: MainCell<State> = MainCell::new(State { base: Cell::new(3.0), now: Cell::new(-1.0), by: Cell::new(Vector2::ZERO), hud_at: Cell::new(0.0), hud: Cell::new(-1.0), shadows: RefCell::new(Vec::new()), cameras: RefCell::new(Vec::new()) });
static FEATURE: place::Feature = place::Feature::new("view", |_| true, || (), || { restore(); S.shadows.borrow_mut().clear(); S.cameras.borrow_mut().clear(); });
pub(crate) fn start() { place::add(&FEATURE) }
fn camera() -> Option<Camera> { Camera(engine::main_camera().0).live() }
/// Half the height of the picture as it is without us.
pub fn base() -> f32 { if zoomed() { S.base.get() } else { camera().map_or(S.base.get(), |c| c.orthographicSize()) } }
pub fn zoomed() -> bool { S.now.get() >= 0.0 }
/// `t` of the way from the usual view to one of this half height. Call it in every frame while it moves.
pub fn zoom(to: f32, t: f32) {
    if !zoomed() { S.cameras.borrow_mut().clear(); if let Some(c) = camera() { S.base.set(c.orthographicSize()); } }
    let z = S.base.get() + (to - S.base.get()) * t.clamp(0.0, 1.0);
    if (z - S.now.get()).abs() < 0.002 { if zoomed() && (S.hud.get() - S.now.get()).abs() > 0.002 { tell(S.now.get()); } return; }
    S.now.set(z);
    set(z);
    if engine::unscaled_time() >= S.hud_at.get() { tell(z); }
}
fn tell(z: f32) { S.hud_at.set(engine::unscaled_time() + 0.1); S.hud.set(z); resized(); }
fn set(z: f32) {
    // the main one and the ones of the HUD, looked up when the zoom begins and when one is gone
    let mut l = S.cameras.borrow_mut();
    if l.is_empty() || l.iter().any(|c| !c.alive()) { *l = camera().into_iter().chain(Camera::allCameras().iter().filter(|c| c.alive() && c.gameObject().name().is("UI Camera"))).map(Gc::new).collect(); }
    for c in l.iter() { c.set_orthographicSize(z); }
    let mut l = S.shadows.borrow_mut();
    if l.is_empty() || l.iter().any(|s| !s.of.alive()) { *l = UObject::find_all::<ShadowCollab>(false).iter().filter(|s| s.ShadowCamera().alive() && s.ShadowQuad().alive()).map(|s| Shadow { of: Gc::new(s), size: s.ShadowCamera().orthographicSize(), scale: s.ShadowQuad().transform().localScale() }).collect(); }
    let k = z / S.base.get().max(0.1);
    for s in l.iter() { s.of.ShadowCamera().set_orthographicSize(s.size * k); s.of.ShadowQuad().transform().set_localScale(v3(s.scale.x * k, s.scale.y * k, s.scale.z)); }
}
/// The HUD lays itself out again, as after a change of the window size.
fn resized() {
    let (mut w, mut h, mut full) = (Screen::width(), Screen::height(), Screen::fullScreen());
    let mut aspect = w as f32 / h.max(1) as f32;
    // the arguments are values: il2cpp wants their addresses
    game::call(ResolutionManager::ResolutionChanged(), &[Obj(&raw mut aspect as _), Obj(&raw mut w as _), Obj(&raw mut h as _), Obj(&raw mut full as _)]);
}
/// Moves the picture beside the player.
pub fn offset(by: Vector2) {
    if (by - S.by.get()).sqr_magnitude() < 0.000004 { return; }
    S.by.set(by);
    if let Some(c) = now::hud().and_then(|h| h.PlayerCam().live()) { c.set_Offset(by); }
}
pub fn restore() {
    offset(Vector2::ZERO);
    if !zoomed() { return; }
    S.now.set(-1.0);
    S.hud.set(-1.0);
    set(S.base.get());
    resized();
}
// Some maps show more on the security screens
patch! { SCREENS = SurveillanceMinigame::M_Begin, (this: SurveillanceMinigame, task: PlayerTask); while { place::active() } postfix {
    let zoom = place::map().camera_zoom;
    if zoom == 1.0 || zoom == 0.0 || this.textures().is_null() { return; }
    for c in Camera::allCameras().iter().filter(|c| c.alive()) { let t = c.targetTexture(); if t.alive() && this.textures().iter().any(|x| x.same(t)) { c.set_orthographicSize(c.orthographicSize() * zoom); } }
} }
