//! A console belongs to the room it stands in, not to the one it had on the Skeld: task list, arrows and the overview then agree. Tasks that name a
//! room get a copy that names the new one.
use crate::map::inside;
use crate::place;
use game::*;
use il2::prelude::*;

struct State { align: RefCell<Vec<(i32, SystemTypes)>> }
static S: MainCell<State> = MainCell::new(State { align: RefCell::new(Vec::new()) });
pub(crate) fn gone() { S.align.borrow_mut().clear(); }

const SABOTAGE: [TaskTypes; 7] = [TaskTypes::ResetReactor, TaskTypes::FixLights, TaskTypes::FixComms, TaskTypes::RestoreOxy, TaskTypes::ResetSeismic, TaskTypes::StopCharles, TaskTypes::MushroomMixupSabotage];
pub fn is_sabotage(c: Console) -> bool { c.TaskTypes().iter().any(|t| SABOTAGE.contains(&t)) }
/// Has a part in this step of the task.
pub fn serves(c: Console, t: TaskTypes, step: i32) -> bool { c.ValidTasks().iter().any(|s| !s.is_null() && s.taskType() == t && s.taskStep().Contains(step)) }
fn has(c: Console, t: TaskTypes) -> bool { c.TaskTypes().iter().any(|x| x == t) }
/// Common, long, short: the order in which the ship counts them.
pub(crate) fn tasks(ship: ShipStatus) -> [Arr<NormalPlayerTask>; 3] { [ship.CommonTasks(), ship.LongTasks(), ship.ShortTasks()] }

struct Moved { console: Console, from: SystemTypes }
pub(crate) fn apply(ship: ShipStatus, consoles: &[Console], keys: &[String]) {
    gone();
    let d = place::map();
    if d.rooms.is_empty() { return; }
    let mut all: Vec<Moved> = Vec::new();
    for (c, key) in consoles.iter().zip(keys).filter(|(c, _)| c.alive()) {
        let at = c.transform().position().xy();
        if at.y < -250.0 { continue; }
        let from = c.Room();
        all.push(Moved { console: *c, from });
        if is_sabotage(*c) { continue; }
        // where rooms overlap, his own comes first
        let mut here = d.rooms.iter().filter(|r| r.area.len() >= 3 && inside(&r.area, at)).map(|r| r.room);
        let Some(first) = here.next() else { continue };
        if first == from || here.any(|r| r == from) { continue; }
        c.set_Room(first);
        info!("[Atlas/Rooms] {key}: {} -> {}", from.0, first.0);
    }
    let moved = |m: &&Moved| m.console.Room() != m.from;
    if !all.iter().any(|m| moved(&m)) { return; }
    let follow = |t: TaskTypes, step: i32| -> Vec<(SystemTypes, SystemTypes)> { all.iter().filter(moved).filter(|m| serves(m.console, t, step)).map(|m| (m.from, m.console.Room())).collect() };
    let to = |l: &[(SystemTypes, SystemTypes)], from: SystemTypes| l.iter().find(|m| m.0 == from).map(|m| m.1);
    let (divert, download, garbage) = (follow(TaskTypes::DivertPower, 1), follow(TaskTypes::UploadData, 0), follow(TaskTypes::EmptyGarbage, 0));
    // the first step of a task whose only console in that room has moved away
    let start = |t: NormalPlayerTask| {
        let kind = t.TaskType();
        if kind == TaskTypes::FixWiring || kind == TaskTypes::DivertPower { return None; }
        let mine: Vec<&Moved> = all.iter().filter(|m| serves(m.console, kind, 0) || has(m.console, kind)).collect();
        if mine.iter().any(|m| m.console.Room() == t.StartAt()) { return None; }
        mine.into_iter().find(|m| moved(m) && m.from == t.StartAt()).map(|m| m.console.Room())
    };
    let holder = place::child(ship.gameObject(), "AtlasRoomTasks", 0);
    holder.SetActive(false);
    let mut copies = 0;
    let mut remap = |l: Arr<NormalPlayerTask>| {
        let mut out: Vec<NormalPlayerTask> = l.iter().collect();
        for t in out.iter_mut().filter(|t| t.alive()) {
            let kind = t.TaskType();
            let target = t.cast::<DivertPowerTask>().some();
            let room = match target {
                Some(p) => to(&divert, p.TargetSystem()),
                None if kind == TaskTypes::UploadData && to(&download, t.StartAt()).is_some() => to(&download, t.StartAt()),
                None if kind == TaskTypes::EmptyGarbage && to(&garbage, t.StartAt()).is_some() => to(&garbage, t.StartAt()),
                None => start(*t),
            };
            let Some(room) = room else { continue };
            let copy = instantiate(*t, holder.transform());
            copy.set_name(t.name());
            copy.set_Index(t.Index());
            match copy.cast::<DivertPowerTask>().some() { Some(p) => p.set_TargetSystem(room), None => copy.set_StartAt(room) }
            *t = copy;
            copies += 1;
        }
        Arr::refs(&out)
    };
    ship.set_CommonTasks(remap(ship.CommonTasks()));
    ship.set_ShortTasks(remap(ship.ShortTasks()));
    ship.set_LongTasks(remap(ship.LongTasks()));
    if all.iter().any(|m| moved(&m) && has(m.console, TaskTypes::AlignEngineOutput)) { *S.align.borrow_mut() = all.iter().filter(|m| has(m.console, TaskTypes::AlignEngineOutput)).map(|m| (m.console.ConsoleId(), m.console.Room())).collect(); }
    info!("[Atlas/Rooms] {} console(s) take their room from their place, {copies} task prefab(s) copied", all.iter().filter(moved).count());
}

// The game itself writes "upper engine" and "lower engine" into this task.
const UNSET: SystemTypes = SystemTypes(250);
patch! { ALIGN = NormalPlayerTask::M_UpdateArrowAndLocation, (this: NormalPlayerTask); while { !S.align.borrow().is_empty() } state (was: Option<SystemTypes>);
    prefix { if this.TaskType() == TaskTypes::AlignEngineOutput { was = Some(this.StartAt()); this.set_StartAt(UNSET); } Run }
    postfix {
        let Some(was) = was else { return };
        let now = this.StartAt();
        let id = if now == SystemTypes::LowerEngine { 1 } else { 0 };
        if now == UNSET { this.set_StartAt(was); } else if let Some(r) = S.align.borrow().iter().find(|a| a.0 == id) { this.set_StartAt(r.1); }
    }
}
