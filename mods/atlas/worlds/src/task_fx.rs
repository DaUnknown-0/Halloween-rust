//! Whoever does a task that one can see makes something happen at its console: listed in the map file, or part of museum, forest and carnival.
use crate::{air, shows};
use atlas_base::{map::{FxKind, TaskFx}, prelude::*};
use shows::{fade, show, tremble};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Not twice in this time.
const REST: f32 = 0.25;
const STAGGER: f32 = 0.15;
const FADE_IN: f32 = 0.25;
const FADE_OUT: f32 = 0.4;
/// `lamps`: until when they burn. `lanterns`: the three of the forest hang until the round is over.
struct State { last: RefCell<BTreeMap<i32, f32>>, lamps: RefCell<BTreeMap<i32, Rc<Cell<f32>>>>, lanterns: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { last: RefCell::new(BTreeMap::new()), lamps: RefCell::new(BTreeMap::new()), lanterns: Cell::new(false) });
static F: Feature = Feature::new("task effects", |d| d.built_in || !d.task_fx.0.is_empty(), || (), || { S.last.borrow_mut().clear(); S.lamps.borrow_mut().clear(); S.lanterns.set(false); });
pub fn start() { place::add(&F) }
patch! { PLAY = PlayerControl::M_PlayAnimation, (this: PlayerControl, kind: u8); while { F.live() } postfix {
    let o = GameOptionsManager::Instance();
    let seen = o.is_null() || o.CurrentGameOptions().is_null() || o.CurrentGameOptions().GetBool(BoolOptionNames::VisualTasks);
    if seen && this.alive() { play(TaskTypes(kind as i32), this.GetTruePosition()); }
} }
fn play(task: TaskTypes, from: Vector2) {
    let d = place::map();
    let listed = d.task_fx.get(&task);
    if listed.is_none() && !d.built_in { return; }
    let Some(at) = console(task, from) else { return warning!("[Atlas/Fx] {}: no console for {task:?}", d.key) };
    match listed { Some(fx) => of_file(task, fx, at), None => built_in(&d.key, task, at) }
}
/// The one he stands at.
fn console(task: TaskTypes, from: Vector2) -> Option<Vector2> {
    let one = |c: &Console| c.TaskTypes().iter().any(|t| t == task) || c.ValidTasks().iter().any(|t| !t.is_null() && t.taskType() == task);
    ShipStatus::Instance().live()?.AllConsoles().iter().filter(|c| c.alive()).map(|c| (c, c.transform().position().xy())).filter(|(c, p)| p.y > -200.0 && one(c)).map(|c| c.1).min_by(|a, b| (*a - from).sqr_magnitude().total_cmp(&(*b - from).sqr_magnitude()))
}
fn of_file(task: TaskTypes, fx: &TaskFx, con: Vector2) {
    let now = engine::time();
    if S.last.borrow().get(&task.0).is_some_and(|l| (0.0..REST).contains(&(now - l))) { return; }
    let s = art::task(&fx.art, 100.0, v2(0.5, 0.5));
    if !s.alive() { return warning!("[Atlas/Fx] art '{}' not found", fx.art); }
    S.last.borrow_mut().insert(task.0, now);
    let (at, n, time, c, spread) = (con + fx.shift, fx.count as usize, fx.time, fx.color, fx.spread);
    match fx.kind {
        FxKind::Flash => fade(shows::put(s, at, fx.scale, c), c, time, false),
        FxKind::Puff => {
            let all: Vec<_> = (0..n).map(|i| shows::put(s, at + if i == 0 { Vector2::ZERO } else { v2(air::any(-0.3, 0.3) * spread, air::any(-0.1, 0.15)) }, fx.scale, c.alpha(0.0))).collect();
            let from: Vec<Vector3> = all.iter().map(|r| r.transform().position()).collect();
            show(&all, move || time + (n - 1) as f32 * STAGGER, move |i, r, t| {
                let t = t - i as f32 * STAGGER;
                if t < 0.0 { return; }
                let k = (t / time).min(1.0);
                r.set_color(c.alpha(c.a * (1.0 - k)));
                if k < 1.0 { r.transform().set_position(tremble(from[i], t, i as f32, k)); }
            });
        }
        FxKind::Burst => {
            let all: Vec<_> = (0..n).map(|_| shows::put(s, at, fx.scale, c)).collect();
            let ways: Vec<(Vector2, f32)> = (0..n).map(|i| { let a = (if n == 1 { 90.0 } else { air::lerp(30.0, 150.0, i as f32 / (n - 1) as f32) } + air::any(-8.0, 8.0)).to_radians(); (v2(a.cos(), a.sin()) * air::any(0.8, 1.1), air::any(0.0, core::f32::consts::TAU)) }).collect();
            for (r, w) in all.iter().zip(&ways) { r.set_flipX(w.0.x < 0.0); }
            let (from, reach) = (all[0].transform().position(), spread.max(0.1));
            show(&all, move || time, move |i, r, t| {
                let (k, (d, phase)) = (t / time, ways[i]);
                let across = v2(-d.y, d.x).normalized() * ((t * 16.0 + phase).sin() * 0.08);
                let by = d * (reach * (1.0 - (1.0 - k) * (1.0 - k))) + across;
                r.transform().set_position(v3(from.x + by.x, from.y + by.y, from.z));
                r.set_color(c.alpha(c.a * ((1.0 - k) * 3.0).clamp(0.0, 1.0)));
            });
        }
        FxKind::Lamps => {
            // done again while they still burn: they burn on
            if let Some(end) = S.lamps.borrow().get(&task.0).filter(|e| now < e.get() + FADE_OUT) { return end.set(end.get().max(now + time)); }
            let all: Vec<_> = (0..n).map(|i| shows::put(s, at + v2((i as f32 - (n - 1) as f32 * 0.5) * spread, 0.0), fx.scale, c.alpha(0.0))).collect();
            let end = Rc::new(Cell::new(now + (n - 1) as f32 * STAGGER + FADE_IN + time));
            S.lamps.borrow_mut().insert(task.0, end.clone());
            let also = end.clone();
            show(&all, move || also.get() + FADE_OUT - now, move |i, r, t| r.set_color(c.alpha(c.a * glow(t, i, end.get() - now) * (0.82 + 0.18 * air::noise((now + t) * 7.0, i as f32 * 3.1)))));
        }
    }
}
/// How bright lamp `i` is after `t` seconds; at `end` all go out together.
fn glow(t: f32, i: usize, end: f32) -> f32 { ((t - i as f32 * STAGGER) / FADE_IN).clamp(0.0, 1.0) * (1.0 - ((t - end) / FADE_OUT).clamp(0.0, 1.0)) }

