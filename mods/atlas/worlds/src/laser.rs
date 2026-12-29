//! Museum: a thin red beam in every second doorway. It flares up when somebody walks through, and the security screens show where and when.
use crate::air::{self, Steps};
use alarm::words;
use atlas_base::map::{mid, Door};
use atlas_base::prelude::*;

struct Beam { a: Vector2, b: Vector2, at: String, r: Gc<SpriteRenderer>, flash: Cell<f32>, shown: Cell<Color> }
struct Log { of: Gc<SurveillanceMinigame>, text: Gc<TextMeshPro>, next: f32, dark: bool }
struct State { beams: RefCell<Vec<Beam>>, steps: RefCell<Steps>, trips: RefCell<Vec<(f32, usize)>>, log: RefCell<Option<Log>> }
static S: MainCell<State> = MainCell::new(State { beams: RefCell::new(Vec::new()), steps: RefCell::new(Steps::new()), trips: RefCell::new(Vec::new()), log: RefCell::new(None) });
static F: Feature = Feature::new("lasers", |d| d.key == "museum", built, || { S.beams.borrow_mut().clear(); S.steps.borrow_mut().clear(); S.trips.borrow_mut().clear(); S.log.take(); });
pub fn start() { place::add(&F) }

/// The doorways in the order of the map file, `true` where one walks through sideways.
pub fn doorways(d: &Def) -> Vec<(&Door, bool)> { d.doors_v.iter().map(|s| (s, true)).chain(d.doors_h.iter().map(|s| (s, false))).collect() }
pub fn ends(s: &Door, upright: bool) -> (Vector2, Vector2) { let half = if upright { v2(0.0, s.length / 2.0) } else { v2(s.length / 2.0, 0.0) }; (s.at - half, s.at + half) }
fn built() {
    let d = place::map();
    let holder = air::group("Atlas_Lasers", place::EFFECTS);
    *S.beams.borrow_mut() = doorways(&d).into_iter().enumerate().step_by(2).map(|(i, (s, upright))| {
        let (a, b) = ends(s, upright);
        let r = place::sprite(holder, &format!("Atlas_Laser_{i}"), place::EFFECTS, air::white(), v3(s.at.x, s.at.y, 8.4));
        r.transform().set_localScale(if upright { v3(0.05, s.length, 1.0) } else { v3(s.length, 0.05, 1.0) });
        r.set_color(Color::new(1.0, 0.1, 0.1, 0.3)); // seen on the security screens before the player comes near
        place::mask(r);
        let at = d.rooms.iter().min_by(|x, y| (mid(&x.area) - s.at).sqr_magnitude().total_cmp(&(mid(&y.area) - s.at).sqr_magnitude())).map_or("Hall".into(), |r| r.name.clone());
        Beam { a, b, at, r: Gc::new(r), flash: Cell::new(0.0), shown: Cell::new(Color::CLEAR) }
    }).collect();
}
// Nobody gets through a doorway in four frames, and the way since the last look is checked as a whole. The scanner is told too: one look at everybody is enough
every_frame! { WALKED @4; while { F.live() } {
    let (now, beams) = (engine::time(), S.beams.borrow());
    S.steps.borrow_mut().walked(|p, before| {
        crate::scanner::walked(p.id, before, p.at);
        for (i, l) in beams.iter().enumerate().filter(|(_, l)| air::cross(before, p.at, l.a, l.b)) {
            l.flash.set(now + 1.0);
            let mut trips = S.trips.borrow_mut();
            trips.push((now, i));
            if trips.len() > 20 { trips.remove(0); }
        }
    });
} }
every_frame! { TICK @2; while { F.live() } {
    let now = engine::time();
    for (i, l) in S.beams.borrow().iter().enumerate() {
        let f = (l.flash.get() - now).max(0.0);
        if f <= 0.0 && !air::on_screen((l.a + l.b) * 0.5, 2.0) { continue; }
        let f = if f > 0.0 && air::seen(l.a, l.b) { f } else { 0.0 };
        let c = Color::new(1.0, 0.1 + 0.4 * f, 0.1, 0.25 + 0.1 * (now * 3.0 + i as f32).sin() + 0.7 * f);
        let old = l.shown.get();
        if (c.a - old.a).abs() < 0.004 && (c.g - old.g).abs() < 0.002 { continue; }
        l.shown.set(c);
        if l.r.alive() { l.r.set_color(c); }
    }
} }

