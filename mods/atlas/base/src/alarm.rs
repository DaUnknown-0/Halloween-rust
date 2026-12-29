//! What a sabotage of a map shows while it runs: a line above the game and one in the list of tasks, red arrows, a blinking red screen. The emergency
//! button and the sabotages of the game rest meanwhile (every `sabotage::Kind` with `critical`).
//! ```ignore
//! static ALARM: Alarm = Alarm::new("rex", "Rex Awake");
//! ALARM.begin(&[box_at, light_at]);
//! ALARM.say([seconds, sleep, blink() as i32], color, || (format!("REX AWAKE  {seconds}s"), format!("{seconds}s</color> ..")));   // in every frame
//! ALARM.end();
//! let s = station(at, 1.9, "WIND", "task_key.png", Hint { text: "USE TO WIND", up: 1.6, color: RED }, (v2(0.0, 0.5), 1.4), || open());
//! ```
use crate::uses::{self, Spot};
use crate::{calm, frame, kit, place, sabotage};
use common::now;
use game::*;
use il2::prelude::*;
use std::rc::Rc;

pub struct Alarm { pub name: &'static str, title: &'static str }
struct Line { at: Held<TextMeshPro>, owner: Cell<&'static str>, key: Cell<[i32; 4]>, color: Cell<Color>, on: Cell<bool> }
struct Arrow { of: Gc<ArrowBehaviour>, wanted: Cell<bool>, on: Cell<bool> }
struct State {
    running: Cell<&'static str>, since: Cell<f32>, quiet: Cell<bool>, alone: Cell<bool>, red: Held<SpriteRenderer>, red_on: Cell<bool>, arrows: RefCell<Vec<Arrow>>, line: Line,
    /// Ours in the list of tasks, what stands below it, and the text both make.
    task: RefCell<String>, key: Cell<[i32; 4]>, below: RefCell<String>, told: Held<Str>,
    stations: RefCell<Vec<Rc<Place>>>, hint: Held<TextMeshPro>, hinted: Cell<usize>,
}
const NEVER: [i32; 4] = [i32::MIN; 4];
static S: MainCell<State> = MainCell::new(State {
    running: Cell::new(""), since: Cell::new(0.0), quiet: Cell::new(false), alone: Cell::new(false), red: Held::new(SpriteRenderer::NULL), red_on: Cell::new(false), arrows: RefCell::new(Vec::new()),
    line: Line { at: Held::new(TextMeshPro::NULL), owner: Cell::new(""), key: Cell::new(NEVER), color: Cell::new(Color::CLEAR), on: Cell::new(false) },
    task: RefCell::new(String::new()), key: Cell::new(NEVER), below: RefCell::new(String::new()), told: Held::new(Str::NULL),
    stations: RefCell::new(Vec::new()), hint: Held::new(TextMeshPro::NULL), hinted: Cell::new(0),
});
static FEATURE: place::Feature = place::Feature::new("alarm", |_| true, || (), || {
    stop();
    no_line(S.line.owner.get());
    if S.red.get().alive() { UObject::Destroy(S.red.get().gameObject()); }
    S.red.set(SpriteRenderer::NULL);
    S.stations.borrow_mut().clear();
    S.hint.set(TextMeshPro::NULL);
    S.hinted.set(0);
});
pub(crate) fn start() { place::add(&FEATURE) }
/// Changes twice a second, for everybody at the same time.
pub fn blink() -> bool { engine::time().rem_euclid(1.0) < 0.5 }

impl Alarm {
    /// `title` stands in the list of tasks, in red.
    pub const fn new(name: &'static str, title: &'static str) -> Self { Alarm { name, title } }
    pub fn begin(&self, to: &[Vector2]) {
        stop();
        S.running.set(self.name);
        S.since.set(engine::time());
        S.quiet.set(false);
        S.alone.set(false);
        SHOW.wake();
        TASKS.wake();
        let Some(model) = arrow() else { return warning!("[Atlas/Alarm] {}: the ship has no arrow", self.name) };
        *S.arrows.borrow_mut() = to.iter().map(|p| {
            let a = instantiate_free(model);
            a.set_name(Str::new("Atlas_AlarmArrow"));
            a.gameObject().SetActive(true);
            a.set_MaxScale(0.5);
            a.transform().set_localScale(Vector3::ONE * 0.5);
            if let Some(i) = a.image().live() { i.set_color(Color::RED); }
            a.set_target(p.xy0());
            Arrow { of: Gc::new(a), wanted: Cell::new(true), on: Cell::new(true) }
        }).collect();
    }
    /// The line above the game, and what comes behind `title!` in the list of tasks. Written anew when one of the numbers changes.
    pub fn say(&self, key: [i32; 4], color: Color, text: impl FnOnce() -> (String, String)) { self.tell(key, color, || { let (above, task) = text(); (above, format!("{}! {task}", self.title)) }) }
    /// The same, but the title is part of the second text.
    pub fn tell(&self, key: [i32; 4], color: Color, text: impl FnOnce() -> (String, String)) {
        if S.running.get() != self.name { return; }
        if S.key.replace(key) == key { return line_color(color); }
        let (above, task) = text();
        line(self.name, key, color, || above);
        *S.task.borrow_mut() = format!("<color=#FF4A3F>{task}\n");
        S.told.set(Str::NULL);
    }
    /// This player has done his part: his screen does not blink any more.
    pub fn quiet(&self, on: bool) { if S.running.get() == self.name { S.quiet.set(on); } }
    /// The player does not see his other tasks meanwhile.
    pub fn alone(&self, on: bool) { if S.running.get() == self.name && S.alone.replace(on) != on { S.told.set(Str::NULL); } }
    pub fn arrow(&self, i: usize, on: bool) { if let Some(a) = S.arrows.borrow().get(i) { a.wanted.set(on); } }
    pub fn end(&self) { if S.running.get() == self.name { stop(); } no_line(self.name); }
}
fn stop() {
    S.running.set("");
    for a in S.arrows.take() { if a.of.alive() { UObject::Destroy(a.of.gameObject()); } }
    red(false);
    S.key.set(NEVER);
    if S.task.take().is_empty() { return; }
    if let Some(t) = task_text().filter(|t| t.text().same(S.told.get())) { t.set_text(Str::new(&S.below.borrow())); }
    S.told.set(Str::NULL);
}
/// The red arrow of a sabotage of the ship, that of the reactor first.
fn arrow() -> Option<ArrowBehaviour> {
    let tasks = ShipStatus::Instance().live()?.SpecialTasks();
    let of = |t: PlayerTask| t.cast::<SabotageTask>().some().filter(|s| !s.Arrows().is_null()).and_then(|s| s.Arrows().iter().find(|a| a.alive()));
    let all = || tasks.iter().filter(|t| t.alive());
    all().filter(|t| t.cast::<ReactorTask>().some().is_some()).find_map(of).or_else(|| all().find_map(of))
}
fn red(on: bool) {
    if S.red_on.replace(on) == on && S.red.get().alive() { return; }
    if !S.red.get().alive() {
        let Some(f) = now::hud().and_then(|h| h.FullScreen().live()).filter(|_| on) else { return };
        let r = instantiate(f, f.transform().parent());
        r.set_name(Str::new("Atlas_AlarmRed"));
        r.set_enabled(true);
        S.red.set(r);
    }
    let r = S.red.get();
    r.gameObject().SetActive(on);
    if on { r.set_color(Color::new(1.0, 0.0, 0.0, if calm::on() { calm::ALARM } else { 0.373 })); }
}
every_frame! { SHOW @8; while { !S.running.get().is_empty() } {
    stay();
    let meeting = frame::meeting();
    red(!S.quiet.get() && !meeting && ((engine::time() - S.since.get()).rem_euclid(2.0) < 1.0 || calm::on()));
    let mine = !meeting && frame::me().is_some_and(|m| !m.dead);
    for a in S.arrows.borrow().iter().filter(|a| a.of.alive()) { let on = mine && a.wanted.get(); if a.on.replace(on) != on { a.of.gameObject().SetActive(on); } }
} }
fn task_text() -> Option<TextMeshPro> { now::hud()?.TaskPanel().live()?.taskText().live() }
// The game writes its list anew four times a second
late_frame! { TASKS @8; while { !S.running.get().is_empty() } {
    stay();
    if S.task.borrow().is_empty() { return; }
    let Some(t) = task_text() else { return };
    let now = t.text();
    if !S.told.get().is_null() && now.same(S.told.get()) { return; }
    let all = now.to_string();
    // ours is the first line, or not there
    *S.below.borrow_mut() = if all.starts_with("<color=#FF4A3F>") { all.split_once('\n').map_or("", |s| s.1).into() } else { all };
    let new = Str::new(&if S.alone.get() { S.task.borrow().clone() } else { format!("{}{}", S.task.borrow(), S.below.borrow()) });
    S.told.set(new);
    t.set_text(new);
} }

/// The line above the game. `key`: it is only written anew when this changes. Whoever said something last owns it.
pub fn line(owner: &'static str, key: [i32; 4], color: Color, text: impl FnOnce() -> String) {
    let l = &S.line;
    if !l.at.get().alive() {
        let Some(hud) = now::hud() else { return };
        let o = place::child(hud.gameObject(), "Atlas_CrisisHud", place::UI);
        o.transform().set_localPosition(v3(0.0, 2.55, -5.0));
        l.at.set(words(o, 2.6, v2(10.0, 1.0), 500));
        l.key.set(NEVER);
        l.color.set(Color::CLEAR);
        l.on.set(true);
    }
    if l.owner.replace(owner) != owner || l.key.get() != key { l.key.set(key); l.at.get().set_text(Str::new(&text())); }
    line_color(color);
}
fn line_color(c: Color) {
    let l = &S.line;
    let Some(t) = l.at.get().live() else { return };
    if l.color.replace(c) != c { t.set_color(c); }
    let on = !frame::meeting();
    if l.on.replace(on) != on { t.gameObject().SetActive(on); }
}
pub fn no_line(owner: &'static str) {
    if S.line.owner.get() != owner { return; }
    S.line.owner.set("");
    if S.line.on.replace(false) && S.line.at.get().alive() { S.line.at.get().gameObject().SetActive(false); }
}
/// Words in the world or on the screen, in the writing of the game.
pub fn words(o: GameObject, size: f32, area: Vector2, order: i32) -> TextMeshPro {
    let t = o.add::<TextMeshPro>();
    kit::font(t);
    t.set_fontSize(size);
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_enableWordWrapping(false);
    t.rectTransform().set_sizeDelta(area);
    t.set_sortingOrder(order);
    t
}

/// Floats above a station while the player could use it.
#[derive(Clone, Copy)]
pub struct Hint { pub text: &'static str, pub up: f32, pub color: Color }
struct Place { spot: Spot, at: Vector2, hint: Hint, click: (Vector2, f32), act: Rc<dyn Fn()> }
/// Where a sabotage is repaired: a use button, a hint above, and a click on the place itself. Goes with the round, or with `remove`.
#[derive(Clone)]
pub struct Station(Rc<Place>);
impl Station {
    pub fn on(&self, on: bool) { self.0.spot.on(on) }
    pub fn spot(&self) -> &Spot { &self.0.spot }
    pub fn remove(&self) { self.0.spot.remove(); S.stations.borrow_mut().retain(|p| !Rc::ptr_eq(p, &self.0)); }
}
/// `click`: where the middle of the picture is, seen from the place, and how far around it a click counts.
pub fn station(at: Vector2, radius: f32, label: &str, icon: &'static str, hint: Hint, click: (Vector2, f32), act: impl Fn() + 'static) -> Station {
    let act: Rc<dyn Fn()> = Rc::new(act);
    let a = act.clone();
    let p = Rc::new(Place { spot: uses::spot(at, radius, label, icon, move || a()).in_front(), at, hint, click, act });
    S.stations.borrow_mut().push(p.clone());
    Station(p)
}
every_frame! { STATIONS @4; while { !S.stations.borrow().is_empty() || S.hinted.get() != 0 } {
    let found = S.stations.borrow().iter().find(|p| p.spot.within()).cloned();
    let Some(p) = found else {
        if S.hinted.replace(0) != 0 && S.hint.get().alive() { S.hint.get().gameObject().SetActive(false); }
        return;
    };
    stay();
    if S.hinted.replace(Rc::as_ptr(&p) as *const () as usize) != Rc::as_ptr(&p) as *const () as usize {
        if !S.hint.get().alive() {
            // on a map of the game there is no world of ours
            let Some(parent) = place::world().live().or_else(|| ShipStatus::Instance().live().map(|s| s.gameObject())) else { return };
            S.hint.set(words(place::child(parent, "Atlas_Hint", place::EFFECTS), 2.2, v2(5.0, 1.0), 200));
        }
        let h = S.hint.get();
        h.set_text(Str::new(p.hint.text));
        h.set_color(p.hint.color);
        h.transform().set_position(v3(p.at.x, p.at.y + p.hint.up, -2.0));
        h.gameObject().SetActive(true);
    }
    if Input::GetMouseButtonDown(0) && Camera::main().live().is_some_and(|c| (c.ScreenToWorldPoint(Input::mousePosition()).xy() - p.at - p.click.0).sqr_magnitude() < p.click.1 * p.click.1) { (p.act)(); }
} }

patch! { BUTTON = EmergencyMinigame::M_Update, (this: EmergencyMinigame); while { sabotage::running() } postfix @LAST {
    let Some(t) = TranslationController::InstanceRaw().live() else { return };
    this.StatusText().set_text(t.GetString_StringNames_Array(StringNames::EmergencyDuringCrisis, Arr::NULL));
    this.NumberText().set_text(Str::new(""));
    this.ClosedLid().gameObject().SetActive(true);
    this.OpenLid().gameObject().SetActive(false);
    this.set_ButtonActive(false);
} }
patch! { REST = SabotageSystemType::M_UpdateSystem, (this: SabotageSystemType, player: PlayerControl, reader: MessageReader); while { sabotage::running() } prefix { Skip } }
