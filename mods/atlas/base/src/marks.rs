//! The task marks on the overview: a small sign for every kind of task, and which step of it is next.
use crate::place;
use crate::{art, options};
use common::ui::paint_colors;
use game::*;
use il2::prelude::*;
use std::collections::BTreeMap;

struct Mark { icon: Gc<PooledMapIcon>, task: Gc<PlayerTask>, old: Gc<Sprite>, base: Option<Color>, step: Gc<SpriteRenderer>, shown: Cell<i32>, alpha: Cell<f32>, ours: bool }
struct State { marks: RefCell<Vec<Mark>>, digits: RefCell<BTreeMap<i32, Gc<Sprite>>>, own: RefCell<Vec<usize>>, game: Held<Sprite> }
static S: MainCell<State> = MainCell::new(State { marks: RefCell::new(Vec::new()), digits: RefCell::new(BTreeMap::new()), own: RefCell::new(Vec::new()), game: Held::new(Sprite::NULL) });
pub(crate) fn gone() { S.marks.borrow_mut().clear(); S.game.set(Sprite::NULL); }
fn on() -> bool { place::active() && options::MAP_ICONS.get() }

fn sign(t: TaskTypes) -> &'static str {
    match t {
        TaskTypes::FixWiring => "wires", TaskTypes::SwipeCard => "card", TaskTypes::CalibrateDistributor => "dial", TaskTypes::ChartCourse => "route", TaskTypes::CleanO2Filter => "clean",
        TaskTypes::DivertPower => "power", TaskTypes::PrimeShields => "lamp", TaskTypes::StabilizeSteering => "steer", TaskTypes::UnlockManifolds => "valve", TaskTypes::UploadData => "data",
        TaskTypes::AlignEngineOutput => "gear", TaskTypes::ClearAsteroids => "target", TaskTypes::EmptyGarbage | TaskTypes::EmptyChute => "bin", TaskTypes::FuelEngines => "fuel",
        TaskTypes::InspectSample => "sample", TaskTypes::StartReactor => "start", TaskTypes::SubmitScan => "scan", _ => "other",
    }
}
fn list(o: MapTaskOverlay) -> Vec<(String, PooledMapIcon)> { if o.data().is_null() { Vec::new() } else { o.data().iter().map(|(k, v)| (k.to_string(), v)).collect() } }
patch! { SHOW = MapTaskOverlay::M_Show, (this: MapTaskOverlay); prefix { restore(); Run } }
patch! { HIDE = MapTaskOverlay::M_Hide, (this: MapTaskOverlay); postfix { restore() } }
patch! { PUT = MapTaskOverlay::M_SetIconLocation, (this: MapTaskOverlay, task: PlayerTask); while { on() } state (before: Vec<(String, PooledMapIcon)>);
    prefix { before = list(this); Run }
    postfix { if task.alive() { for (k, i) in list(this) { if i.alive() && !before.iter().any(|b| b.0 == k && b.1.same(i)) { mark(i, task); } } } }
}
fn mark(icon: PooledMapIcon, task: PlayerTask) {
    let Some(r) = icon.rend().live() else { return };
    let old = { let mut l = S.marks.borrow_mut(); l.iter().position(|m| m.icon.get().same(icon)).map(|i| l.remove(i)) };
    if let Some(m) = old { undo(&m); }
    let now = r.sprite();
    let theirs = now.alive() && !S.own.borrow().contains(&(now.0 as usize));
    if theirs { S.game.set(now); }
    let old = if theirs { now } else { S.game.get() };
    let step = icon.transform().Find(Str::new("Atlas_MapStep")).live().map_or(SpriteRenderer::NULL, |t| t.get::<SpriteRenderer>());
    let mut m = Mark { icon: Gc::new(icon), task: Gc::new(task), old: Gc::new(old), base: None, step: Gc::new(step), shown: Cell::new(0), alpha: Cell::new(-1.0), ours: false };
    let urgent = PlayerTask::TaskIsEmergency(task) || !task.cast::<SabotageTask>().is_null();
    let file = format!("task_map_{}.png", sign(task.TaskType()));
    if !urgent && old.alive() && art::exists_own(&file) {
        let s = art::own(&file, old.bounds().extents.x * 2.0, art::Look::SOFT);
        if s.alive() {
            if !S.own.borrow().contains(&(s.0 as usize)) { S.own.borrow_mut().push(s.0 as usize); }
            m.ours = true;
            r.set_sprite(s);
            r.set_color(Color::WHITE.alpha(r.color().a));
            if let Some(p) = icon.alphaPulse().live() { let c = p.baseColor(); m.base = Some(c); p.set_baseColor(Color::WHITE.alpha(c.a)); }
        }
    }
    number(&mut m);
    S.marks.borrow_mut().push(m);
}
fn undo(m: &Mark) {
    let Some(icon) = m.icon.get().live() else { return };
    if let Some(r) = icon.rend().live() { if m.ours && m.old.alive() { r.set_sprite(m.old.get()); } }
    if let (Some(c), Some(p)) = (m.base, icon.alphaPulse().live()) { let b = p.baseColor(); if (b.r, b.g, b.b) == (1.0, 1.0, 1.0) { p.set_baseColor(c); } }
    if m.step.alive() { m.step.gameObject().SetActive(false); }
}
fn restore() { for m in S.marks.take() { undo(&m); } }
/// Which step comes next, 0 for tasks with one step.
fn next(t: PlayerTask) -> i32 { t.live().and_then(|t| t.cast::<NormalPlayerTask>().some()).filter(|n| n.MaxStep() > 1 && !n.IsComplete()).map_or(0, |n| (n.taskStep() + 1).clamp(1, n.MaxStep())) }
fn number(m: &mut Mark) {
    let n = if m.ours { next(m.task.get()) } else { 0 };
    m.shown.set(n);
    let Some(icon) = m.icon.get().live() else { return };
    if n == 0 { if m.step.alive() { m.step.gameObject().SetActive(false); } return; }
    if !m.step.alive() { m.step = Gc::new(place::child(icon.gameObject(), "Atlas_MapStep", icon.gameObject().layer()).add::<SpriteRenderer>()); }
    let (r, w) = (m.step.get(), if m.old.alive() { m.old.bounds().extents.x * 2.0 } else { 0.3 });
    let t = r.transform();
    r.gameObject().set_layer(icon.gameObject().layer());
    t.set_localPosition(v3(w * 0.33, -w * 0.33, -0.01));
    t.set_localRotation(Quaternion::IDENTITY);
    t.set_localScale(Vector3::ONE * (w * 0.52));
    r.set_sprite(digit(n));
    if let Some(b) = icon.rend().live() { r.set_sortingLayerID(b.sortingLayerID()); r.set_sortingOrder(b.sortingOrder() + 1); }
    r.set_color(Color::WHITE);
    r.gameObject().SetActive(true);
}
every_frame! { STEPS; while { !S.marks.borrow().is_empty() } {
    let check = engine::frame_count() % 16 == 0;
    for m in S.marks.borrow_mut().iter_mut().filter(|m| m.ours && m.icon.alive()) {
        if check && next(m.task.get()) != m.shown.get() { number(m); }
        if m.shown.get() > 0 && m.step.alive() { if let Some(r) = m.icon.rend().live() { let a = r.color().a.max(0.6); if m.alpha.replace(a) != a { m.step.set_color(m.step.color().alpha(a)); } } }
    }
} }

