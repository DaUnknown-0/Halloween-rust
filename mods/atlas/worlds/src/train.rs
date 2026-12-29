//! Train: the land outside runs past, as fast as the train goes: slower without lights, faster when it has run away. The picture trembles a little, sparks
//! fly when it is much too fast, and while the tender burns there is fire, smoke and an open hatch wherever somebody opened one.
use crate::{air, runaway, smoke};
use atlas_base::{prelude::*, props};

/// Metres a second.
const CRUISE: f32 = 6.0;
/// Without lights.
const SLOW: f32 = 0.22;
const FASTER: f32 = 1.6;
const SLOWER: f32 = 3.0;
const MOST: usize = 60;
struct Layer { t: Gc<Transform>, width: f32, parallax: f32, z: f32, by: Cell<f32> }
/// A spark or a cloud. `a`: how opaque it is at most; it fades in its last second.
struct Bit { r: Gc<SpriteRenderer>, t: Gc<Transform>, at: Vector3, go: Vector2, left: f32, a: f32, color: Color, angle: f32, spin: f32, size: f32, slow: bool, lag: f32 }
struct State { root: Held<GameObject>, speed: Cell<f32>, layers: RefCell<Vec<Layer>>, hatches: RefCell<Vec<[Gc<GameObject>; 2]>>, open: Cell<u8>, bits: RefCell<Vec<Bit>>, spare: RefCell<Vec<Gc<SpriteRenderer>>>, next: Cell<f32>, fire: Held<SpriteRenderer>, shakes: Cell<bool>, art: [Held<Sprite>; 3] }
static S: MainCell<State> = MainCell::new(State {
    root: Held::new(GameObject::NULL), speed: Cell::new(CRUISE), layers: RefCell::new(Vec::new()), hatches: RefCell::new(Vec::new()), open: Cell::new(0), bits: RefCell::new(Vec::new()), spare: RefCell::new(Vec::new()),
    next: Cell::new(0.0), fire: Held::new(SpriteRenderer::NULL), shakes: Cell::new(false), art: [const { Held::new(Sprite::NULL) }; 3],
});
static F: Feature = Feature::new("train", |d| d.world == "train", built, || {
    S.root.set(GameObject::NULL);
    S.speed.set(CRUISE);
    S.layers.borrow_mut().clear();
    S.hatches.borrow_mut().clear();
    S.open.set(0);
    S.bits.borrow_mut().clear();
    S.spare.borrow_mut().clear();
    S.fire.set(SpriteRenderer::NULL);
    for a in &S.art { a.set(Sprite::NULL); }
    if S.shakes.replace(false) { shake(0.0, 1.0); }
});
pub fn start() { place::add(&F) }
/// Metres a second, as the land runs past (the snow of the Christmas Eve ride of Cold Case drifts with it).
pub fn speed() -> f32 { S.speed.get() }

fn built() {
    // like the C# version in the scale of the ship: the land is a bit bigger than the file says
    let root = place::child(place::world(), "Atlas_Train", place::SHIP);
    S.root.set(root);
    for i in 0..place::map().scroll.len() { layer(root, i); }
    let find = |kind: &str| { let mut l: Vec<(f32, GameObject)> = props::of_kind(kind).into_iter().map(|p| (p.1.transform().position().x, p.1.gameObject())).collect(); l.sort_by(|a, b| a.0.total_cmp(&b.0)); l };
    let (shut, open) = (find("dachluke_zu"), find("dachluke_auf"));
    for o in &open { o.1.SetActive(false); }
    *S.hatches.borrow_mut() = shut.iter().enumerate().map(|(i, s)| [Gc::new(s.1), Gc::new(open.get(i).map_or(GameObject::NULL, |o| o.1))]).collect();
    info!("[Atlas/Train] {} layers of land, {} hatches", S.layers.borrow().len(), shut.len());
}
/// Copies side by side that move together. Filled in later when its file is still on the way.
fn layer(root: GameObject, i: usize) {
    let d = place::map();
    let s = &d.scroll[i];
    let t = art::picture(&s.file);
    if !t.alive() { let file = s.file.clone(); return atlas_base::build::later(file, move || if F.live() && art::picture(&place::map().scroll[i].file).alive() { layer(S.root.get(), i) }); }
    let ppm = if s.ppm > 1.0 { s.ppm } else { 128.0 };
    let width = if s.width > 0.5 { s.width } else { t.width() as f32 / ppm };
    let picture = place::keep(art::cut(t, art::whole(t), Vector2::ZERO, ppm));
    let all = place::child(root, &format!("Scroll_{}", s.file), place::SHIP);
    let z = place::FLOOR_Z + 0.4 - i as f32 * 0.05;
    all.transform().set_localPosition(v3(d.min.x - width, s.y.0, z));
    for k in 0..(d.size().x / width).ceil() as i32 + 2 {
        let r = place::child(all, &format!("Scroll_{}_{k}", s.file), place::SHIP).add::<SpriteRenderer>();
        r.set_sprite(picture);
        r.set_sortingOrder(-1100 + i as i32);
        place::mask(r);
        r.transform().set_localPosition(v3(k as f32 * width, 0.0, 0.0));
    }
    S.layers.borrow_mut().push(Layer { t: Gc::new(all.transform()), width, parallax: if s.parallax > 0.0 { s.parallax } else { 1.0 }, z, by: Cell::new(0.0) });
}

