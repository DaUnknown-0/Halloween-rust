//! What a console still wants from the local player: sparks while a task waits there, a sign with dots when he has to come back, a tick when it is
//! done. Only he sees it, impostors see nothing.
use crate::{art, options, place, rooms};
use common::now;
use game::*;
use il2::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Want { Nothing, Open, Busy, Done }
struct Mark { console: Gc<Console>, types: Vec<TaskTypes>, want: Want, root: Gc<GameObject>, sign: Gc<SpriteRenderer>, sparks: [Gc<SpriteRenderer>; 3], lit: [bool; 3], low: Vector2, high: Vector2, z: f32, pop: Option<f32>, phase: f32,
    /// Tasks he has already done a step of here.
    touched: Vec<usize> }
struct State {
    marks: RefCell<Vec<Mark>>, consoles: Cell<usize>,
    /// What the tasks looked like: object, step, done, sum of the data.
    prints: RefCell<Vec<(usize, i32, bool, i32)>>,
    window: Cell<usize>, used: Cell<(usize, f32)>, full: Cell<f32>, near: RefCell<Vec<usize>>, hidden: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State { marks: RefCell::new(Vec::new()), consoles: Cell::new(usize::MAX), prints: RefCell::new(Vec::new()), window: Cell::new(0), used: Cell::new((0, -99.0)), full: Cell::new(0.0), near: RefCell::new(Vec::new()), hidden: Cell::new(false) });

pub(crate) fn gone() {
    for m in S.marks.take() { if m.root.alive() { UObject::Destroy(m.root.get()); } }
    S.prints.borrow_mut().clear();
    S.near.borrow_mut().clear();
    S.consoles.set(usize::MAX);
    S.full.set(0.0);
}
patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); while { place::active() } postfix { gone(); } }

