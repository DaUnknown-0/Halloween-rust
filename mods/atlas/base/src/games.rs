//! The minigames of the maps: the frame they all share. A game is a row in a table and a type that draws itself and follows the mouse:
//! ```ignore
//! static GAMES: &[Game] = &[Game("dust", "", |_| Box::new(Dust::default())), Game("fuse", "", |step| if step == 0 { Box::new(Fuse::default()) } else { Box::new(Switch::new(false)) })];
//! impl Mechanic for Dust { fn build(&mut self, k: &Kit) { .. } fn tick(&mut self, k: &Kit, i: Input) { .. } fn progress(&self) -> f32 { .. } fn done(&self) -> bool { .. } }
//! games::add(GAMES);
//! ```
//! The map file says which task opens which game (`games`). Everything else happens here: the X, title, progress, steps, stamp, shaking, the step of
//! the task, the animation the others see. `games::open` shows a game without a task.
//!
//! No class of our own: a `DivertPowerMetagame` of the game, named `AtlasTask_<kind>`, carries it. It has nothing but a `Begin`.
use crate::kit::Kit;
use crate::{art, calm, maps, place};
use common::assets::Cue;
use common::now;
use game::*;
use il2::prelude::*;

/// What the player does in this frame. `at`: in the window, 0 is the middle, about 3.5 to each side and 2.5 up.
#[derive(Clone, Copy, Default)]
pub struct Input { pub dt: f32, pub at: Vector2, pub down: bool, pub pressed: bool }
pub trait Mechanic {
    fn build(&mut self, k: &Kit);
    /// Goes on for 0.9 s after `done`, without a mouse button.
    fn tick(&mut self, k: &Kit, i: Input);
    fn progress(&self) -> f32;
    fn done(&self) -> bool;
    /// Close, but no step is done.
    fn leave(&self) -> bool { false }
    /// How many mistakes so far: each one buzzes and shakes.
    fn errors(&self) -> u32 { 0 }
    /// Plays by itself, for the tests: where the mouse is and whether it is pressed.
    #[cfg(feature = "play")]
    fn play(&mut self, k: &Kit, dt: f32) -> (Vector2, bool);
}
/// Name in the map file, title when the map has none, and what opens for this step of the task.
pub struct Game(pub &'static str, pub &'static str, pub fn(i32) -> Box<dyn Mechanic>);

