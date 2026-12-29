//! What everything in the world asks in every frame, read once: me, the others, is there a meeting.
use common::now;
use game::*;
use il2::prelude::*;
use std::rc::Rc;

#[derive(Clone, Copy)]
pub struct Someone { pub who: PlayerControl, pub id: u8, pub at: Vector2, pub dead: bool, pub in_vent: bool, pub me: bool }
#[derive(Clone, Copy)]
pub struct Me { pub who: PlayerControl, pub at: Vector2, pub dead: bool }
/// Where the feet of a player are, seen from his place: his size changes that now and then, so it is read again every 60 frames.
struct Feet { who: usize, t: Gc<Transform>, by: Vector2, read: i32 }
struct State { feet: RefCell<Vec<Feet>>, me: Cell<(i32, Option<Me>)>, all: RefCell<(i32, Rc<[Someone]>)>, free: Cell<(i32, bool)>, meeting: Cell<(i32, bool)>, critical: Cell<(i32, bool)>, dark: Cell<(i32, bool)> }
static S: MainCell<std::sync::LazyLock<State>> = MainCell::new(std::sync::LazyLock::new(|| State {
    feet: RefCell::new(Vec::new()), me: Cell::new((-1, None)), all: RefCell::new((-1, Rc::new([]))), free: Cell::new((-1, false)), meeting: Cell::new((-1, false)), critical: Cell::new((-1, false)), dark: Cell::new((-1, false)),
}));
fn cached<T: Copy>(c: &Cell<(i32, T)>, f: impl FnOnce() -> T) -> T { let n = engine::frame_count(); let (at, v) = c.get(); if at == n { return v; } let v = f(); c.set((n, v)); v }

pub fn me() -> Option<Me> { cached(&S.me, || now::me().map(|who| Me { who, at: at(who, engine::frame_count()), dead: who.Data().live().is_none_or(|d| d.IsDead()) })) }
pub fn meeting() -> bool { cached(&S.meeting, now::meeting_or_exile) }
/// I am alive, can walk, and no window is open.
pub fn free() -> bool { cached(&S.free, || !meeting() && !Minigame::Instance().alive() && me().is_some_and(|m| !m.dead && !m.who.inVent() && m.who.CanMove())) }
/// Everybody, the dead too. Who has no data yet counts as dead.
pub fn all() -> Rc<[Someone]> {
    let n = engine::frame_count();
    if S.all.borrow().0 != n {
        let mine = now::me();
        let l: Rc<[Someone]> = now::players().into_iter().map(|who| { let d = who.Data().live(); Someone { who, id: who.PlayerId(), at: at(who, n), dead: d.is_none_or(|d| d.IsDead()), in_vent: who.inVent(), me: mine.is_some_and(|m| m.same(who)) } }).collect();
        *S.all.borrow_mut() = (n, l);
    }
    S.all.borrow().1.clone()
}
/// `GetTruePosition` with one call into the engine instead of five.
fn at(who: PlayerControl, n: i32) -> Vector2 {
    let mut l = S.feet.borrow_mut();
    let i = l.iter().position(|f| f.who == who.0 as usize);
    if let Some(f) = i.map(|i| &l[i]).filter(|f| n - f.read < 60 && f.t.alive()) { return f.t.position().xy() + f.by; }
    let (t, at) = (who.transform(), who.GetTruePosition());
    if let Some(i) = i { l.swap_remove(i); }
    l.retain(|f| f.t.alive());
    l.push(Feet { who: who.0 as usize, t: Gc::new(t), by: at - t.position().xy(), read: n });
    at
}
/// A sabotage that can end the round is running, of the game or of a map.
pub fn critical() -> bool { cached(&S.critical, crate::sabotage::critical) }
pub fn lights_out() -> bool { cached(&S.dark, crate::sabotage::lights_out) }