fn built_in(map: &str, task: TaskTypes, at: Vector2) {
    let flash = |file: &str, by: Vector2, c: Color, size: f32, time: f32, rises: bool| fade(shows::picture(file, at + by, size, c), c, time, rises);
    match (task, map) {
        (TaskTypes::ClearAsteroids, "park") => flash("task_park_pop.png", v2(air::any(-0.4, 0.4), 0.9), Color::WHITE, 0.8, 0.45, false),
        (TaskTypes::ClearAsteroids, "wald") => flash("task_lamp_on.png", v2(0.0, 0.9), Color::rgb(1.0, 0.3, 0.3), 0.6, 0.35, false),
        (TaskTypes::ClearAsteroids, _) => flash("task_torch.png", v2(0.0, 0.9), Color::rgb(1.0, 0.95, 0.8), 1.4, 0.35, false),
        (TaskTypes::EmptyGarbage, "park") => flash("task_park_puff.png", v2(0.0, 0.7), Color::WHITE, 1.1, 1.4, true),
        (TaskTypes::EmptyGarbage, _) => flash("task_steam.png", v2(0.0, 0.7), if map == "wald" { Color::rgb(0.55, 0.42, 0.28) } else { Color::rgb(0.75, 0.72, 0.66) }, 1.2, 1.4, true),
        (TaskTypes::PrimeShields, "park") => beams(at),
        (TaskTypes::PrimeShields, "wald") => if !S.lanterns.replace(true) { for i in 0..3 { shows::picture("task_lantern_on.png", at + v2(-0.9 + i as f32 * 0.9, 0.9), 0.45, Color::WHITE); } },
        (TaskTypes::PrimeShields, _) => lasers(at),
        _ => (),
    }
}
/// Museum: a net of laser beams flickers.
fn lasers(at: Vector2) {
    let red = Color::new(1.0, 0.15, 0.15, 0.8);
    let bar = |by: Vector2, w: f32, h: f32| { let r = shows::put(air::white(), at + by, 1.0, red); r.transform().set_localScale(v3(w, h, 1.0)); r };
    let all: Vec<_> = (0..4).flat_map(|i| [bar(v2(-0.6 + i as f32 * 0.4, 0.7), 0.04, 1.2), bar(v2(0.0, 0.2 + i as f32 * 0.3), 1.4, 0.04)]).collect();
    show(&all, || 2.5, move |_, r, t| r.set_color(red.alpha((0.5 + 0.4 * (t * 14.0).sin()) * (1.0 - t / 2.5))));
}
/// Carnival: two spotlights swing. They turn about their foot, 1.1 below the middle of the picture.
fn beams(at: Vector2) {
    let warm = Color::new(1.0, 0.95, 0.75, 0.0);
    let feet = [-0.35, 0.35].map(|x| at + v2(x, 0.4));
    let all = feet.map(|f| shows::picture("task_park_beam.png", f, 1.0, warm));
    show(&all, || 2.8, move |i, r, t| {
        r.set_color(warm.alpha((t * 3.0).clamp(0.0, 1.0) * ((2.8 - t) * 1.5).clamp(0.0, 1.0) * 0.75));
        let turn = (if i == 0 { 1.0 } else { -1.0 }) * (18.0 + 22.0 * (t * 2.2 + i as f32).sin());
        let (s, c) = turn.to_radians().sin_cos();
        let (tr, f) = (r.transform(), feet[i]);
        tr.SetPositionAndRotation(v3(f.x - 1.1 * s, f.y + 1.1 * c, tr.position().z), Quaternion::euler_z(turn));
    });
}

il2::on_test! {
    // `do tormods task_fx 0`: PrimeShields, ClearAsteroids, EmptyGarbage at its first console
    "task_fx" => |a| {
        let task = [TaskTypes::PrimeShields, TaskTypes::ClearAsteroids, TaskTypes::EmptyGarbage][a.first().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0).min(2)];
        let Some(at) = frame::me().and_then(|m| console(task, m.at)) else { return format!("no console for {task:?}") };
        play(task, at);
        format!("{task:?} at {:.1} {:.1}", at.x, at.y)
    };
}
#[cfg(test)]
#[test]
fn lamps() { assert_eq!((glow(0.1, 1, 6.0), glow(0.25, 0, 6.0), glow(3.0, 2, 6.0), glow(6.2, 0, 6.0), glow(6.4, 0, 6.0)), (0.0, 1.0, 1.0, 1.0 - (6.2f32 - 6.0) / 0.4, 0.0)); }
