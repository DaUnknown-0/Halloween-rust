//! Forest: one minute after the start it gets dark, slowly, over five minutes. Everybody sees a little less far, fireflies come out over the clearings.
use crate::air::{self, Dice};
use atlas_base::{map::inside, prelude::*};

const START: f32 = 60.0;
const LASTS: f32 = 300.0;
const SIGHT: f32 = 0.82;
struct Fly { r: Gc<SpriteRenderer>, t: Gc<Transform>, home: Vector2, seed: f32, range: f32 }
struct State { since: Cell<f32>, flies: RefCell<Vec<Fly>> }
static S: MainCell<State> = MainCell::new(State { since: Cell::new(0.0), flies: RefCell::new(Vec::new()) });
static F: Feature = Feature::new("dusk", |d| d.key == "wald", built, || S.flies.borrow_mut().clear()).sees(|_| air::lerp(1.0, SIGHT, level()));
pub fn start() { place::add(&F) }
/// 0 by day, 1 at night.
pub fn level() -> f32 { atlas_base::figure::smooth(((engine::time() - S.since.get() - START) / LASTS).clamp(0.0, 1.0)) }

fn built() {
    S.since.set(engine::time());
    let d = place::map();
    let areas: Vec<&[Vector2]> = [SystemTypes::Nav, SystemTypes::Comms, SystemTypes::LifeSupp, SystemTypes::Reactor, SystemTypes::Weapons, SystemTypes::Shields].iter().filter_map(|t| d.rooms.iter().find(|r| r.room == *t)).map(|r| &r.area[..]).collect();
    if areas.is_empty() { return; }
    let holder = air::group("Atlas_Dusk", place::SHORT);
    let mut dice = Dice::new(77);
    *S.flies.borrow_mut() = (0..46).map(|i| {
        let a = areas[i % areas.len()];
        let (min, max) = a.iter().fold((a[0], a[0]), |(l, h), p| (v2(l.x.min(p.x), l.y.min(p.y)), v2(h.x.max(p.x), h.y.max(p.y))));
        let home = (0..12).map(|_| v2(dice.range(min.x, max.x), dice.range(min.y, max.y))).find(|p| inside(a, *p)).unwrap_or((min + max) * 0.5);
        let r = place::sprite(holder, &format!("Atlas_Firefly_{i}"), place::SHORT, air::glow(), v3(home.x, home.y, -1.5));
        r.set_color(Color::CLEAR);
        r.transform().set_localScale(Vector3::ONE * dice.range(0.5, 0.75));
        place::mask(r);
        r.set_enabled(false);
        Fly { r: Gc::new(r), t: Gc::new(r.transform()), home, seed: dice.range(0.0, 100.0), range: dice.range(0.6, 1.8) }
    }).collect();
}
every_frame! { TICK @8; while { F.live() } {
    let (night, t) = ((level() * 1.4 - 0.2).clamp(0.0, 1.0), engine::time());
    if night <= 0.0 { return; }
    stay();
    for f in S.flies.borrow().iter().filter(|f| air::on_screen(f.home, 2.2) && f.r.alive()) {
        let s = f.seed;
        let by = v2(air::noise(s, t * 0.12) - 0.5, air::noise(s + 31.0, t * 0.12) - 0.5) * (2.0 * f.range);
        f.t.set_position(v3(f.home.x + by.x, f.home.y + by.y, -1.5));
        let pulse = ((t * (1.1 + s.fract()) + s).sin() * 1.6 - 0.3).clamp(0.0, 1.0);
        if !f.r.enabled() { f.r.set_enabled(true); }
        f.r.set_color(Color::new(0.85, 1.0, 0.45, night * (0.35 + 0.65 * pulse)));
    }
} }
il2::on_test! { "dusk" => |a| { S.since.set(S.since.get() - a.first().and_then(|n| n.parse::<f32>().ok()).unwrap_or(400.0)); format!("dusk {:.2}", level()) }; }
