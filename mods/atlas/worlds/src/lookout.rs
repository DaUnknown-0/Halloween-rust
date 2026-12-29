//! Forest: one climbs the raised hide, stands small and high above the others, walks about on its deck and sees three times as far. Not in fog, not in the dark.
use crate::air;
use crate::between::{self, weather, Weather};
use atlas_base::{figure, peers, prelude::*, props, view};
use figure::smooth;
use std::collections::{BTreeMap, BTreeSet};
use uses::Spot;

const OP: u8 = 12;
const FOOT: Vector2 = v2(12.95, 2.3);
const HATCH: Vector2 = v2(12.95, 2.82);
/// Where feet can be on the deck.
const DECK: (Vector2, Vector2) = (v2(12.52, 2.78), v2(14.08, 4.08));
const CLIMB: f32 = 0.9;
const SMALL: f32 = 0.5;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage { Down, Climbing, Up, Descending }
/// `p`: how far up the ladder. `up`: everybody who is on it, `lifts`: how high the others are shown.
struct State { stage: Cell<Stage>, p: Cell<f32>, walk: Cell<Option<Vector2>>, look: Cell<Vector2>, up: RefCell<BTreeSet<u8>>, lifts: RefCell<BTreeMap<u8, f32>>, roof: Held<SpriteRenderer>, alpha: Cell<f32>, spots: RefCell<Option<(Spot, Spot)>> }
static S: MainCell<State> = MainCell::new(State { stage: Cell::new(Stage::Down), p: Cell::new(0.0), walk: Cell::new(None), look: Cell::new(Vector2::ZERO), up: RefCell::new(BTreeSet::new()), lifts: RefCell::new(BTreeMap::new()), roof: Held::new(SpriteRenderer::NULL), alpha: Cell::new(1.0), spots: RefCell::new(None) });
static F: Feature = Feature::new("lookout", |d| d.key == "wald", built, || {
    S.stage.set(Stage::Down);
    S.p.set(0.0);
    S.walk.set(None);
    S.look.set(Vector2::ZERO);
    S.up.borrow_mut().clear();
    S.lifts.borrow_mut().clear();
    S.roof.set(SpriteRenderer::NULL);
    S.alpha.set(1.0);
    S.spots.take();
}).sees(|_| if S.p.get() > 0.0 && weather() != Weather::Fog && !frame::lights_out() { air::lerp(1.0, 3.0, smooth(S.p.get())) } else { 1.0 });
pub fn start() {
    place::add(&F);
    rpc::register(OP, |r, from| {
        let (id, up) = (r.ReadByte(), r.ReadBoolean());
        if F.live() && from.alive() && from.PlayerId() == id { if up { S.up.borrow_mut().insert(id); } else { S.up.borrow_mut().remove(&id); } }
    });
    // who came later does not know that I am up here
    peers::on_arrival(|| if S.stage.get() != Stage::Down { if let Some(me) = now::me() { say(me, true); } });
}
fn built() {
    for (kind, line) in [("hochsitz_front", 1.7), ("hochsitz_roof", 1.6)] {
        let Some((_, r, _)) = props::of_kind(kind).into_iter().next() else { continue };
        r.transform().set_position(r.transform().position().with_z(place::depth(line)));
        if kind == "hochsitz_roof" { S.roof.set(r); }
    }
    let down = uses::spot(middle(DECK), 2.5, "CLIMB DOWN", "task_climb_button.png", descend).first();
    down.on(false);
    *S.spots.borrow_mut() = Some((uses::spot(FOOT, 1.6, "CLIMB", "task_climb_button.png", climb), down));
}
fn middle(r: (Vector2, Vector2)) -> Vector2 { (r.0 + r.1) * 0.5 }
/// From feet to the place of a player.
fn body(feet: Vector2) -> Vector2 { feet + v2(0.0, place::feet()) }
/// How high the deck is on the picture. Whoever is small has his feet closer to his middle.
fn height() -> f32 { 2.2 * 0.55 - place::feet() * (1.0 - SMALL) }

