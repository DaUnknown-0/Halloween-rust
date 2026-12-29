//! Tasks from other maps of the game, `foreignTasks` in the map file: the console is a copy of one of the Skeld, the task a copy of theirs. The map
//! they come from is loaded while everybody waits in the lobby.
use crate::map::{task_name, Def};
use crate::{blocks, place};
use common::now;
use game::*;
use il2::prelude::*;

struct State { ships: RefCell<Vec<(i32, Prefab)>>, standing: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { ships: RefCell::new(Vec::new()), standing: Cell::new(false) });
const OURS: &str = "Atlas_";

fn load(ship: i32) -> bool {
    if S.ships.borrow().iter().any(|s| s.0 == ship) { return true; }
    let key = now::client().map(|c| c.ShipPrefabs()).filter(|l| (0..l.len() as i32).contains(&ship)).map(|l| l.get(ship as usize)).filter(|r| !r.is_null()).map(|r| r.RuntimeKey());
    let Some(key) = key.filter(|k| !k.is_null()) else { return false };
    S.ships.borrow_mut().push((ship, Prefab::load(Str(key.0))));
    true
}
/// In the lobby: loads what the chosen map needs and lets go of the rest.
pub(crate) fn preload(d: Option<&Def>) {
    let need = |s: i32| d.is_some_and(|d| d.foreign.iter().any(|f| f.ship == s));
    // taken out of the list first: a borrow in the condition would last through the loop
    let over: Vec<_> = if S.standing.get() { Vec::new() } else { S.ships.borrow_mut().extract_if(.., |s| !need(s.0)).collect() };
    for (n, p) in over { p.release(); info!("[Atlas/ForeignTask] map {n} released"); }
    if let Some(d) = d { for f in &d.foreign { load(f.ship); } }
}
/// Copies hang below the ship and go with it. The prefabs stay until the lobby decides what is needed next.
pub(crate) fn gone() { S.standing.set(false); }

pub(crate) fn build(ship: ShipStatus, outline: Material) {
    let d = place::map();
    if d.foreign.is_empty() { return; }
    let Some(model) = ship.AllConsoles().iter().find(|c| c.alive() && c.class_name() == "Console" && c.TaskTypes().len() == 1) else { warning!("[Atlas/ForeignTask] no console to copy, none added"); return };
    S.standing.set(true);
    let holder = place::child(ship.gameObject(), "AtlasForeignTasks", 0);
    holder.SetActive(false);
    // everybody counts the same, also when one of them fails
    let first = crate::rooms::tasks(ship).iter().flat_map(|l| l.iter().collect::<Vec<_>>()).filter(|t| t.alive()).map(|t| t.Index() + 1).max().unwrap_or(0);
    let mut consoles: Vec<Console> = ship.AllConsoles().iter().collect();
    let from = engine::real_time();
    let mut added = 0;
    for (i, f) in d.foreign.iter().enumerate() {
        match guard(|| one(ship, &d, f, first + i as i32, model, holder, outline)) { Ok(Ok(c)) => { consoles.push(c); added += 1; } Ok(Err(e)) => warning!("[Atlas/ForeignTask] {}: {e}", f.task.0), Err(e) => error!("[Atlas/ForeignTask] {}: {e}", f.task.0) }
    }
    ship.set_AllConsoles(Arr::refs(&consoles));
    info!("[Atlas/ForeignTask] {added} of {} added in {:.0} ms", d.foreign.len(), (engine::real_time() - from) * 1000.0);
}
fn one(ship: ShipStatus, d: &Def, f: &crate::map::Foreign, index: i32, model: Console, holder: GameObject, outline: Material) -> Result<Console, String> {
    if !load(f.ship) { return Err(format!("map {} is not known", f.ship)); }
    let source = S.ships.borrow().iter().find(|s| s.0 == f.ship).map(|s| s.1.wait()).and_then(|o| o.live()).and_then(|o| o.get::<ShipStatus>().live()).ok_or("the map could not be loaded")?;
    let lists = [source.CommonTasks(), source.ShortTasks(), source.LongTasks()];
    let (kind, found) = lists.iter().enumerate().find_map(|(k, l)| l.iter().find(|t| t.alive() && t.TaskType() == f.task).map(|t| (k, t))).ok_or_else(|| format!("not in map {}", f.ship))?;
    let at = *d.consoles.get(f.console.as_str()).ok_or_else(|| format!("no slot {}", f.console))?;
    let name = task_name(f.task);
    let task = instantiate(found, holder.transform());
    task.set_name(format!("{OURS}{name}"));
    task.set_StartAt(f.room);
    task.set_Index(index);
    if f.task == TaskTypes::ResetBreakers { task.set_MaxStep(task.MaxStep().min(if d.games.has(&f.task) { 1 } else { 3 })); }
    let add = |l: Arr<NormalPlayerTask>| { let mut l: Vec<NormalPlayerTask> = l.iter().collect(); l.push(task); Arr::refs(&l) };
    match kind { 0 => ship.set_CommonTasks(add(ship.CommonTasks())), 1 => ship.set_ShortTasks(add(ship.ShortTasks())), _ => ship.set_LongTasks(add(ship.LongTasks())) }

    let c = instantiate(model, model.transform().parent());
    let t = c.transform();
    c.set_name(format!("{OURS}{name}Console"));
    for i in (0..t.childCount()).rev() { let o = t.GetChild(i); let n = o.name().to_string(); if n == "Atlas_Block" || n == "Atlas_ConsoleMarker" { UObject::DestroyImmediate(o.gameObject()); } }
    let kinds = c.TaskTypes();
    kinds.put(0, f.task);
    c.set_ValidTasks(Arr::refs(&[] as &[TaskSet]));
    c.set_ConsoleId(0);
    c.set_Room(f.room);
    c.set_checkWalls(false);
    c.set_onlySameRoom(false);
    c.set_onlyFromBelow(false);
    place::move_to(t, at);
    blocks::stand(t);
    c.set_Image(blocks::apply(c.gameObject(), &f.console, c.Image(), outline, None));
    info!("[Atlas/ForeignTask] {name} from map {} (index {index}) at {} ({:.1},{:.1})", f.ship, f.console, at.x, at.y);
    Ok(c)
}

fn takes(task: NormalPlayerTask, c: Console) -> bool {
    let ours = |o: UObject| o.name().to_string().starts_with(OURS);
    c.alive() && !task.IsComplete() && c.TaskTypes().iter().any(|t| t == task.TaskType()) && ours(c.up()) && ours(task.up())
}
patch! { VALID = NormalPlayerTask::M_ValidConsole, (this: NormalPlayerTask, c: Console) -> (r: bool); while { S.standing.get() } postfix { if !r { r = takes(this, c); } } }
patch! { VALID_TOWEL = TowelTask::M_ValidConsole, (this: TowelTask, c: Console) -> (r: bool); while { S.standing.get() } postfix { if !r { r = takes(this.up(), c); } } }
