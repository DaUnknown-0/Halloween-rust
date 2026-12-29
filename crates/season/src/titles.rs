//! Titles of the evening in the statistics of Forgotten Fixes ("UTS.SessionStats"). A mod says which ones it has and counts; without Forgotten
//! Fixes nothing happens.
//! ```ignore
//! static CANDY: Title = Title { id: "hw.candy", order: 101, name: || say("Naschkatze", "Candy Glutton").into(), value: |n| format!(..) };
//! titles::add(&SEASON, &[&CANDY]);
//! titles::count("hw.candy", player, 1);
//! ```
use crate::prelude::*;

pub struct Title { pub id: &'static str, pub order: i32, pub name: fn() -> String, pub value: fn(i32) -> String }
struct State { waiting: RefCell<Vec<(&'static Season, &'static [&'static Title])>>, count: RefCell<Managed>, next: Cell<f32>, counted: Cell<i32> }
static S: MainCell<State> = MainCell::new(State { waiting: RefCell::new(Vec::new()), count: RefCell::new(Managed::NULL), next: Cell::new(0.0), counted: Cell::new(0) });
const ADD: &str = "System.Action{string,int,System.Func{string},System.Func{int,string}}";

pub fn add(s: &'static Season, l: &'static [&'static Title]) { S.waiting.borrow_mut().push((s, l)); S.next.set(0.0); }
/// Whoever answers for the mod decides before whether it counts at all (its option, the host has the mod).
pub fn count(id: &str, player: u8, n: i32) {
    look();
    let f = S.count.borrow().clone();
    if f.is_null() { return; }
    thunk!("call|System.Action{string,byte,int}|Invoke" => (), &f => &Managed, Str::new(id) => Str, player => u8, n => i32);
    S.counted.set(S.counted.get() + 1);
}
fn look() {
    if S.waiting.borrow().is_empty() { return; }
    let add = host::data("UTS.SessionStats.AddTitle");
    if !add.is(ADD) { return; }
    let count = host::data("UTS.SessionStats.Count");
    if count.is("System.Action{string,byte,int}") { *S.count.borrow_mut() = count; }
    let there = !S.count.borrow().is_null();
    let l = std::mem::take(&mut *S.waiting.borrow_mut());
    for (s, titles) in l {
        for t in titles {
            let name = net_fn!("System.Func{string}", | | -> Str { Str::new(&(t.name)()) });
            let value = net_fn!("System.Func{int,string}", |n: i32| -> Str { Str::new(&(t.value)(n)) });
            thunk!("call|System.Action{string,int,System.Func{string},System.Func{int,string}}|Invoke" => (), &add => &Managed, Str::new(t.id) => Str, t.order => i32, &name => &Managed, &value => &Managed);
        }
        s.info(format!("[Titles] {} title(s) added to the session statistics (counting {}).", titles.len(), if there { "ready" } else { "MISSING" }));
    }
}
// Forgotten Fixes may load after us
every_frame! { TRY @16; when { crate::any() } {
    if S.waiting.borrow().is_empty() { return; }
    let t = engine::real_time();
    if t < S.next.get() { return; }
    S.next.set(t + 3.0);
    look();
} }
il2::on_test! {
    // title <id> <player> <n>
    "title" => |a| { if let [id, p, n] = a { count(id, p.parse().unwrap_or(0), n.parse().unwrap_or(1)); } format!("waiting {} counted {}", S.waiting.borrow().len(), S.counted.get()) };
}