/// How fast it wants to be.
fn wanted(runaway: Option<f32>, dark: bool, meeting: bool) -> f32 { let v = CRUISE * runaway.unwrap_or(if dark { SLOW } else { 1.0 }); if meeting { v.min(CRUISE) } else { v } }
fn towards(v: f32, to: f32, dt: f32) -> f32 { if to > v { (v + FASTER * dt).min(to) } else { (v - SLOWER * dt).max(to) } }
/// How far the picture trembles, at how many times the usual speed. Not at all when it nearly stands.
fn tremble(f: f32) -> f32 { if f < 0.4 { 0.0 } else { 0.006 + 0.03 * ((f - 0.4) / 2.0).clamp(0.0, 1.0) } }
fn shake(amount: f32, f: f32) {
    let Some(c) = now::hud().and_then(|h| h.PlayerCam().live()) else { return };
    c.set_shakeAmount(amount);
    c.set_shakePeriod(25.0 + 20.0 * (f - 1.0).clamp(0.0, 1.0));
}
every_frame! { TICK @8; while { F.live() } {
    stay();
    let (dt, meeting) = (engine::delta_time(), frame::meeting());
    let v = towards(S.speed.get(), wanted(runaway::speed(), frame::lights_out(), meeting), dt);
    S.speed.set(v);
    let d = place::map();
    for (l, s) in S.layers.borrow().iter().zip(&d.scroll) {
        l.by.set((l.by.get() + v * l.parallax * dt).rem_euclid(l.width));
        // nobody sees the land in a meeting
        if !meeting && l.t.alive() { l.t.set_localPosition(v3(d.min.x - l.width - l.by.get(), s.y.0, l.z)); }
    }
    let f = v / CRUISE;
    if !meeting { S.shakes.set(true); shake(if calm::on() { 0.0 } else { tremble(f) }, f); }
} }

// ---------------------------------------------------------------------------------------------- hatches, sparks, smoke, fire

