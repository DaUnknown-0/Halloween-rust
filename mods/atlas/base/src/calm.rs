//! One switch against flashing, shaking and tilting for all mods of this player, in the slot "TORMods.CalmEffects": { Func<bool>, Action<bool> }.
//! Whoever comes first owns it and shows it in the Mod Options; everybody else hangs his own config on it.
use il2::host::{self, set_data};
use il2::prelude::*;
use il2::net_fn;

crate::shared! { REDUCE: bool = ("Accessibility", "ReduceFlashes", false, "Damp all screen flashes and switch camera shaking and tilting off (sabotage alarms, lightning, meteors, turbulence, fireworks). One switch for all of these mods. Only affects you."); }
/// No flash brighter than this then.
pub const ALARM: f32 = 0.15;
static ASK: MainCell<RefCell<Managed>> = MainCell::new(RefCell::new(Managed::NULL));
const SLOT: &str = "TORMods.CalmEffects";

pub fn on() -> bool {
    let a = ASK.borrow();
    if a.is_null() { return REDUCE.get(); }
    guard(|| thunk!("call|System.Func{bool}|Invoke" => bool, &*a => &Managed)).unwrap_or(false)
}
fn item(l: &Managed, i: i32) -> Managed { thunk!("call|System.Array|GetValue|int" => Managed, l => &Managed, i => i32) }
fn put(l: &Managed, i: i32, v: &Managed) { thunk!("call|System.Array|SetValue|object,int" => (), l => &Managed, v => &Managed, i => i32); }
/// `object[]`
fn array(l: &[&Managed]) -> Managed {
    let list = thunk!("new|System.Collections.Generic.List{System.Object}|" => Managed);
    for o in l { thunk!("call|System.Collections.Generic.List{System.Object}|Add" => (), &list => &Managed, o => &Managed); }
    thunk!("call|System.Collections.Generic.List{System.Object}|ToArray" => Managed, &list => &Managed)
}
pub(crate) fn start() {
    let there = host::data(SLOT);
    if !there.is_null() {
        let (get, set) = (item(&there, 0), item(&there, 1));
        if !crate::lead::here() { *ASK.borrow_mut() = get; return; }
        let on = thunk!("call|System.Func{bool}|Invoke" => bool, &get => &Managed);
        if REDUCE.get() && !on { thunk!("call|System.Action{bool}|Invoke" => (), &set => &Managed, true => bool); }
        REDUCE.set(on || REDUCE.get());
        // a change through the switch reaches the config of every mod
        let both = net_fn!("System.Action{bool}", |v: bool| { thunk!("call|System.Action{bool}|Invoke" => (), &set => &Managed, v => bool); REDUCE.set(v); });
        put(&there, 1, &both);
        *ASK.borrow_mut() = get;
        return;
    }
    if !crate::lead::here() { return; }
    let get = net_fn!("System.Func{bool}", | | -> bool { REDUCE.get() });
    let set = net_fn!("System.Action{bool}", |v: bool| { REDUCE.set(v) });
    let mine = array(&[&get, &set]);
    set_data(SLOT, &mine);
    // the switch calls whatever stands in the slot by then
    let title = net_fn!("System.Func{string}", | | -> Str { Str::new("Reduce Flashes and Shaking") });
    let press = net_fn!("System.Action{bool}", |v: bool| { thunk!("call|System.Action{bool}|Invoke" => (), &item(&mine, 1) => &Managed, v => bool); });
    thunk!("call|TorRust.Box|AddRow" => (), Str::new("Unknowns.Options.Toggles") => Str, &title => &Managed, &get => &Managed, &press => &Managed);
}
