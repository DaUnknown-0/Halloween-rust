//! Forest: while the reactor is sabotaged its hut burns, less high in the rain.
use crate::between::{weather, Weather};
use crate::{air, shows};
use atlas_base::prelude::*;

struct Flame { r: Gc<SpriteRenderer>, t: Gc<Transform>, at: Vector3 }
struct State { flames: RefCell<Vec<Flame>>, middle: Cell<Vector2> }
static S: MainCell<State> = MainCell::new(State { flames: RefCell::new(Vec::new()), middle: Cell::new(Vector2::ZERO) });
static F: Feature = Feature::new("blaze", |d| d.key == "wald", || (), || S.flames.borrow_mut().clear());
pub fn start() { place::add(&F) }
/// Where it burns.
pub fn middle() -> Option<Vector2> { (!S.flames.borrow().is_empty()).then(|| S.middle.get()) }

every_frame! { TICK @4; while { F.live() } {
    let burns = frame::critical() && sabotage::system::<ReactorSystemType>(SystemTypes::Reactor).is_some_and(|r| r.IsActive());
    if burns == S.flames.borrow().is_empty() { if burns { light() } else { for f in S.flames.take() { if f.r.alive() { UObject::Destroy(f.r.gameObject()); } } } }
    if !burns { return; }
    stay();
    let (now, dt, wet) = (engine::time(), engine::delta_time(), matches!(weather(), Weather::Rain | Weather::Storm));
    for (i, f) in S.flames.borrow().iter().enumerate().filter(|(_, f)| air::on_screen(f.at.xy(), 1.5) && f.r.alive()) {
        let (k, low) = (air::noise(now * 4.0, i as f32 * 1.7), if wet { 0.8 } else { 1.0 });
        f.r.set_color(Color::new(1.0, 0.75 + k * 0.25, 0.5, if wet { 0.55 + k * 0.2 } else { 0.85 + k * 0.15 }));
        f.t.set_localScale(v3((1.1 + k * 0.4) * low, (1.0 + k * 0.8) * low, low));
        if air::chance(dt * 0.6) { smoke(f.at); }
    }
} }
fn light() {
    let d = place::map();
    let Some(a) = d.rooms.iter().find(|r| r.room == SystemTypes::Reactor).map(|r| &r.area) else { return };
    let (min, max) = a.iter().fold((a[0], a[0]), |(l, h), p| (v2(l.x.min(p.x), l.y.min(p.y)), v2(h.x.max(p.x), h.y.max(p.y))));
    S.middle.set((min + max) * 0.5);
    let flame = art::task("task_flame.png", 100.0, v2(0.5, 0.1));
    *S.flames.borrow_mut() = (0..16).map(|_| {
        let p = v2(air::any(min.x + 0.5, max.x - 0.5), air::any(min.y + 0.5, max.y - 0.5));
        let at = v3(p.x, p.y, (p.y + 0.36) / 1000.0 - 0.003);
        let r = place::sprite(place::world(), "Atlas_Fire", place::EFFECTS, flame, at);
        Flame { r: Gc::new(r), t: Gc::new(r.transform()), at }
    }).collect();
}
fn smoke(from: Vector3) {
    let (grey, from) = (Color::new(0.25, 0.22, 0.2, 0.45), v3(from.x, from.y + 0.5, from.z - 0.5));
    let r = shows::picture("task_steam.png", from.xy(), 0.6, grey);
    shows::show(&[r], || 2.5, move |_, r, t| {
        let k = t / 2.5;
        r.transform().set_position(v3(from.x + (t * 2.0).sin() * 0.15, from.y + k * 1.8, from.z));
        r.transform().set_localScale(Vector3::ONE * (0.6 + k * 0.9));
        r.set_color(grey.alpha(0.45 * (1.0 - k)));
    });
}