const GLYPHS: [[u8; 5]; 10] = [[7, 5, 5, 5, 7], [2, 6, 2, 2, 7], [7, 1, 7, 4, 7], [7, 1, 7, 1, 7], [5, 5, 7, 1, 1], [7, 4, 7, 1, 7], [7, 4, 7, 5, 7], [7, 1, 1, 2, 2], [7, 5, 7, 5, 7], [7, 5, 7, 1, 7]];
/// A number on a light disc.
fn digit(n: i32) -> Sprite {
    if let Some(s) = S.digits.borrow().get(&n).and_then(|s| s.get().live()) { return s; }
    const N: f32 = 48.0;
    let digits: Vec<usize> = n.to_string().bytes().map(|b| (b - b'0') as usize).collect();
    let cols = digits.len() as f32 * 4.0 - 1.0;
    let cell = (1.0f32 / 5.0).min(1.25 / cols);
    let cover = |d: f32| (0.5 - d * N * 0.5).clamp(0.0, 1.0);
    let ink = |x: f32, y: f32| { let (gx, gy) = ((x + cols * cell * 0.5) / cell, (y + 5.0 * cell * 0.5) / cell); gx >= 0.0 && gy >= 0.0 && gx < cols && gy < 5.0 && gx as usize % 4 != 3 && GLYPHS[digits[gx as usize / 4]][gy as usize] & 4 >> (gx as usize % 4) != 0 };
    let t = paint_colors(48, 48, |x, y| {
        let at = |v: f32| v / N * 2.0 - 1.0;
        let d = (at(x) * at(x) + at(y) * at(y)).sqrt();
        let hit = (0..16).filter(|i| ink(at(x - 0.5 + ((i % 4) as f32 + 0.5) / 4.0), at(y - 0.5 + ((i / 4) as f32 + 0.5) / 4.0))).count() as f32 / 16.0;
        Color::lerp(Color::rgb(1.0, 0.97, 0.88), Color::rgb(0.11, 0.09, 0.07), (cover(d - 0.96) - cover(d - 0.80)).clamp(0.0, 1.0) + hit).alpha(cover(d - 0.96))
    });
    keep(t);
    let s = art::cut(t, art::whole(t), v2(0.5, 0.5), N);
    keep(s);
    S.digits.borrow_mut().insert(n, Gc::new(s));
    s
}
