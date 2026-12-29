//! Forest: fallen trees lie across the paths, felled by an impostor or by lightning. One saws them apart, after 45 s they are gone by themselves.
use crate::air;
use crate::between::{weather, Weather};
use alarm::{Hint, Station};
use atlas_base::{guard, prelude::*};
use sabotage::Kind;
use std::collections::BTreeMap;

const SABOTAGE: u8 = 1;
const START: u8 = 3;
const REPAIR: u8 = 5;
const END: u8 = 6;
const LIES: f32 = 45.0;
const REACH: f32 = 1.9;
const HINT: Hint = Hint { text: "USE TO SAW", up: 1.1, color: Color::rgb(1.0, 0.9, 0.4) };
struct Tree { of: Gc<GameObject>, at: Vector2, until: f32, saw: Station }
struct State { trees: RefCell<BTreeMap<u8, Tree>>, by_impostor: Cell<bool>, held: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { trees: RefCell::new(BTreeMap::new()), by_impostor: Cell::new(false), held: Cell::new(false) });
static F: Feature = Feature::new("trees", |d| d.key == "wald", || (), || { S.trees.borrow_mut().clear(); S.by_impostor.set(false); S.held.set(false); });
static KIND: Kind = Kind {
    id: SABOTAGE, on: |d| d.key == "wald" && !d.trees.is_empty(), spot: |d| d.trees[0].at, icon: "task_fallen_tree.png", scale: 0.16, own: false, critical: false,
    start: || !lying() && { S.by_impostor.set(true); fell(3); true }, active: lying, wait: || 0.0,
};
pub fn start() {
    place::add(&F);
    sabotage::add(&KIND);
    rpc::register(START, |r, from| if rpc::from_host(from) && r.ReadByte() == SABOTAGE { for _ in 0..r.ReadByte() { put(r.ReadByte()); } });
    rpc::register(REPAIR, |r, from| if rpc::to_host() && r.ReadByte() == SABOTAGE { sawn(from, r.ReadByte()); });
    rpc::register(END, |r, from| if rpc::from_host(from) && r.ReadByte() == SABOTAGE { away(r.ReadByte()); });
}
pub fn lying() -> bool { F.live() && !S.trees.borrow().is_empty() }
/// Host: a flash hit the forest.
pub fn by_lightning() { if F.live() && !lying() && !frame::critical() && air::chance(0.3) { S.by_impostor.set(false); fell(1); } }