fn say(me: PlayerControl, up: bool) {
    let id = me.PlayerId();
    if up { S.up.borrow_mut().insert(id); } else { S.up.borrow_mut().remove(&id); }
    rpc::send(OP, |w| { w.Write_Byte(id); w.Write(up); });
}
fn stage(s: Stage) { S.stage.set(s); if let Some((up, down)) = &*S.spots.borrow() { up.on(s == Stage::Down); down.on(s == Stage::Up); } }
fn climb() {
    let Some(me) = now::me().filter(|_| S.stage.get() == Stage::Down) else { return };
    me.NetTransform().RpcSnapTo(FOOT);
    figure::stop(me);
    me.set_moveable(false);
    S.walk.set(None);
    stage(Stage::Climbing);
    say(me, true);
    TICK.wake();
}
fn descend() {
    if matches!(S.stage.get(), Stage::Down | Stage::Descending) { return; }
    S.walk.set((S.stage.get() == Stage::Up).then(|| body(HATCH)));
    stage(Stage::Descending);
    if let Some(me) = now::me() { me.set_moveable(false); figure::stop(me); }
}
/// Back at the foot of the ladder. `free`: he may walk now.
fn down(me: PlayerControl, free: bool) {
    stage(Stage::Down);
    S.p.set(0.0);
    S.walk.set(None);
    S.look.set(Vector2::ZERO);
    view::restore();
    if !now::meeting() { me.NetTransform().RpcSnapTo(FOOT); }
    lift(me, 0.0);
    figure::solid(me, true);
    if free { me.set_moveable(true); }
    say(me, false);
}
fn lift(p: PlayerControl, by: f32) { let k = (by / height().max(0.01)).clamp(0.0, 1.0); figure::pose(p, v2(0.0, by), air::lerp(1.0, SMALL, k), 0.0); }