every_frame! { SHOW @8; while { F.live() } {
    let (f, burns) = (S.speed.get() / CRUISE, smoke::active());
    let open = (0..S.hatches.borrow().len()).filter(|i| smoke::is_open(*i)).fold(0, |n, i| n | 1u8 << i);
    let old = S.open.replace(open);
    for (i, [shut, up]) in S.hatches.borrow().iter().enumerate().filter(|(i, _)| (old ^ open) >> i & 1 != 0) { let o = open >> i & 1 != 0; if shut.alive() { shut.SetActive(!o); } if up.alive() { up.SetActive(o); } }
    fire(burns);
    let flying = runaway::speed().is_some() && f > 1.15;
    if !burns && !flying && S.bits.borrow().is_empty() { return; }
    stay();
    let now = engine::time();
    if now >= S.next.get() { S.next.set(now + 0.12); throw(flying, f); }
    drift(engine::delta_time());
} }
fn fire(on: bool) {
    let r = S.fire.get();
    if !on { if r.alive() && r.enabled() { r.set_enabled(false); } return; }
    let d = place::map();
    let Some(at) = d.smoke.as_ref().map(|s| s.source).filter(|p| air::on_screen(*p, 2.0)) else { return };
    let r = if r.alive() { r } else {
        let r = place::sprite(S.root.get(), "fire", place::SHIP, picture(2), at.xy0().with_z(place::depth(at.y - 0.2)));
        r.set_sortingOrder(40);
        S.fire.set(r);
        r
    };
    if !r.enabled() { r.set_enabled(true); }
    let t = engine::time();
    let k = 0.85 + 0.15 * (t * 13.0).sin() * (t * 7.3).sin();
    r.set_color(Color::new(1.0, 0.6, 0.25, 0.8 * k));
    r.transform().set_localScale(Vector3::ONE * (1.6 + 0.2 * k));
}
/// 0 spark, 1 smoke (the first of four pictures in a row), 2 fire. One unit wide.
fn picture(i: usize) -> Sprite {
    if let Some(s) = S.art[i].get().live() { return s; }
    let t = art::task_texture(["train_fx_spark.png", "train_fx_smoke.png", "train_fx_fire.png"][i]);
    if !t.alive() { return Sprite::NULL; }
    let w = (t.width() / if i == 2 { 1 } else { 4 }) as f32;
    let s = place::keep(art::cut(t, Rect::new(0.0, 0.0, w, t.height() as f32), v2(0.5, 0.5), w.max(1.0)));
    S.art[i].set(s);
    s
}
fn throw(sparks: bool, f: f32) {
    let Some(me) = frame::me() else { return };
    if sparks && air::chance((f - 1.1) * 1.2) {
        let low = air::chance(0.5);
        let up = air::any(0.6, 1.6) * if low { -1.0 } else { 1.0 };
        bit(0, v2(me.at.x + air::any(-6.0, 6.0), if low { 0.2 } else { 6.3 }), v2(-S.speed.get() * 0.6, up), air::any(0.35, 0.7), Color::new(1.0, 0.75, 0.35, 0.95), air::any(0.35, 0.7), air::any(-300.0, 300.0));
    }
    let k = smoke::density();
    if !smoke::active() || k <= 0.05 { return; }
    if let Some(at) = place::map().smoke.as_ref().map(|s| s.source) {
        bit(1, at + v2(air::any(-0.6, 0.6), air::any(-0.4, 0.4)), v2(air::any(-0.5, 0.1), air::any(0.15, 0.45)), air::any(0.8, 1.4), Color::new(0.55, 0.55, 0.58, 0.55 * k), air::any(2.5, 4.0), air::any(-25.0, 25.0));
    }
    if air::chance(k) { bit(1, me.at + v2(air::any(-7.0, 7.0), air::any(-2.5, 2.5)), v2(air::any(-0.4, 0.4), air::any(0.05, 0.3)), air::any(1.0, 1.8), Color::new(0.6, 0.6, 0.63, 0.35 * k), air::any(3.0, 5.0), air::any(-15.0, 15.0)); }
}
fn bit(kind: usize, at: Vector2, go: Vector2, size: f32, color: Color, left: f32, spin: f32) {
    // what nobody can see is not made
    if S.bits.borrow().len() > MOST || !air::on_screen(at, 2.0) { return; }
    let r = match S.spare.borrow_mut().pop().map(|r| r.get()).filter(|r| r.alive()) { Some(r) => { r.set_enabled(true); r } None => { let r = place::child(S.root.get(), "fx", place::SHIP).add::<SpriteRenderer>(); r.set_sortingOrder(50); r } };
    r.set_sprite(picture(kind));
    r.set_color(color);
    let t = r.transform();
    S.bits.borrow_mut().push(Bit { r: Gc::new(r), t: Gc::new(t), at: at.xy0().with_z(place::depth(at.y - 1.5)), go, left, a: color.a, color, angle: air::any(0.0, 360.0), spin, size, slow: kind == 1, lag: 0.0 });
}
/// A cloud is so slow that every third frame is enough for it.
fn drift(dt: f32) {
    let third = engine::frame_count() % 3 == 0;
    S.bits.borrow_mut().retain_mut(|b| {
        b.lag += dt;
        if b.slow && !third { return true; }
        let dt = core::mem::take(&mut b.lag);
        b.left -= dt;
        if !b.r.alive() { return false; }
        if b.left <= 0.0 { b.r.set_enabled(false); S.spare.borrow_mut().push(Gc::new(b.r.get())); return false; }
        b.at = v3(b.at.x + b.go.x * dt, b.at.y + b.go.y * dt, b.at.z);
        b.angle += b.spin * dt;
        b.size += dt * 0.25;
        b.t.SetPositionAndRotation(b.at, Quaternion::euler_z(b.angle));
        b.t.set_localScale(Vector3::ONE * b.size);
        if b.left < b.a { b.a = b.left; b.r.set_color(b.color.alpha(b.a)); }
        true
    });
}

il2::on_test! { "train" => |_| format!("train {:.1} m/s, land {:?}, hatches {:03b}, bits {}", S.speed.get(), S.layers.borrow().iter().map(|l| (l.by.get() * 10.0).round() / 10.0).collect::<Vec<_>>(), S.open.get(), S.bits.borrow().len()); }
#[cfg(test)]
#[test]
fn how_fast() {
    assert_eq!((wanted(None, false, false), wanted(Some(2.0), true, false), wanted(Some(2.0), true, true)), (6.0, 12.0, 6.0));
    assert!((wanted(None, true, false) - 1.32).abs() < 1e-5);
    assert_eq!((towards(6.0, 12.0, 1.0), towards(6.0, 1.0, 1.0), towards(6.0, 6.5, 1.0)), (7.6, 3.0, 6.5));
    assert_eq!((tremble(0.22), tremble(9.0)), (0.0, 0.036));
}
