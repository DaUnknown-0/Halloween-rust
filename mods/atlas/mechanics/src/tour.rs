//! Tests only (`--features play`): walks to the consoles of every task, opens the game, takes a picture, plays it to the end and writes down which stations
//! it has seen. `do tormods atlas_tour` plays one task of each kind, `atlas_tour bins fuse` only these; `atlas_crises` does the same with the sabotages of the
//! game, `atlas_free sawlog bake` with games that are no task of this map. Afterwards the file `mark_tour` lies beside the game (the probe waits for it with `await tour 600`).
use atlas_base::prelude::*;
use std::collections::VecDeque;

enum Job { Task(TaskTypes), Crisis(SystemTypes), Free(String) }
#[derive(Clone, Copy, PartialEq)]
enum Phase { Next, Go, Use, Look, Play, Shut }
struct Tour { jobs: VecDeque<Job>, now: Option<Job>, task: Gc<PlayerTask>, seen: Vec<String>, phase: Phase, at: f32, half: bool, helped: bool, name: String, console: Gc<Console>, good: u32, bad: u32, spot: usize }
/// Where one may stand at a console: a wall can be in the way.
const SPOTS: [Vector2; 7] = [v2(0.0, -0.45), v2(0.0, -0.8), v2(0.5, -0.3), v2(-0.5, -0.3), v2(0.0, 0.0), v2(0.0, 0.45), v2(0.0, -1.2)];
/// The game that was opened without a task has said that it is done.
static FREE: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static S: MainCell<RefCell<Option<Tour>>> = MainCell::new(RefCell::new(None));
fn beside(name: &str) -> std::path::PathBuf { std::env::current_exe().unwrap_or_default().with_file_name(name) }
/// One mark for whoever waits, and one with the name of this copy of the game: several copies stand side by side and each may have a tour (`await tour_S3 200`).
fn marks() -> [std::path::PathBuf; 2] {
    let game = beside("").parent().unwrap_or(std::path::Path::new(".")).to_path_buf();
    let copy = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    ["mark_tour".to_owned(), format!("mark_tour_{copy}")].map(|n| game.join(n))
}
fn begin(jobs: VecDeque<Job>) -> String {
    for m in marks() { let _ = std::fs::remove_file(m); }
    let n = jobs.len();
    *S.borrow_mut() = Some(Tour { jobs, now: None, task: Gc::default(), seen: Vec::new(), phase: Phase::Next, at: engine::real_time(), half: false, helped: false, name: String::new(), console: Gc::default(), good: 0, bad: 0, spot: 0 });
    format!("{n} jobs")
}
fn shot(name: &str) { ScreenCapture::CaptureScreenshot(&*beside(&format!("{name}.png")).to_string_lossy()); }
fn task_of(s: SystemTypes) -> TaskTypes { match s { SystemTypes::Electrical => TaskTypes::FixLights, SystemTypes::Comms => TaskTypes::FixComms, SystemTypes::LifeSupp => TaskTypes::RestoreOxy, SystemTypes::Laboratory => TaskTypes::ResetSeismic, _ => TaskTypes::ResetReactor } }
/// Why a console does not open.
fn why(c: Console, me: PlayerControl) -> String {
    let (mut can, mut could) = (false, false);
    let far = c.CanUse(me.Data(), &mut can, &mut could);
    format!("can {can} could {could} distance {far:.2} of {:.2} free {} walls {} same room {} from below {}", c.UsableDistance(), me.CanMove(), c.checkWalls(), c.onlySameRoom(), c.onlyFromBelow())
}
/// The repair games of the train's sabotages, the two that wait for the host first.
const LINKED: [&str; 4] = ["brakelever", "handbrake", "hatchcrank", "ticketpunch"];
fn run(active: bool) { let s = link::State { active, level: 60.0, left: 40.0 }; link::set(s); link::SMOKE.set(s); link::TICKET.set(s); }
fn crisis_runs(s: SystemTypes) -> bool {
    match s {
        SystemTypes::Electrical => sabotage::system::<SwitchSystem>(s).is_some_and(|x| x.ActualSwitches() != x.ExpectedSwitches()),
        SystemTypes::Comms => sabotage::system::<HudOverrideSystemType>(s).is_some_and(|x| x.IsActive()),
        SystemTypes::LifeSupp => sabotage::system::<LifeSuppSystemType>(s).is_some_and(|x| x.IsActive()),
        _ => sabotage::system::<ReactorSystemType>(s).is_some_and(|x| x.IsActive()),
    }
}
impl Tour {
    fn to(&mut self, p: Phase) { self.phase = p; self.at = engine::real_time(); }
    fn end(&mut self, good: bool, why: &str) {
        info!("[tour] {} {}: {} stations {}", if good { "OK  " } else { "BAD " }, why, self.seen.len(), self.seen.join(" > "));
        if good { self.good += 1; } else { self.bad += 1; }
        // a sabotage that nobody repaired would block the next one
        if let (false, Some(Job::Crisis(s))) = (good, &self.now) { if *s != SystemTypes::Electrical && *s != SystemTypes::Comms { sabotage::update(*s, 16); } }
        // lost: the game says so in a window
        if !good { if let Some(d) = HudManager::Instance().Dialogue().live() { if d.isActiveAndEnabled() { d.Hide(); } } }
        self.now = None;
        self.to(Phase::Next);
    }
    /// The console that would take the task now.
    fn console(&self, me: PlayerControl) -> Option<Console> {
        let t = self.task.get();
        let all = ShipStatus::Instance().AllConsoles();
        let takes = |c: &Console| c.alive() && guard(|| c.FindTask(me)).is_ok_and(|f| f.alive() && f.same(t));
        // one that is not finished yet: both consoles of a crisis have to be used
        let fresh = |c: &Console| match self.now {
            Some(Job::Crisis(s)) if s == SystemTypes::LifeSupp => sabotage::system::<LifeSuppSystemType>(s).is_some_and(|x| !x.GetConsoleComplete(c.ConsoleId())),
            _ => true,
        };
        all.iter().filter(takes).find(fresh)
    }
    fn stand(&mut self, me: PlayerControl) {
        let feet = me.transform().position().xy() - me.GetTruePosition();
        me.NetTransform().SnapTo(self.console.transform().position().xy() + SPOTS[self.spot] + feet);
        self.to(Phase::Use);
    }
    fn finished(&self) -> bool { match self.now { Some(Job::Crisis(s)) => !crisis_runs(s), _ => !self.task.alive() || self.task.IsComplete() } }
    /// False when all is done.
    fn tick(&mut self, me: PlayerControl) -> bool {
        let since = engine::real_time() - self.at;
        match self.phase {
            Phase::Next => {
                if since < 0.5 { return true; }
                let Some(j) = self.jobs.pop_front() else { return false };
                self.seen.clear();
                match j {
                    Job::Task(kind) => {
                        let Some(t) = me.myTasks().iter().find(|t| t.alive() && t.TaskType() == kind && !t.IsComplete()) else { warning!("[tour] BAD  {}: the player has no such task", kind.0); self.bad += 1; return true };
                        self.task = Gc::new(t);
                    }
                    Job::Free(_) => (),
                    Job::Crisis(s) => {
                        if let Some(x) = sabotage::system::<SabotageSystemType>(SystemTypes::Sabotage) { x.set_Timer(0.0); }
                        self.task = Gc::default();
                        sabotage::update(SystemTypes::Sabotage, s.0 as u8);
                    }
                }
                if let Job::Free(kind) = &j {
                    FREE.set(false);
                    self.name = format!("{}_{kind}_1", place::map().key);
                    if LINKED.contains(&kind.as_str()) {
                        run(true);
                        link::on_hatch(|| FREE.set(true));
                        link::on_stamp(|| FREE.set(true));
                    }
                    if !games::open(kind, || FREE.set(true)) { warning!("[tour] BAD  {kind} does not open"); self.bad += 1; return true; }
                    self.half = false;
                    self.helped = false;
                    self.now = Some(j);
                    self.to(Phase::Look);
                    return true;
                }
                self.now = Some(j);
                self.to(Phase::Go);
            }
            Phase::Go => {
                if since < 0.5 { return true; }
                if let Some(Job::Free(k)) = &self.now {
                    // the two of the rex close when he sleeps
                    let good = FREE.get() || k.starts_with("rex") && rex::now().sleep >= 100.0;
                    let n = format!("{} played freely", self.name);
                    self.end(good, &n);
                    return true;
                }
                if !self.task.alive() && matches!(self.now, Some(Job::Crisis(_))) && self.seen.is_empty() {
                    if let Some(t) = me.myTasks().iter().find(|t| t.alive() && self.now.as_ref().is_some_and(|j| matches!(j, Job::Crisis(s) if t.TaskType() == task_of(*s)))) { self.task = Gc::new(t); } else if since > 4.0 { self.end(false, "the sabotage did not begin"); }
                    return true;
                }
                if self.finished() { let n = format!("{} finished", self.name); self.end(true, &n); return true; }
                // a sample that works: no waiting for it
                if let Some(t) = self.task.cast::<NormalPlayerTask>().some() { if t.TimerStarted() == NormalPlayerTask_TimerState::Started && t.TaskTimer() > 1.0 { t.set_TaskTimer(1.0); } }
                let Some(c) = self.console(me) else { if since > 6.0 { let n = format!("{} step {} has no console", self.task.TaskType().0, self.task.cast::<NormalPlayerTask>().some().map_or(-1, |t| t.taskStep())); self.end(false, &n); } return true };
                self.console = Gc::new(c);
                self.spot = 0;
                self.stand(me);
            }
            Phase::Use => {
                if since < 0.6 { return true; }
                let c = self.console.get();
                if !Minigame::Instance().alive() && since < 0.9 { c.Use(); }
                let Some(w) = Minigame::Instance().live() else { if since > 1.2 { if self.spot + 1 < SPOTS.len() { self.spot += 1; self.stand(me); return true; } let n = format!("console {}/{} opens nothing: {}", c.name(), c.ConsoleId(), why(c, me)); self.end(false, &n); } return true };
                let kind = w.name().to_string().replace("AtlasTask_", "").replace("(Clone)", "");
                let p = c.transform().position();
                self.seen.push(format!("{}/{} ({:.1}, {:.1}){}", c.name(), c.ConsoleId(), p.x, p.y, if self.spot > 0 { format!(" from ({}, {})", SPOTS[self.spot].x, SPOTS[self.spot].y) } else { String::new() }));
                self.name = format!("{}_{kind}_{}", place::map().key, self.seen.len());
                if games::state().is_none() { let n = format!("{} is no game of ours", self.name); w.ForceClose(); self.end(false, &n); return true; }
                self.half = false;
                self.to(Phase::Look);
            }
            Phase::Look => {
                if since < 1.0 { return true; }
                shot(&self.name);
                self.to(Phase::Play);
            }
            Phase::Play => {
                if since < 0.2 { return true; }
                games::play(true);
                let Some((part, errors)) = games::state() else { games::play(false); info!("[tour] {} played, {:.1} s", self.name, since); self.to(Phase::Shut); return true };
                // the second hand of a crisis at the reactor
                if let Some(Job::Crisis(s)) = self.now { if s != SystemTypes::LifeSupp && s != SystemTypes::Electrical && s != SystemTypes::Comms && since > 3.0 && !self.helped {
                    self.helped = true;
                    let hand = crate::tools::ADD_USER | (1 - self.console.ConsoleId().clamp(0, 1)) as u8;
                    let count = || sabotage::system::<ReactorSystemType>(s).map_or(-1, |r| r.UserCount());
                    let before = count();
                    sabotage::update(s, hand);
                    info!("[tour] second hand {hand} at {}: {before} -> {}", s.0, count());
                } }
                // alone nobody sends the rex to sleep in time: the last part is enough
                if matches!(&self.now, Some(Job::Free(k)) if k.starts_with("rex")) && since > 6.0 && !self.helped {
                    self.helped = true;
                    let r = rex::now();
                    if r.awake { rex::set(rex::Rex { sleep: r.sleep.max(85.0), ..r }); }
                }
                // the host's part: it gets better while the player does the right thing, and then it is over
                if matches!(&self.now, Some(Job::Free(k)) if LINKED[..2].contains(&k.as_str())) && link::now().active {
                    let mut l = link::now();
                    if link::mine(link::LEVER) || link::mine(link::CRANK) { l.level -= 12.0 * engine::delta_time(); }
                    if l.level <= 0.0 { run(false); FREE.set(true); } else { link::set(l); }
                }
                if !self.half && (part >= 0.5 || since > 3.0) { self.half = true; shot(&format!("{}_b", self.name)); }
                if since > 70.0 {
                    shot(&format!("{}_haengt", self.name));
                    let n = format!("{} hangs at {part:.2}, {errors} errors", self.name);
                    games::play(false);
                    if let Some(w) = Minigame::Instance().live() { w.Close(); }
                    self.end(false, &n);
                }
            }
            Phase::Shut => { if since < 0.8 || Minigame::Instance().alive() && since < 4.0 { return true; } self.to(Phase::Go); }
        }
        true
    }
}
every_frame! { TICK; while { S.borrow().is_some() } {
    let Some(mut t) = S.take() else { return };
    let Some(me) = now::me() else { return };
    let r = guard(core::panic::AssertUnwindSafe(|| t.tick(me)));
    let go = match r { Ok(go) => go, Err(e) => { t.end(false, &format!("{e}")); true } };
    if go { *S.borrow_mut() = Some(t); return; }
    info!("[tour] end: {} good, {} bad", t.good, t.bad);
    for m in marks() { let _ = std::fs::write(m, ""); }
} }
il2::on_test! {
    "atlas_tour" => |a| {
        let Some(me) = now::me() else { return "no player".into() };
        let d = place::map();
        let mut kinds: Vec<TaskTypes> = Vec::new();
        for t in me.myTasks().iter().filter(|t| t.alive()) { let k = t.TaskType(); if !kinds.contains(&k) && d.games.get(&k).is_some_and(|g| a.is_empty() || a.contains(&&**g)) { kinds.push(k); } }
        begin(kinds.into_iter().map(Job::Task).collect())
    };
    "atlas_crises" => |a| {
        let l = [SystemTypes::Reactor, SystemTypes::Laboratory, SystemTypes::LifeSupp, SystemTypes::Electrical, SystemTypes::Comms];
        // the train keeps the reactor and the oxygen of the game
        let (ship, map) = (ShipStatus::Instance(), place::map());
        begin(l.into_iter().enumerate().filter(|(n, s)| ship.Systems().iter().any(|x| x.0 == *s) && map.games.get(&task_of(*s)).is_some() && (a.is_empty() || a.contains(&&*n.to_string()))).map(|(_, s)| Job::Crisis(s)).collect())
    };
    "atlas_x" => |_| { games::click_x(); "clicked".into() };
    // games that are no task here: `atlas_free sawlog bake`
    "atlas_free" => |a| begin(a.iter().map(|n| Job::Free(n.to_string())).collect());
    // `do tormods link on`: the train runs away, the cars are full of smoke, the conductor comes. Until `link off`; nothing there changes by itself
    "link" => |a| {
        if let Some(&how) = a.first() { run(how == "on"); }
        format!("lever {} crank {}", link::mine(link::LEVER), link::mine(link::CRANK))
    };
}