every_frame! { TICK @4; while { F.live() } {
    let (Some(me), dt) = (frame::me(), engine::delta_time()) else { return };
    if S.stage.get() != Stage::Down { stay(); mine(me, dt); }
    if !S.up.borrow().is_empty() || !S.lifts.borrow().is_empty() { stay(); others(dt); }
    // one looks through the roof when somebody is up there, and when one stands behind it
    let behind = me.at.x > 12.1 && me.at.x < 14.5 && me.at.y > 4.25 && me.at.y < 6.6;
    let (old, to) = (S.alpha.get(), if behind || S.stage.get() != Stage::Down || !S.up.borrow().is_empty() { 0.25 } else { 1.0 });
    if old == to || !S.roof.get().alive() { return; }
    stay();
    S.alpha.set(if old < to { (old + dt * 4.0).min(to) } else { (old - dt * 4.0).max(to) });
    S.roof.get().set_color(S.roof.get().color().alpha(S.alpha.get()));
} }
fn mine(m: frame::Me, dt: f32) {
    let me = m.who;
    if m.dead || frame::meeting() { return down(me, m.dead && !now::meeting()); }
    let busy = Minigame::Instance().alive();
    if busy { descend(); }
    let on_ladder = |p: f32| { S.p.set(p); figure::put(me, Vector2::lerp(FOOT, body(HATCH), smooth(p))); };
    let there = || S.walk.get().is_none_or(|to| { let t = figure::walk(me, to, 2.4, dt); if t { S.walk.set(None); } t });
    match S.stage.get() {
        Stage::Climbing => {
            on_ladder((S.p.get() + dt / CLIMB).min(1.0));
            if S.p.get() >= 1.0 {
                stage(Stage::Up);
                let taken: Vec<Vector2> = frame::all().iter().filter(|p| !p.me && !p.dead && S.up.borrow().contains(&p.id)).map(|p| p.who.transform().position().xy()).collect();
                S.walk.set(Some(free_spot(&taken, place::feet())));
            }
        }
        Stage::Up => {
            there();
            let (at, up) = (me.transform().position().xy(), v2(0.0, place::feet()));
            let on = v2(at.x.clamp(DECK.0.x, DECK.1.x), at.y.clamp(DECK.0.y + up.y, DECK.1.y + up.y));
            if (on - at).sqr_magnitude() > 1e-8 {
                me.transform().set_position(on.xy0().with_z(me.transform().position().z));
                if let Some(b) = me.MyPhysics().live().and_then(|p| p.body().live()) { b.set_position(on); }
            }
        }
        // the ladder begins in the frame after he has reached the hatch
        Stage::Descending if S.walk.get().is_some() => { there(); }
        _ => { on_ladder((S.p.get() - dt / CLIMB).max(0.0)); if S.p.get() <= 0.0 { return down(me, true); } }
    }
    let free = S.stage.get() == Stage::Up && S.walk.get().is_none() && !busy;
    if me.moveable() != free { me.set_moveable(free); }
    let k = smooth(S.p.get());
    view::zoom(6.0, k);
    // further ahead where he stands at the railing
    let d = me.transform().position().xy() - body(middle(DECK));
    let half = (DECK.1 - DECK.0) * 0.5;
    let d = if S.stage.get() == Stage::Up { Vector2::ZERO.move_towards(v2(d.x / half.x, d.y / half.y), 1.0) } else { Vector2::ZERO };
    S.look.set(Vector2::move_towards(S.look.get(), d, dt * 2.5));
    view::offset(S.look.get() * (4.0 * k));
    lift(me, k * height());
    figure::solid(me, false);
}
fn others(dt: f32) {
    let (all, meeting, high) = (frame::all(), frame::meeting(), height());
    S.up.borrow_mut().retain(|id| all.iter().any(|p| p.id == *id && !p.dead));
    let mut lifts = S.lifts.borrow_mut();
    lifts.retain(|id, _| all.iter().any(|p| p.id == *id));
    for p in all.iter().filter(|p| !p.me && !between::riding(p.id)) {
        let up = S.up.borrow().contains(&p.id) && !meeting;
        if !up && !lifts.contains_key(&p.id) { continue; }
        let l = lifts.entry(p.id).or_insert(0.0);
        let step = dt * high / CLIMB;
        *l = if up { (*l + step).min(high) } else if p.dead { 0.0 } else { (*l - step).max(0.0) };
        let l = *l;
        lift(p.who, l);
        figure::solid(p.who, !up);
        if l <= 0.0 && !up { lifts.remove(&p.id); }
    }
}
/// Beside those who are up already, as near to the hatch as it goes.
fn free_spot(taken: &[Vector2], feet: f32) -> Vector2 {
    let (hatch, up) = (HATCH + v2(0.0, feet), v2(0.0, feet));
    let steps = |a: f32, b: f32| (0..=((b - a) / 0.08 + 0.001) as i32).map(move |i| a + i as f32 * 0.08);
    let score = |q: Vector2| taken.iter().map(|o| (*o - q).magnitude()).fold(10.0, f32::min).min(0.32) * 10.0 - (q - hatch).magnitude();
    steps(DECK.0.x, DECK.1.x).flat_map(|x| steps(DECK.0.y, DECK.1.y).map(move |y| v2(x, y) + up)).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(hatch)
}

il2::on_test! {
    // `do tormods lookout up|down|walk 13 4|other`: `other` puts somebody else on it
    "lookout" => |a| {
        let n = |i: usize| a.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        match a.first().copied().unwrap_or("") {
            "up" => climb(),
            "down" => descend(),
            "walk" => S.walk.set(Some(body(v2(n(1), n(2))))),
            "other" => if let Some(p) = frame::all().iter().find(|p| !p.me && !p.dead) { S.up.borrow_mut().insert(p.id); p.who.NetTransform().SnapTo(body(HATCH)); },
            _ => (),
        }
        format!("lookout {:?}, p {:.2}, up {:?}, look {:.2}/{:.2}", S.stage.get(), S.p.get(), S.up.borrow(), S.look.get().x, S.look.get().y)
    };
}

#[cfg(test)]
#[test]
fn nobody_stands_on_another() {
    let a = free_spot(&[], 0.36);
    assert!((a - (HATCH + v2(0.0, 0.36))).magnitude() < 0.08);
    let b = free_spot(&[a], 0.36);
    assert!((b - a).magnitude() >= 0.31, "{b:?}");
    let c = free_spot(&[a, b], 0.36);
    assert!((c - a).magnitude() >= 0.31 && (c - b).magnitude() >= 0.31);
}
