//! The host hands out tasks by their number in the lists of the ship. They mean something only when our map stands: whatever comes earlier is held
//! back until then. Afterwards everybody looks whether a task is missing and builds it.
use crate::{choice, place, rooms, rpc};
use common::{now, people};
use game::*;
use il2::prelude::*;

type Tasks = List<NetworkedPlayerInfo_TaskInfo>;
struct State {
    held: RefCell<Vec<(Gc<PlayerControl>, Gc<Tasks>)>>, since: Cell<f32>, ship: Cell<usize>, built: Cell<f32>, replaying: Cell<bool>, next: Cell<f32>, ask: Cell<f32>,
    failed: RefCell<Vec<(u8, u32)>>, answered: RefCell<Vec<(u8, f32)>>,
}
static S: MainCell<State> = MainCell::new(State {
    held: RefCell::new(Vec::new()), since: Cell::new(0.0), ship: Cell::new(0), built: Cell::new(0.0), replaying: Cell::new(false), next: Cell::new(0.0), ask: Cell::new(0.0), failed: RefCell::new(Vec::new()), answered: RefCell::new(Vec::new()),
});
const ASK: u8 = 22;
const LIST: u8 = 23;
const MOST: usize = 64;

pub(crate) fn start() { rpc::register(ASK, asked); rpc::register(LIST, answer); }
fn ready() -> bool { let s = ShipStatus::Instance(); s.alive() && s.0 as usize == S.ship.get() }

patch! { SET = PlayerControl::M_SetTasks, (this: PlayerControl, tasks: Tasks); prefix {
    if S.replaying.get() || ready() || !crate::on() || choice::selected().is_none() || !choice::on_skeld() { return Run; }
    let mut l = S.held.borrow_mut();
    if l.is_empty() { S.since.set(engine::real_time()); }
    l.retain(|h| h.0.alive() && !h.0.same(this));
    info!("[Atlas/TaskDefer] {}: {} task(s) held until the map is built", people::name(this), tasks.len());
    l.push((Gc::new(this), Gc::new(tasks)));
    Skip
} }
patch! { STARTED = ShipStatus::M_Start, (this: ShipStatus); postfix @LAST {
    S.ship.set(this.0 as usize);
    S.built.set(engine::real_time());
    S.next.set(0.0);
    S.ask.set(0.0);
    S.failed.borrow_mut().clear();
    S.answered.borrow_mut().clear();
    number(this, "map built");
    replay("map built");
} }
patch! { GONE = ShipStatus::M_OnDestroy, (this: ShipStatus); postfix { if this.0 as usize == S.ship.get() { S.ship.set(0); } S.held.borrow_mut().clear(); } }
fn replay(why: &str) {
    let l = S.held.take();
    S.replaying.set(true);
    for (who, tasks) in l.iter().filter(|h| h.0.alive()) {
        match guard(|| who.SetTasks(tasks.get())) { Ok(()) => info!("[Atlas/TaskDefer] {}: {} task(s) set ({why})", people::name(who.get()), tasks.len()), Err(e) => error!("[Atlas/TaskDefer] {}: replay failed: {e}", people::name(who.get())) }
    }
    S.replaying.set(false);
}

/// Numbers the tasks as the host does in `ShipStatus.Begin`, which guests never run.
fn number(ship: ShipStatus, why: &str) {
    if !place::active() { return; }
    let given = || PlayerControl::AllPlayerControls().iter().any(|p| p.alive() && p.Data().live().is_some_and(|d| !d.Tasks().is_null() && !d.Tasks().is_empty()));
    if now::am_host() && given() { return; }
    if let Err(e) = guard(|| ship.AssignTaskIndexes()) { error!("[Atlas/TaskDefer] renumbering failed ({why}): {e}"); }
}
fn in_order(ship: ShipStatus) -> bool { rooms::tasks(ship).iter().flat_map(|l| l.iter().collect::<Vec<_>>()).filter(|t| t.alive()).enumerate().all(|(i, t)| t.Index() == i as i32) }

