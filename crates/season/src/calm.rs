//! "Reduce Flashes and Shaking": one switch for all mods of this player, in the slot "TORMods.CalmEffects": `object[] { Func<bool>, Action<bool> }`.
//! Whoever comes first owns it and shows it in the Mod Options; everybody else hangs his own setting on it.
//! `season::calm::on()` in every picture that flashes, shakes or sways.
use crate::prelude::*;
use crate::ff::{array, item, put};

/// No flash brighter than this then.
pub const ALARM: f32 = 0.15;
static ASK: MainCell<RefCell<Managed>> = MainCell::new(RefCell::new(Managed::NULL));
const SLOT: &str = "TORMods.CalmEffects";

pub fn on() -> bool {
    let a = ASK.borrow();
    !a.is_null() && guard(|| thunk!("call|System.Func{bool}|Invoke" => bool, &*a => &Managed)).unwrap_or(false)
}
/// The strength of a flash as it may be shown.
pub fn flash(alpha: f32) -> f32 { if on() { alpha.min(ALARM) } else { alpha } }
/// The setting of the mod that is loading joins the switch.
pub fn join(own: &'static host::Setting<bool>) {
    let there = host::data(SLOT);
    if !there.is_null() {
        let (get, set) = (item(&there, 0), item(&there, 1));
        let on = thunk!("call|System.Func{bool}|Invoke" => bool, &get => &Managed);
        if own.get() && !on { thunk!("call|System.Action{bool}|Invoke" => (), &set => &Managed, true => bool); }
        if on != own.get() { own.set(on || own.get()); }
        // a change through the switch reaches the config of every mod
        let both = net_fn!("System.Action{bool}", |v: bool| { thunk!("call|System.Action{bool}|Invoke" => (), &set => &Managed, v => bool); own.set(v); });
        put(&there, 1, &both);
        *ASK.borrow_mut() = get;
        return;
    }
    let get = net_fn!("System.Func{bool}", | | -> bool { own.get() });
    let set = net_fn!("System.Action{bool}", |v: bool| { own.set(v) });
    let mine = array(&[&get, &set]);
    host::set_data(SLOT, &mine);
    // the switch calls whatever stands in the slot by then
    let press = net_fn!("System.Action{bool}", |v: bool| { thunk!("call|System.Action{bool}|Invoke" => (), &item(&mine, 1) => &Managed, v => bool); });
    crate::ff::toggle_row(&net_fn!("System.Func{string}", | | -> Str { Str::new("Reduce Flashes and Shaking") }), &get, &press);
    *ASK.borrow_mut() = get;
}
il2::on_test! {
    // calm [0|1]: the switch as another mod presses it
    "calm" => |a| {
        if let Some(v) = a.first() { let slot = host::data(SLOT); if !slot.is_null() { thunk!("call|System.Action{bool}|Invoke" => (), &item(&slot, 1) => &Managed, *v == "1" => bool); } }
        on().to_string()
    };
}
