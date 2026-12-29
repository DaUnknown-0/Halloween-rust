//! Behind the last screen: a picture for each side that can win, leaves and candy falling in front of it, no stars.
use super::{art, on, renderer};
use hw_base::prelude::*;
use season::{dice::Seeded, winners::{self, Side}};
use tor::{AdditionalTempData, OnGameEndPatch};

const MIDDLE: Vector2 = Vector2 { x: 0.5, y: 0.5 };
struct Bit { r: Gc<SpriteRenderer>, x: f32, y: f32, down: f32, sway: f32, phase: f32, spin: f32, turn: f32 }
struct Backdrop { root: Gc<GameObject>, bits: Vec<Bit>, dice: Seeded, w: f32, h: f32 }
static NOW: MainCell<RefCell<Option<Backdrop>>> = MainCell::new(RefCell::new(None));

fn picture() -> &'static str { match winners::now() { Side::Crew => "crew", Side::Impostor => "impostor", Side::Neutral => "neutral" } }
patch! { SET_UP = EndGameManager::M_SetEverythingUp, (this: EndGameManager); postfix @LOW { if on() { dress(this, picture()); } } }

fn clear() { if let Some(b) = NOW.take() { if b.root.alive() { UObject::Destroy(*b.root); } SEASON.let_go("hw2026.endscreen."); } }
fn dress(screen: EndGameManager, kind: &str) {
    clear();
    let Some(cam) = Camera::main().live() else { return };
    let Some(t) = SEASON.texture(&format!("hw2026.endscreen.end_bg_{kind}.png")).live() else { return SEASON.warn(format!("[Halloween/Look] the picture for {kind} is missing")) };
    let layer = screen.gameObject().layer();
    let (eye, at) = (cam.transform().position(), screen.transform().position());
    let mut z = at.z + 40.0;
    if cam.farClipPlane() > 0.0 { z = z.min(eye.z + cam.farClipPlane() * 0.9); }
    let root = GameObject::named("HwLookEnd");
    root.set_layer(layer);
    root.transform().set_position(v3(eye.x, eye.y, z));
    root.transform().SetParent_Transform_Boolean(screen.transform(), true);
    let h = cam.orthographicSize() * 2.0;
    let w = h * cam.aspect();
    let scale = (w / t.width() as f32).max(h / t.height() as f32) * 100.0 * 1.02;
    let back = renderer("Backdrop", root.transform(), SEASON.sprite_ppu(&format!("hw2026.endscreen.end_bg_{kind}.png"), 100.0, MIDDLE), Vector3::ZERO, layer);
    back.transform().set_localScale(v3(scale, scale, 1.0));
    let mut hidden = 0;
    let bar = screen.BackgroundBar();
    for r in screen.gameObject().all_in_children::<Renderer>(true).slice().to_vec() {
        if !r.alive() || r.transform().IsChildOf(root.transform()) || bar.alive() && r.ptr() == bar.ptr() { continue; }
        let name = r.gameObject().name().to_string().to_lowercase();
        if r.gameObject().get::<ParticleSystem>().alive() || name.contains("star") || name == "backgroundlayer" { r.set_enabled(false); hidden += 1; }
    }
    if let Some(f) = screen.Foreground().live() { f.set_enabled(false); hidden += 1; }
    let parts: Vec<Sprite> = (1..=4).flat_map(|i| [art("endscreen", &format!("end_leaf_{i}"), 0.42, MIDDLE), art("endscreen", &format!("end_candy_{i}"), 0.36, MIDDLE)]).flatten().collect();
    let fall = GameObject::named("Falling");
    fall.set_layer(layer);
    fall.transform().SetParent_Transform_Boolean(root.transform(), false);
    fall.transform().set_position(v3(eye.x, eye.y, at.z + 2.0));
    let mut dice = Seeded::new(1031);
    let bits: Vec<Bit> = (0..if parts.is_empty() { 0 } else { 26 }).map(|i| {
        let r = renderer(&format!("Bit{i}"), fall.transform(), parts[i % parts.len()], Vector3::ZERO, layer);
        let mut b = Bit { r: Gc::new(r), x: 0.0, y: 0.0, down: 0.0, sway: 0.0, phase: 0.0, spin: 0.0, turn: 0.0 };
        b.begin(&mut dice, w, h, true);
        b
    }).collect();
    SEASON.info(format!("[Halloween/Look] end screen: {kind} (reason {:?}, win condition {:?}), backdrop {}x{} scale {scale:.3}, hidden {hidden}, falling {}", OnGameEndPatch::gameOverReason(), AdditionalTempData::winCondition(), t.width(), t.height(), bits.len()));
    *NOW.borrow_mut() = Some(Backdrop { root: Gc::new(root), bits, dice, w, h });
}
impl Bit {
    fn begin(&mut self, dice: &mut Seeded, w: f32, h: f32, anywhere: bool) {
        let mut r = || dice.unit() as f32;
        self.x = (r() - 0.5) * w * 1.05;
        self.y = if anywhere { (r() - 0.5) * h } else { h * 0.5 + 0.3 + r() * 0.6 };
        self.down = 0.35 + r() * 0.45;
        self.sway = 0.15 + r() * 0.35;
        self.phase = r() * 6.28;
        self.spin = (r() - 0.5) * 140.0;
        self.turn = r() * 360.0;
        let s = 0.75 + r() * 0.5;
        if self.r.alive() { self.r.transform().set_localScale(v3(s, s, 1.0)); }
    }
}
every_frame! { FALL; while { NOW.borrow().is_some() } {
    if !NOW.borrow().as_ref().is_some_and(|b| b.root.alive()) { return clear(); }
    let mut now = NOW.borrow_mut();
    let Some(Backdrop { bits, dice, w, h, .. }) = now.as_mut() else { return };
    let (dt, t) = (engine::delta_time().min(0.05), engine::time());
    for b in bits.iter_mut().filter(|b| b.r.alive()) {
        b.y -= b.down * dt;
        b.turn += b.spin * dt;
        let at = b.r.transform();
        at.set_localPosition(v3(b.x + (t * 1.1 + b.phase).sin() * b.sway, b.y, 0.0));
        at.set_localRotation(Quaternion::euler_z(b.turn));
        if b.y < -*h * 0.5 - 0.5 { b.begin(dice, *w, *h, false); }
    }
} }