every_frame! { LOOK @16; while { now::ship() } {
    let t = engine::real_time();
    if !S.held.borrow().is_empty() && t - S.since.get() > 8.0 { replay("no map start after 8 s"); }
    if t < S.next.get() || !place::active() || !ready() { return; }
    S.next.set(t + 2.0);
    let ship = ShipStatus::Instance();
    if !now::am_host() && !in_order(ship) { number(ship, "lists changed after the build"); }
    let age = t - S.built.get();
    if age < 3.0 || now::client().is_none_or(|c| c.IsGameOver() || !c.AmConnected()) { return; }
    let Some(me) = now::me() else { return };
    if !now::am_host() && age >= 4.0 && t >= S.ask.get() && !impostor(me) { S.ask.set(t + 30.0); rpc::send(ASK, |_| ()); }
    for p in PlayerControl::AllPlayerControls().iter().filter(|p| p.alive()) { if let Err(e) = guard(|| check(p, ship, p.same(me))) { error!("[Atlas/TaskDefer] check of {}: {e}", people::name(p)); } }
} }
fn impostor(p: PlayerControl) -> bool { p.Data().live().is_none_or(|d| d.Role().live().is_some_and(|r| r.IsImpostor())) }
/// Builds the tasks this player should have and has not.
fn check(p: PlayerControl, ship: ShipStatus, me: bool) {
    let Some(d) = p.Data().live().filter(|d| !d.Disconnected() && !d.Tasks().is_null()) else { return };
    if impostor(p) || p.myTasks().is_null() { return; }
    let have: Vec<u32> = p.myTasks().iter().filter(|t| t.alive()).filter_map(|t| t.cast::<NormalPlayerTask>().some()).map(|t| t.Id()).collect();
    if have.len() >= d.Tasks().len() || (!me && have.is_empty()) { return; }
    let mut built = 0;
    for i in d.Tasks().iter().filter(|i| !i.is_null() && !have.contains(&i.Id())) {
        let key = (p.PlayerId(), i.Id());
        if S.failed.borrow().contains(&key) { continue; }
        let made = guard(|| -> Result<(), String> {
            let t = instantiate(ship.GetTaskById(i.TypeId()).live().ok_or("no prototype on this map")?, p.transform());
            t.set_Id(i.Id());
            t.set_Owner(p);
            if let Err(e) = guard(|| t.Initialize()) { UObject::Destroy(t.gameObject()); return Err(e); }
            if i.Complete() { t.set_taskStep(t.MaxStep()); }
            p.myTasks().add(t.up());
            Ok(())
        }).and_then(|r| r);
        match made { Ok(()) => built += 1, Err(e) => { S.failed.borrow_mut().push(key); error!("[Atlas/TaskDefer] repair {}: task {} (type index {}) failed: {e}", people::name(p), i.Id(), i.TypeId()); } }
    }
    if built > 0 { warning!("[Atlas/TaskDefer] repair {}: {built} missing task object(s) rebuilt ({} of {} now)", people::name(p), have.len() + built, d.Tasks().len()); }
}

/// Host: a guest wants to know which tasks he has.
fn asked(_: MessageReader, from: PlayerControl) {
    let Some(d) = from.Data().live().filter(|d| rpc::to_host() && !d.Tasks().is_null()) else { return };
    let (id, t) = (from.PlayerId(), engine::real_time());
    let mut l = S.answered.borrow_mut();
    if l.iter().any(|a| a.0 == id && t - a.1 < 10.0) { return; }
    l.retain(|a| a.0 != id);
    l.push((id, t));
    let tasks: Vec<NetworkedPlayerInfo_TaskInfo> = d.Tasks().iter().take(MOST).collect();
    rpc::send_to(from.OwnerId(), LIST, |w| { w.Write_Byte(id); w.Write_Byte(tasks.len() as u8); for i in &tasks { w.Write_UInt32(i.Id()); w.Write_Byte(i.TypeId()); w.Write(i.Complete()); } });
}
fn answer(r: MessageReader, from: PlayerControl) {
    if !rpc::from_host(from) || now::am_host() { return; }
    let (id, n) = (r.ReadByte(), r.ReadByte() as usize);
    let Some(d) = now::me().filter(|m| m.PlayerId() == id && n <= MOST).and_then(|m| m.Data().live()).filter(|d| !d.Tasks().is_null()) else { return };
    let mut added = 0;
    for _ in 0..n {
        let (id, kind, done) = (r.ReadUInt32(), r.ReadByte(), r.ReadBoolean());
        if d.Tasks().iter().any(|t| !t.is_null() && t.Id() == id) { continue; }
        let t = NetworkedPlayerInfo_TaskInfo::new_Byte_UInt32(kind, id);
        t.set_Complete(done);
        d.Tasks().add(t);
        added += 1;
    }
    if added == 0 { return; }
    warning!("[Atlas/TaskDefer] host list has {n} task(s), {added} were missing in this client's list: added");
    S.next.set(0.0);
    if let Some(g) = GameData::Instance().live() { g.RecomputeTaskCounts(); }
}