/// Host. 8 and 9 lie on the same crossing: both would shut somebody in.
fn choose(spots: u8, taken: &[u8], n: usize, mut pick: impl FnMut(usize) -> usize) -> Vec<u8> {
    let twin = |i: u8| match i { 8 => 9, 9 => 8, _ => i };
    let mut pool: Vec<u8> = (0..spots).filter(|i| !taken.contains(i) && !taken.contains(&twin(*i))).collect();
    let mut l = Vec::new();
    while l.len() < n && !pool.is_empty() { let i = pool.remove(pick(pool.len())); pool.retain(|p| *p != twin(i)); l.push(i); }
    l
}
fn fell(n: usize) {
    let taken: Vec<u8> = S.trees.borrow().keys().copied().collect();
    let l = choose(place::map().trees.len().min(255) as u8, &taken, n, |n| Random::Range_Int32_Int32(0, n as i32) as usize);
    info!("[Atlas/World] trees {l:?} fall");
    for i in &l { put(*i); }
    rpc::send(START, |w| { w.Write_Byte(SABOTAGE); w.Write_Byte(l.len() as u8); for i in &l { w.Write_Byte(*i); } });
}
fn put(i: u8) {
    let d = place::map();
    let Some(t) = d.trees.get(i as usize).filter(|_| F.live() && !S.trees.borrow().contains_key(&i)) else { return };
    let r = place::sprite(place::world(), &format!("Atlas_Tree_{i}"), place::SHIP, art::task("task_fallen_tree.png", 100.0, v2(0.5, 0.5)), v3(t.at.x, t.at.y, place::depth(t.at.y) - 0.001));
    // it lies across the path
    r.transform().set_localRotation(Quaternion::euler_z(if t.horizontal { 90.0 } else { 0.0 }));
    r.transform().set_localScale(v3(t.len / 4.2, 1.0, 1.0));
    let c = r.gameObject().add::<BoxCollider2D>();
    c.set_size(v2(4.0, 0.5));
    c.set_enabled(false);
    guard::clear(c, &format!("fallen tree {i}"));
    c.set_enabled(true);
    let saw = alarm::station(t.at, REACH, "SAW", "task_saw.png", HINT, (Vector2::ZERO, 1.6), move || { games::open("sawlog", move || repair(i)); });
    S.trees.borrow_mut().insert(i, Tree { of: Gc::new(r.gameObject()), at: t.at, until: engine::time() + LIES, saw });
}
fn away(i: u8) {
    let Some(t) = S.trees.borrow_mut().remove(&i) else { return };
    t.saw.remove();
    if t.of.alive() { UObject::Destroy(t.of.get()); }
    info!("[Atlas/World] tree {i} is gone");
}
fn repair(i: u8) { if now::am_host() { if let Some(me) = now::me() { sawn(me, i); } } else { rpc::send(REPAIR, |w| { w.Write_Byte(SABOTAGE); w.Write_Byte(i); }); } }
/// Host.
fn sawn(from: PlayerControl, i: u8) {
    let Some(at) = S.trees.borrow().get(&i).map(|t| t.at) else { return };
    if now::meeting() { return; }
    if !uses::host_near(from, at, REACH) { return warning!("[Atlas/World] repair rejected: not at tree {i}"); }
    end(i);
}
fn end(i: u8) { away(i); rpc::send(END, |w| { w.Write_Byte(SABOTAGE); w.Write_Byte(i); }); }

// The host: how long they lie, and that the sabotages of the game rest meanwhile
every_frame! { HOST @4; while { lying() || S.held.get() } {
    if !now::am_host() || frame::meeting() { return; }
    let t = engine::time();
    let old: Vec<u8> = S.trees.borrow().iter().filter(|e| t >= e.1.until).map(|e| *e.0).collect();
    old.into_iter().for_each(end);
    if lying() { if S.by_impostor.get() { S.held.set(true); sabotage::hold(10.0); } } else if S.held.replace(false) { sabotage::game_pause(30.0); }
} }

// Rain cools the reactor: it lasts twice as long
patch! { SLOW = ReactorSystemType::M_Deteriorate, (this: ReactorSystemType, dt: f32); while { place::is("wald") && matches!(weather(), Weather::Rain | Weather::Storm) } prefix { dt *= 0.5; Run } }

il2::on_test! {
    // `do tormods trees fell`: three of them, the player beside one; `trees rain`: only the weather, and sabotages need not wait
    "trees" => |a| {
        match a.first().copied().unwrap_or("") { "fell" => { (KIND.start)(); } "rain" => { crate::between::set_weather(Weather::Rain); if let Some(s) = sabotage::system::<SabotageSystemType>(SystemTypes::Sabotage) { s.set_Timer(0.0); } } _ => () }
        let at = S.trees.borrow().values().next().map(|t| t.at);
        if let (Some(at), Some(me), Some(&"fell")) = (at, now::me(), a.first()) { me.NetTransform().RpcSnapTo(at + v2(0.0, -1.2)); }
        format!("trees {:?}, {:?}", S.trees.borrow().iter().map(|(i, t)| (*i, (t.until - engine::time()) as i32)).collect::<Vec<_>>(), weather())
    };
}

#[cfg(test)]
#[test]
fn never_both_at_the_crossing() {
    assert_eq!(choose(12, &[], 3, |_| 0), [0, 1, 2]);
    assert_eq!(choose(12, &[8], 3, |n| n - 1), [11, 10, 7]);
    let l = choose(10, &[], 10, |n| n - 1);
    assert!(l.contains(&9) && !l.contains(&8) && l.len() == 9);
    assert_eq!(choose(2, &[0, 1], 3, |_| 0), []);
}