fn at(o: impl Is<Component>) -> Vector3 { o.up().transform().position() }
fn consoles(ship: ShipStatus) {
    let all = ship.AllConsoles();
    if S.consoles.replace(all.len()) == all.len() { return; }
    S.full.set(0.0);
    let mut marks = S.marks.borrow_mut();
    marks.retain(|m| { let there = m.console.alive() && all.iter().any(|c| c.same(m.console.get())); if !there && m.root.alive() { UObject::Destroy(m.root.get()); } there });
    for (i, c) in all.iter().enumerate().filter(|(_, c)| c.alive()) {
        if marks.iter().any(|m| m.console.same(c)) || at(c).y < -250.0 || rooms::is_sabotage(c) { continue; }
        let types: Vec<TaskTypes> = c.TaskTypes().iter().chain(c.ValidTasks().iter().filter(|s| !s.is_null()).map(|s| s.taskType())).collect();
        if types.is_empty() { continue; }
        marks.push(Mark { console: Gc::new(c), types, want: Want::Nothing, root: Gc::empty(GameObject::NULL), sign: Gc::empty(SpriteRenderer::NULL), sparks: [const { Gc::empty(SpriteRenderer::NULL) }; 3], lit: [true; 3], low: Vector2::ZERO, high: Vector2::ZERO, z: 0.0, pop: None, phase: (i as f32 * 0.37) % 1.0, touched: Vec::new() });
    }
}
fn mine() -> Vec<NormalPlayerTask> { now::me().map(|m| m.myTasks().iter().filter(|t| t.alive()).filter_map(|t| t.cast::<NormalPlayerTask>().some()).collect()).unwrap_or_default() }
/// Has a task moved on? Then the console he used last gets the credit.
fn changed(tasks: &[NormalPlayerTask]) -> bool {
    let new: Vec<(usize, i32, bool, i32)> = tasks.iter().map(|t| (t.0 as usize, t.taskStep(), t.IsComplete(), t.Data().iter().fold(0i32, |s, b| s.wrapping_mul(31).wrapping_add(b as i32)))).collect();
    let mut old = S.prints.borrow_mut();
    if *old == new { return false; }
    let (console, when) = S.used.get();
    if S.window.get() != 0 || engine::time() - when <= 4.0 {
        for (p, t) in new.iter().zip(tasks) {
            if !old.iter().any(|o| o.0 == p.0 && o != p) { continue; }
            if let Some(m) = S.marks.borrow_mut().iter_mut().find(|m| m.console.0 as usize == console && m.types.contains(&t.TaskType())) { if !m.touched.contains(&p.0) { m.touched.push(p.0); } }
        }
    }
    *old = new;
    true
}
fn want(m: &Mark, left: &[NormalPlayerTask]) -> Want {
    let mut open = false;
    for t in left.iter().filter(|t| m.types.contains(&t.TaskType()) && t.ValidConsole(m.console.get())) { if m.touched.contains(&(t.0 as usize)) { return Want::Busy; } open = true; }
    if open { return Want::Open; }
    if m.touched.is_empty() { return Want::Nothing; }
    if left.iter().any(|t| m.types.contains(&t.TaskType()) && later(m.console.get(), *t)) { Want::Busy } else { Want::Done }
}
/// Is this console needed again in a later step?
fn later(c: Console, t: NormalPlayerTask) -> bool {
    let (kind, steps) = (t.TaskType(), t.taskStep().max(0)..t.MaxStep());
    if c.ValidTasks().iter().any(|s| !s.is_null() && s.taskType() == kind) { return steps.into_iter().any(|s| rooms::serves(c, kind, s)); }
    kind != TaskTypes::FixWiring || t.Data().iter().enumerate().any(|(i, id)| steps.contains(&(i as i32)) && id as i32 == c.ConsoleId())
}
impl Mark {
    fn set(&mut self, w: Want, pop: bool) {
        if self.want == w { return; }
        self.want = w;
        self.pop = None;
        if w == Want::Nothing { if self.root.alive() { self.root.SetActive(false); } return; }
        if !self.root.alive() { self.draw(); }
        self.put();
        self.root.SetActive(true);
        let sign = w != Want::Open;
        for (s, on) in [(&self.sign, sign), (&self.sparks[0], !sign), (&self.sparks[1], !sign), (&self.sparks[2], !sign)] { s.gameObject().SetActive(on); }
        if !sign { for s in &self.sparks { s.set_sprite(art::own("task_state_spark.png", 0.22, art::Look::SOFT)); } return; }
        self.sign.set_sprite(art::own(if w == Want::Busy { "task_state_busy.png" } else { "task_state_done.png" }, 0.30, art::Look::SOFT));
        self.pop = (w == Want::Done && pop).then(engine::time);
        let start = self.pop.is_some();
        self.sign.transform().set_localScale(Vector3::ONE * if start { 0.3 } else { 1.0 });
        self.sign.set_color(if start { Color::new(1.0, 1.0, 1.0, 0.0) } else { Color::WHITE });
    }
    fn draw(&mut self) {
        let root = GameObject::named("Atlas_ConsoleState");
        root.set_layer(place::EFFECTS);
        root.transform().SetParent_Transform_Boolean(ShipStatus::Instance().transform(), true);
        let image = self.console.Image().live();
        let make = |name: &str| { let r = place::child(root, name, place::EFFECTS).add::<SpriteRenderer>(); if let Some(i) = image { r.set_sortingLayerID(i.sortingLayerID()); r.set_sortingOrder(i.sortingOrder()); } Gc::new(r) };
        self.sign = make("Plaque");
        self.sparks = [make("Spark0"), make("Spark1"), make("Spark2")];
        self.root = Gc::new(root);
    }
    /// Around the picture of the console.
    fn put(&mut self) {
        let p = at(self.console.get());
        (self.low, self.high, self.z) = (p.xy() - v2(0.3, 0.0), p.xy() + v2(0.3, 0.6), p.z);
        if let Some(i) = self.console.Image().live() {
            self.z = at(i).z;
            let b = i.bounds();
            if i.enabled() && i.sprite().alive() && b.extents.x * b.extents.y * 4.0 >= 0.02 { (self.low, self.high) = (b.center.xy() - b.extents.xy(), b.center.xy() + b.extents.xy()); }
        }
        self.z -= 0.0006;
        self.root.transform().set_position(self.low.xy0().with_z(self.z));
        self.sign.transform().set_position((self.high - v2(0.09, 0.09)).xy0().with_z(self.z));
        for s in &self.sparks { s.set_color(Color::new(1.0, 1.0, 1.0, 0.0)); }
        self.lit = [true; 3];
    }
    fn animate(&mut self, t: f32) {
        if let Some(from) = self.pop {
            let k = ((t - from) / 0.35).clamp(0.0, 1.0);
            self.sign.transform().set_localScale(Vector3::ONE * (0.3 + 0.7 * k + 0.28 * (core::f32::consts::PI * k).sin()));
            self.sign.set_color(Color::new(1.0, 1.0, 1.0, (k * 2.5).min(1.0)));
            if k >= 1.0 { self.pop = None; }
            return;
        }
        if self.want != Want::Open { return; }
        let size = self.high - self.low;
        let from = [v2(self.low.x - 0.05, self.low.y + size.y * 0.62), v2(self.high.x + 0.04, self.low.y + size.y * 0.42), v2(self.low.x + size.x * 0.35, self.high.y + 0.04)];
        for (j, r) in self.sparks.iter().enumerate() {
            let k = (t / 1.8 + self.phase + j as f32 * 0.36) % 1.0;
            let a = if k < 0.5 { (core::f32::consts::TAU * k).sin() } else { 0.0 };
            // dark half of the time: nothing to do then
            if a <= 0.0 && !core::mem::replace(&mut self.lit[j], a > 0.0) { continue; }
            self.lit[j] = a > 0.0;
            let o = r.transform();
            o.set_position((from[j] + v2(0.0, k * 0.22)).xy0().with_z(self.z));
            o.set_localScale(Vector3::ONE * (0.55 + 0.45 * a));
            r.set_color(Color::new(1.0, 0.96, 0.78, 0.85 * a));
        }
    }
}
every_frame! { LOOK @16; while { place::active() } {
    let ship = ShipStatus::Instance();
    // which console he is at, or was at last
    let w = Minigame::Instance();
    let t = engine::time();
    if w.0 as usize != S.window.replace(w.0 as usize) { if w.alive() { S.used.set((w.Console().0 as usize, t)); } } else if w.alive() { S.used.set((S.used.get().0, t)); }
    let show = options::CONSOLE_STATES.get() && now::my_data().is_some_and(|d| !d.Role().live().is_some_and(|r| r.IsImpostor()));
    if !show { if !S.hidden.replace(true) { for m in S.marks.borrow_mut().iter_mut() { m.set(Want::Nothing, false); } S.near.borrow_mut().clear(); } return; }
    let back = S.hidden.replace(false);
    consoles(ship);
    let tasks = mine();
    if changed(&tasks) || back || t >= S.full.get() {
        S.full.set(t + 2.0);
        let left: Vec<NormalPlayerTask> = tasks.into_iter().filter(|t| !t.IsComplete()).collect();
        for m in S.marks.borrow_mut().iter_mut() { let w = want(m, &left); m.set(w, true); }
    }
    let mut near = S.near.borrow_mut();
    near.clear();
    let Some(c) = Camera::main().live() else { return };
    let c = at(c).xy();
    near.extend(S.marks.borrow().iter().enumerate().filter(|(_, m)| (m.want == Want::Open || m.pop.is_some()) && { let d = (m.low + m.high) * 0.5 - c; d.x.abs() < 9.5 && d.y.abs() < 7.0 }).map(|(i, _)| i));
    if !near.is_empty() { SHINE.wake(); }
} }
every_frame! { SHINE @16; while { place::active() } {
    if S.near.borrow().is_empty() || crate::frame::meeting() || MapBehaviour::Instance().live().is_some_and(|m| m.IsOpen()) { return; }
    il2::frame::stay();
    let t = engine::time();
    let mut marks = S.marks.borrow_mut();
    for i in S.near.borrow().iter() { if let Some(m) = marks.get_mut(*i) { m.animate(t); } }
} }