// Everybody who opens the screens can read who walked where
patch! { SCREENS = SurveillanceMinigame::M_Update, (this: SurveillanceMinigame); while { F.live() } postfix {
    let parent = this.Viewables().live().map_or(this.transform(), |v| v.transform());
    if !parent.gameObject().activeInHierarchy() { return; }
    let mut log = S.log.borrow_mut();
    if !log.as_ref().is_some_and(|l| l.of.get().same(this) && l.text.alive()) { *log = Some(Log { of: Gc::new(this), text: Gc::new(board(this, parent)), next: 0.0, dark: false }); }
    let Some(l) = log.as_mut() else { return };
    let (now, dark) = (engine::time(), this.isStatic());
    if now < l.next && dark == l.dark { return; }
    (l.next, l.dark) = (now + 0.25, dark);
    let dark = dark || sabotage::system::<HudOverrideSystemType>(SystemTypes::Comms).is_some_and(|c| c.IsActive());
    let new = said(dark, now, &S.trips.borrow(), |i| S.beams.borrow()[i].at.clone());
    if !l.text.text().is(&new) { l.text.set_text(Str::new(&new)); }
} }
fn said(dark: bool, now: f32, trips: &[(f32, usize)], name: impl Fn(usize) -> String) -> String {
    if dark { return "LASER LOG:  NO SIGNAL".into(); }
    let l: Vec<String> = trips.iter().rev().take(4).take_while(|t| now - t.0 <= 90.0).map(|t| format!("{} {}s", name(t.1), (now - t.0) as i32)).collect();
    if l.is_empty() { "LASER LOG:  no trips".into() } else { format!("LASER LOG:  {}", l.join("  |  ")) }
}
/// A line below the screens, in front of everything there.
fn board(this: SurveillanceMinigame, parent: Transform) -> TextMeshPro {
    let layer = this.gameObject().layer();
    let o = place::child(parent.gameObject(), "Atlas_SurvLog", layer);
    let at = this.transform().position();
    let z = this.FillQuad().live().map_or(f32::MAX, |q| q.transform().position().z - 0.5).min(at.z - 10.5);
    o.transform().set_position(v3(at.x, at.y - 1.72, z));
    let (order, sorting) = this.all_in_children::<SpriteRenderer>(true).iter().filter(|r| r.alive()).map(|r| (r.sortingOrder(), r.sortingLayerID())).max_by_key(|r| r.0).filter(|r| r.0 >= 0).unwrap_or((0, 0));
    let bar = place::child(o, "bar", layer).add::<SpriteRenderer>();
    bar.set_sprite(air::white());
    bar.transform().set_localScale(v3(7.6, 0.34, 1.0));
    bar.set_color(Color::new(0.04, 0.06, 0.05, 0.92));
    bar.set_sortingLayerID(sorting);
    bar.set_sortingOrder(order + 1);
    let t = place::child(o, "text", layer);
    t.transform().set_localPosition(v3(0.0, 0.0, -0.05));
    let t = words(t, 1.5, v2(7.4, 0.4), order + 2);
    t.set_color(Color::rgb(0.55, 1.0, 0.6));
    t.set_sortingLayerID(sorting);
    t
}

il2::on_test! {
    // `do tormods laser 0 a`, then `laser 0 b`: walks through the first one
    "laser" => |a| {
        let all = S.beams.borrow();
        if let (Some(l), Some(me)) = (all.get(a.first().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0)), now::me()) { me.NetTransform().RpcSnapTo(beside(l.a, l.b, a.get(1) == Some(&"b"))); }
        format!("lasers {}, {}", all.len(), said(false, engine::time(), &S.trips.borrow(), |i| all[i].at.clone()))
    };
}
// `do tormods cams`: opens the security screens
il2::on_test! {
    "cams" => |_| {
        let Some(m) = UObject::find_all::<SystemConsole>(false).iter().filter(|c| c.alive()).map(|c| c.MinigamePrefab()).find(|m| m.alive() && m.cast::<SurveillanceMinigame>().some().is_some()) else { return "none".into() };
        let m = instantiate(m, Camera(engine::main_camera().0).transform());
        m.transform().set_localPosition(v3(0.0, 0.0, -50.0));
        m.Begin(PlayerTask::NULL);
        "open".into()
    };
}
/// On one side of a doorway or on the other.
pub fn beside(a: Vector2, b: Vector2, far: bool) -> Vector2 { let d = (b - a).normalized(); (a + b) * 0.5 + v2(-d.y, d.x) * if far { 0.6 } else { -0.6 } + v2(0.0, place::feet()) }

#[cfg(test)]
#[test]
fn the_newest_four() {
    let name = |i: usize| format!("R{i}");
    let trips: Vec<(f32, usize)> = (0..6).map(|i| (i as f32 * 20.0, i)).collect();
    assert_eq!(said(false, 101.5, &trips, name), "LASER LOG:  R5 1s  |  R4 21s  |  R3 41s  |  R2 61s");
    assert_eq!(said(false, 175.0, &trips, name), "LASER LOG:  R5 75s");
    assert_eq!(said(false, 300.0, &trips, name), "LASER LOG:  no trips");
    assert_eq!(said(true, 0.0, &trips, name), "LASER LOG:  NO SIGNAL");
}