struct Open {
    window: Gc<DivertPowerMetagame>, game: Box<dyn Mechanic>, kit: Kit, ui: Ui, close: Gc<SpriteRenderer>, over: bool, held: bool, last: Vector2, since: f32, then: Option<Box<dyn FnOnce()>>,
}
struct State { games: RefCell<Vec<&'static Game>>, open: RefCell<Option<Open>>, now: Cell<usize>, then: RefCell<Option<(usize, Box<dyn FnOnce()>)>>, visual: Cell<bool>, #[cfg(feature = "play")] play: Cell<bool>, told: RefCell<String> }
static S: MainCell<State> = MainCell::new(State { games: RefCell::new(Vec::new()), open: RefCell::new(None), now: Cell::new(0), then: RefCell::new(None), visual: Cell::new(false), #[cfg(feature = "play")] play: Cell::new(false), told: RefCell::new(String::new()) });

pub fn add(l: &'static [Game]) { S.games.borrow_mut().extend(l) }
fn find(kind: &str) -> Option<&'static Game> { S.games.borrow().iter().copied().find(|g| g.0 == kind) }
pub fn knows(kind: &str) -> bool { find(kind).is_some() }

/// The name of a window of ours. A guest has its own: every copy of this crate opens only its games.
fn mark() -> String { if crate::lead::here() { "AtlasTask_".into() } else { format!("AtlasTask{}_", il2::mods::plugin_of(module_path!())) } }
/// The object of a game, not begun yet.
pub(crate) fn window(kind: &str, parent: GameObject) -> DivertPowerMetagame {
    let w = place::child(parent, &format!("{}{kind}", mark()), place::UI).add::<DivertPowerMetagame>();
    w.set_TransType(TransitionType::SlideBottom);
    w
}
/// Opens a game that belongs to no task; `then` when it was won. False when something else is open.
pub fn open(kind: &str, then: impl FnOnce() + 'static) -> bool {
    let (Some(cam), Some(me)) = (Camera::main().live(), now::me()) else { return false };
    if Minigame::Instance().alive() || !knows(kind) { return false; }
    let w = window(kind, cam.gameObject());
    w.transform().set_localPosition(v3(0.0, 0.0, -50.0));
    *S.then.borrow_mut() = Some((w.0 as usize, Box::new(then)));
    w.Begin(me.myTasks().iter().find(|t| t.alive()).unwrap_or(PlayerTask::NULL));
    true
}
/// Is one of our games on the screen?
pub fn is_open() -> bool { S.open.borrow().is_some() }

patch! { BEGIN = DivertPowerMetagame::M_Begin, (this: DivertPowerMetagame, task: PlayerTask); prefix {
    let name = this.name().to_string();
    let Some(kind) = name.strip_prefix(&*mark()).map(|n| n.replace("(Clone)", "")) else { return Run };
    if this.logger().is_null() { this.set_logger(Logger::new("AtlasMinigame", Logger_Level(1), Logger_Category(0))); }
    // what `base.Begin(task)` does
    unsafe { let m = Minigame::M_Begin.get(); let f: unsafe extern "C-unwind" fn(DivertPowerMetagame, PlayerTask, *const il2::api::MethodInfo) = core::mem::transmute((*m).ptr); f(this, task, m); }
    if let Err(e) = guard(|| begin(this, &kind)) { error!("[Atlas/Task] start of '{kind}' failed: {e}"); shut(this, 0.3); }
    Skip
} }
fn shut(w: DivertPowerMetagame, after: f32) { let _ = guard(|| w.StartCoroutine_IEnumerator(w.CoStartClose(after))); }
fn begin(w: DivertPowerMetagame, kind: &str) {
    S.visual.set(false);
    drop(S.open.take());
    let then = S.then.take().filter(|t| t.0 == w.0 as usize).map(|t| t.1);
    let Some(g) = find(kind) else { error!("[Atlas/Task] unknown kind '{kind}'"); w.Close(); return };
    // a game without a task must not touch the one that `Begin` was given
    let task = if then.is_some() { NormalPlayerTask::NULL } else { w.MyNormTask() };
    let can = fuel(kind, task);
    let step = if can { task.Data().get(1) as i32 } else if task.alive() { task.taskStep() } else { 0 };
    let console = w.Console();
    let kit = Kit {
        root: Gc::new(w.gameObject()), kind: g.0, task: Gc::new(task), step, map: place::map(), target: w.MyTask().live().and_then(|t| t.cast::<DivertPowerTask>().some()).map_or(SystemTypes::Hallway, |t| t.TargetSystem()),
        console: console.live().map(|c| c.ConsoleId()), temp: RefCell::new(Vec::new()),
    };
    w.gameObject().set_layer(place::UI);
    let mut game = (g.2)(step);
    game.build(&kit);
    let close = kit.sprite(w.gameObject(), "task_close.png", v2(-3.3, 2.3), 20);
    let ui = Ui::new(&kit, g, w.MyTask());
    info!("[Atlas/Task] {kind} opened (step {step}{})", if can { ", station" } else { "" });
    *S.open.borrow_mut() = Some(Open { window: Gc::new(w), game, ui, close: Gc::new(close), kit, over: false, held: false, last: Vector2::ZERO, since: engine::real_time(), then });
    S.now.set(w.0 as usize);
}

every_frame! { TICK; while { is_open() } {
    let Some(mut o) = S.open.take() else { return };
    if !o.window.alive() { return; }
    let r = guard(core::panic::AssertUnwindSafe(|| o.tick()));
    if let Err(e) = r { error!("[Atlas/Task] {}: {e}", o.kit.kind); if !core::mem::replace(&mut o.over, true) { shut(o.window.get(), 0.3); } }
    // a game may open another one
    if S.open.borrow().is_none() { *S.open.borrow_mut() = Some(o); }
} }
impl Open {
    fn tick(&mut self) {
        let (dt, w) = (engine::delta_time(), self.window.get());
        if self.over { self.game.tick(&self.kit, Input { dt, at: self.last, ..Input::default() }); return self.show(dt, true); }
        if w.amClosing() != Minigame_CloseState::None { return; }
        let (at, down) = self.mouse(dt);
        let pressed = down && !self.held;
        self.held = down;
        self.last = at;
        if pressed && (self.close.transform().localPosition().xy() - at).magnitude() < 0.35 { return w.Close(); }
        self.game.tick(&self.kit, Input { dt, at, down, pressed });
        let (done, leave) = (self.game.done(), self.game.leave());
        self.show(dt, done || leave);
        if !done && !leave { return; }
        self.over = true;
        let line = format!("{} {} errors={} t={:.1}", self.kit.kind, if leave { "left" } else { "done" }, self.game.errors(), engine::real_time() - self.since);
        info!("[Atlas/Task] {line}");
        *S.told.borrow_mut() = line;
        if leave { return shut(w, 0.6); }
        let task = self.kit.task.get();
        if let Some(f) = self.then.take() { f(); } else if task.alive() {
            step_done(task, self.kit.kind);
            if task.IsComplete() && !S.visual.get() && [TaskTypes::PrimeShields, TaskTypes::ClearAsteroids, TaskTypes::EmptyGarbage].contains(&task.TaskType()) { visual(task.TaskType()); }
        }
        shut(w, 0.9);
    }
    fn show(&mut self, dt: f32, ended: bool) { self.ui.tick(self.window.get(), dt, self.game.progress(), self.game.done(), self.game.errors(), ended); }
    fn mouse(&mut self, _dt: f32) -> (Vector2, bool) {
        #[cfg(feature = "play")]
        if X.replace(false) { return (self.close.transform().localPosition().xy(), true); }
        #[cfg(feature = "play")]
        if S.play.get() { return self.game.play(&self.kit, _dt); }
        let p = Camera::main().live().map_or(Vector3::ZERO, |c| c.ScreenToWorldPoint(game::Input::mousePosition()));
        (self.window.transform().InverseTransformPoint(p).xy(), game::Input::GetMouseButton(0))
    }
}
/// What the others see of a task: shields, asteroids, the garbage chute. Sent by itself when the game has not done it.
pub fn visual(t: TaskTypes) { S.visual.set(true); if let Some(me) = now::me() { me.RpcPlayAnimation(t.0 as u8); } }

/// Refuelling: `Data[1]` counts can, engine, can, engine.
fn fuel(kind: &str, t: NormalPlayerTask) -> bool { !kind.is_empty() && t.alive() && t.TaskType() == TaskTypes::FuelEngines && t.Data().len() > 1 }
/// The asteroids are one game although the task counts to 20.
pub fn steps_visible(t: NormalPlayerTask) -> bool { t.alive() && t.ShowTaskStep() && t.TaskType() != TaskTypes::ClearAsteroids }
fn step_done(t: NormalPlayerTask, kind: &str) {
    let before = t.taskStep();
    if fuel(kind, t) {
        let n = t.Data().get(1).wrapping_add(1);
        t.Data().put(1, n);
        if n % 2 == 0 { t.NextStep(); } else { t.UpdateArrowAndLocation(); }
    } else if steps_visible(t) { t.NextStep(); } else { for _ in 0..64 { if t.IsComplete() { break; } t.NextStep(); } }
    info!("[Atlas/Task] {}: step {before} -> {} of {} (complete={})", t.TaskType().0, t.taskStep(), t.MaxStep(), t.IsComplete());
}

// ---------------------------------------------------------------------------------------------- title, bar, steps, stamp

const ORDER: i32 = 40;
const DOTS: i32 = 6;
struct Ui { fill: Gc<SpriteRenderer>, stamp: Gc<SpriteRenderer>, dots: Vec<Gc<SpriteRenderer>>, on: Gc<Sprite>, now: Option<usize>, errors: u32, shown: f32, stamped: Option<f32>, shaking: f32, clock: f32, off: f32 }
static OK: Cue = Cue::stored(&maps::STORE, "sfx_task_ok");
static STAMP: Cue = Cue::stored(&maps::STORE, "sfx_task_stamp");
static BUZZ: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
fn buzz() {
    if !BUZZ.get().alive() {
        let samples = (0..5292).map(|i| { let t = i as f32 / 22050.0; let s = |f: f32| (core::f32::consts::TAU * f * t).sin(); if t < 0.09 || (t > 0.13 && t < 0.22) { 0.16 * if s(155.0) > 0.0 { 1.0 } else { -1.0 } + 0.08 * s(310.0) } else { 0.0 } }).collect();
        BUZZ.set(common::assets::clip("atlas_taskui_err", &common::assets::Pcm { samples, channels: 1, rate: 22050 }));
    }
    common::assets::play(BUZZ.get(), 0.55);
}
fn title(k: &Kit, g: &Game, any: PlayerTask) -> String {
    let own = k.t("TITLE");
    if own != "TITLE" && !own.is_empty() { return own.to_uppercase(); }
    let d = &k.map;
    let mine = any.live().map(|t| t.TaskType()).filter(|t| d.games.get(t).is_some_and(|n| n == k.kind)).or_else(|| d.games.iter().find(|e| e.1 == k.kind).map(|e| e.0));
    mine.and_then(|t| d.task_names.get(&t)).filter(|n| !n.is_empty()).map_or_else(|| g.1.into(), |n| n.to_uppercase())
}
impl Ui {
    fn new(k: &Kit, g: &Game, any: PlayerTask) -> Ui {
        let w = k.root.get();
        // the frame a task ends in would unpack them otherwise
        for c in [&STAMP, &OK] { c.warm(); }
        let group = |name: &str, at: Vector2, scale: f32| { let o = place::child(w, name, place::UI); o.transform().set_localPosition(at.xy0()); o.transform().set_localScale(v3(scale, scale, 1.0)); o };
        let title = title(k, g, any);
        if !title.is_empty() {
            let top = group("AtlasTaskUi_plaque", v2(0.0, 2.66), 0.75);
            k.sprite(top, "task_ui_plaque.png", Vector2::ZERO, ORDER);
            let t = k.text(top, Vector2::ZERO, "", 3.0, Color::rgb(0.16, 0.12, 0.09), ORDER + 1);
            t.set_text(&*title);
            t.set_enableAutoSizing(true);
            t.set_fontSizeMin(1.2);
            t.set_fontSizeMax(3.0);
            t.rectTransform().set_sizeDelta(v2(3.7, 0.44));
        }
        let t = k.task.get();
        let mut steps = if steps_visible(t) && k.map.games.get(&t.TaskType()).is_some_and(|n| n == k.kind) && (2..=DOTS).contains(&t.MaxStep()) { t.MaxStep() } else { 0 };
        if fuel(k.kind, t) { steps = if steps * 2 <= DOTS { steps * 2 } else { 0 }; }
        let done = k.step.clamp(0, steps);
        let row = group("AtlasTaskUi_steps", v2(0.0, -2.35), 0.8);
        let dots = (0..steps).map(|i| Gc::new(k.sprite(row, if i < done { "task_ui_dot_on.png" } else { "task_ui_dot_off.png" }, v2((1.45 + i as f32 * 0.32) / 0.8, 0.0), ORDER))).collect();
        let bar = group("AtlasTaskUi_bar", v2(if steps > 0 { -0.45 } else { 0.0 }, -2.35), 0.75);
        k.sprite(bar, "task_ui_bar.png", Vector2::ZERO, ORDER);
        let fill = k.sprite_at(bar, "task_ui_bar_fill.png", 100.0, v2(-2.04, 0.0), ORDER + 1, v2(0.0, 0.5));
        fill.transform().set_localScale(v3(0.0, 1.0, 1.0));
        let stamp = k.sprite(w, "task_ui_stamp.png", v2(2.3, -1.2), ORDER + 20);
        stamp.transform().set_localEulerAngles(v3(0.0, 0.0, -12.0));
        stamp.gameObject().SetActive(false);
        Ui { fill: Gc::new(fill), stamp: Gc::new(stamp), dots, on: Gc::new(art::task(&k.art("task_ui_dot_on.png"), 100.0, v2(0.5, 0.5))), now: (done < steps).then_some(done as usize), errors: 0, shown: 0.0, stamped: None, shaking: 0.0, clock: 0.0, off: 0.0 }
    }
    fn tick(&mut self, w: DivertPowerMetagame, dt: f32, progress: f32, done: bool, errors: u32, ended: bool) {
        let dot = self.now.map(|i| self.dots[i].get());
        if done && self.stamped.is_none() {
            self.stamped = Some(0.0);
            self.stamp.gameObject().SetActive(true);
            if let Some(d) = dot { d.set_sprite(self.on.get()); }
            STAMP.play(0.6);
            OK.play(0.45);
        }
        self.clock += dt;
        let goal = if done { 1.0 } else { progress.clamp(0.0, 1.0) };
        let shown = self.shown + (goal - self.shown).clamp(-2.0 * dt, 2.0 * dt);
        if shown != self.shown { self.shown = shown; self.fill.transform().set_localScale(v3(shown * 4.08, 1.0, 1.0)); }
        if let Some(d) = dot { let s = self.stamped.map_or(1.0 + 0.12 * (self.clock * 5.0).sin(), |t| 1.6 - 0.6 * (t / 0.2).clamp(0.0, 1.0)); d.transform().set_localScale(v3(s, s, 1.0)); }
        if let Some(t) = &mut self.stamped {
            let before = *t;
            *t += dt;
            if before < 0.16 { let k = (*t / 0.16).min(1.0); let s = (1.8 - 0.8 * (1.0 - (1.0 - k) * (1.0 - k))) * 0.8; self.stamp.transform().set_localScale(v3(s, s, 1.0)); self.stamp.set_color(Color::new(1.0, 1.0, 1.0, k)); }
        }
        if errors > self.errors { self.errors = errors; if !done { buzz(); if !ended && !calm::on() { self.shaking = 0.32; } } }
        self.shaking = if ended { 0.0 } else { (self.shaking - dt).max(0.0) };
        let off = if self.shaking > 0.0 { (self.clock * 62.0).sin() * 0.09 * (self.shaking / 0.32) } else { 0.0 };
        if off != self.off { let t = w.transform(); t.set_localPosition(t.localPosition() + v3(off - self.off, 0.0, 0.0)); self.off = off; }
    }
}

// ---------------------------------------------------------------------------------------------- into the tasks of the player

static WINDOWS: MainCell<RefCell<Vec<(TaskTypes, Gc<DivertPowerMetagame>)>>> = MainCell::new(RefCell::new(Vec::new()));
static FEATURE: place::Feature = place::Feature::new("tasks", |d| !d.games.is_empty(), || {
    let holder = place::child(ShipStatus::Instance().gameObject(), "AtlasTaskPrefabs", 0);
    holder.SetActive(false);
    let d = place::map();
    let missing: Vec<&str> = d.games.iter().filter(|g| !knows(&g.1)).map(|g| &*g.1).collect();
    if !missing.is_empty() { warning!("[Atlas/Task] {}: no game {}: these tasks keep the one of Among Us", d.key, missing.join(", ")); }
    *WINDOWS.borrow_mut() = d.games.iter().filter(|g| knows(&g.1)).map(|(t, kind)| (*t, Gc::new(window(kind, holder)))).collect();
}, || WINDOWS.borrow_mut().clear());
pub(crate) fn start() { place::add(&FEATURE) }
every_frame! { SWAP @16; while { FEATURE.live() } {
    let Some(me) = now::me() else { return };
    let l = WINDOWS.borrow();
    for t in me.myTasks().iter().filter(|t| t.alive()) {
        let Some((_, w)) = l.iter().find(|w| w.0 == t.TaskType()) else { continue };
        let w: Minigame = w.get().up();
        if !t.MinigamePrefab().same(w) { t.set_MinigamePrefab(w); }
    }
} }

// ---------------------------------------------------------------------------------------------- tests

/// The open game plays by itself.
#[cfg(feature = "play")]
pub fn play(on: bool) { S.play.set(on) }
/// In the next frame the player clicks the X.
#[cfg(feature = "play")]
static X: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
#[cfg(feature = "play")]
pub fn click_x() { X.set(true) }
/// The open game: progress and mistakes.
#[cfg(feature = "play")]
pub fn state() -> Option<(f32, u32)> { S.open.borrow().as_ref().map(|o| (o.game.progress(), o.game.errors())) }

il2::on_test! {
    // `do tormods atlas_open dust`: opens a game without a task; `atlas_play 1`: it plays by itself (built with --features atlas-play); `atlas_last`: how it ended
    "atlas_open" => |a| { let kind = a.first().copied().unwrap_or("").to_string(); if open(&kind, || ()) { format!("{kind} open") } else { format!("{kind} not opened") } };
    "atlas_play" => |_a| { #[cfg(feature = "play")] { S.play.set(_a.first() == Some(&"1")); return format!("play {}", S.play.get()); } #[cfg(not(feature = "play"))] "built without play".into() };
    "atlas_last" => |_| match &*S.open.borrow() { Some(o) => format!("{} open, progress {:.2}, errors {}", o.kit.kind, o.game.progress(), o.game.errors()), None => S.told.borrow().clone() };
}
