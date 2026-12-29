//! What the two mods share with TOR - Forgotten Fixes and all others through the AppDomain. Nothing happens, and nothing breaks, while the other
//! side is missing; the names and types are the same for C# and Rust mods.
use crate::prelude::*;

// ---- object[] and List<object> of .NET

pub fn item(l: &Managed, i: i32) -> Managed { thunk!("call|System.Array|GetValue|int" => Managed, l => &Managed, i => i32) }
pub fn put(l: &Managed, i: i32, v: &Managed) { thunk!("call|System.Array|SetValue|object,int" => (), l => &Managed, v => &Managed, i => i32); }
pub fn len(l: &Managed) -> i32 { if l.is("System.Array") { thunk!("get|System.Array|Length" => i32, l => &Managed) } else { 0 } }
/// `new List<object>()`
pub fn list() -> Managed { thunk!("new|System.Collections.Generic.List{System.Object}|" => Managed) }
pub fn push(l: &Managed, v: &Managed) { thunk!("call|System.Collections.Generic.List{System.Object}|Add" => (), l => &Managed, v => &Managed); }
pub fn to_array(l: &Managed) -> Managed { thunk!("call|System.Collections.Generic.List{System.Object}|ToArray" => Managed, l => &Managed) }
/// `new object[] { .. }`
pub fn array(l: &[&Managed]) -> Managed { let x = list(); for o in l { push(&x, o); } to_array(&x) }
/// `byte[]`
pub fn bytes(data: &[u8]) -> Managed {
    let hex: String = data.iter().flat_map(|b| [b >> 4, b & 15]).map(|n| char::from_digit(n as u32, 16).unwrap_or('0')).collect();
    thunk!("call|System.Convert|FromHexString|string" => Managed, Str::new(&hex) => Str)
}
/// What stands in a `List<object>` right now. Empty for anything else.
pub fn items(l: &Managed) -> Vec<Managed> {
    if !l.is("System.Collections.Generic.List{System.Object}") { return Vec::new(); }
    let a = to_array(l);
    (0..len(&a)).map(|i| item(&a, i)).collect()
}

// ---- Forgotten Fixes

/// SHA-256 of the friend code of the author, for lobbies in which nobody has an account id.
const CODE: &str = "cf2eab42fba217e7af4237f7a3bcd35402f2790602e07d92c6344096701480c6";
/// Only the author may start the fun commands (`HalloweenOwner`, `ColdCaseOwner`).
pub fn is_author(p: PlayerControl) -> bool { p.alive() && (common::people::is_author(p) || { let c = common::people::friend_code(p); !c.is_empty() && kit::hex(&kit::sha256(c.as_bytes())) == CODE }) }
/// A fun command of the author: the host is asked first, `/load` never. Without Forgotten Fixes nobody can ask him, then only the host himself
/// may be the author. Every client calls it when the line arrives; `run` runs on every client once the host has agreed. False: nothing happens.
pub fn ask_host(line: &str, author: PlayerControl, run: impl Fn() + 'static) -> bool {
    let ask = host::data("UTS.HostConsent.Ask");
    if !ask.is("System.Action{string,PlayerControl,System.Action}") { let own = common::net::is_host(author); if own { run(); } return own; }
    let run = net_fn!("action", | | { run() });
    thunk!("call|System.Action{string,PlayerControl,System.Action}|Invoke" => (), &ask => &Managed, Str::new(line) => Str, author => PlayerControl, &run => &Managed);
    true
}
/// Several of our hats are one tile in the wardrobe, `label` names this one. Empty: a tile of its own again.
pub fn hat_group(hat: &str, group: &str, label: &str) {
    if common::link::ff() { return common::link::ff_hat_group(hat, group, label); }
    // the C# one says that it is here with its entry in the lobby menu
    if host::data("UTS.LobbyMenu.Add").is_null() { return; }
    thunk!("call|UsefulTORStuff.HatVariants|SetGroup|string,string,string" => (), Str::new(hat) => Str, Str::new(group) => Str, Str::new(label) => Str);
}
/// An entry in the lobby menu: where it stands, when it is to be seen, its text, what it opens, its colour. False: no lobby menu, draw an own button.
pub fn menu_entry(id: &str, order: i32, shown: fn() -> bool, text: fn() -> String, open: fn(), color: Color) -> bool {
    let add = host::data("UTS.LobbyMenu.Add");
    if !add.is("System.Action{string,int,System.Func{bool},System.Func{string},System.Action,UnityEngine.Color}") { return false; }
    let (shown, text, open) = (net_fn!("System.Func{bool}", | | -> bool { shown() }), net_fn!("System.Func{string}", | | -> Str { Str::new(&text()) }), net_fn!("action", | | { open() }));
    thunk!("call|System.Action{string,int,System.Func{bool},System.Func{string},System.Action,UnityEngine.Color}|Invoke" => (), &add => &Managed, Str::new(id) => Str, order => i32, &shown => &Managed, &text => &Managed, &open => &Managed, color => Color);
    true
}
/// Where the next free button of the lobby row stands. None: nobody else has any there.
pub fn next_button_x() -> Option<f32> { host::data("UTS.LobbyButtons.NextFreeX").as_float().filter(|x| *x > 0.0) }
/// A row in the Mod Options: title, state, switch.
pub fn toggle_row(title: &Managed, get: &Managed, set: &Managed) { thunk!("call|TorRust.Box|AddRow" => (), Str::new("Unknowns.Options.Toggles") => Str, title => &Managed, get => &Managed, set => &Managed); }
/// The same out of plain functions.
pub fn toggle(title: fn() -> String, get: fn() -> bool, set: fn(bool)) {
    toggle_row(&net_fn!("System.Func{string}", | | -> Str { Str::new(&title()) }), &net_fn!("System.Func{bool}", | | -> bool { get() }), &net_fn!("System.Action{bool}", |v: bool| { set(v) }));
}
/// A track for the music of the lobby. `flags` as in `UTS.Music.AddTrack` ("tempo"). False while Forgotten Fixes is not there.
pub fn add_track(id: &str, title: &str, group: &str, path: &str, flags: &str) -> bool {
    let add = host::data("UTS.Music.AddTrack");
    if !add.is("System.Action{string,string,string,string,string}") { return false; }
    thunk!("call|System.Action{string,string,string,string,string}|Invoke" => (), &add => &Managed, Str::new(id) => Str, Str::new(title) => Str, Str::new(group) => Str, Str::new(path) => Str, Str::new(flags) => Str);
    true
}
/// Kills that would look like cheating to Forgotten Fixes: Some(may he?) for a source this rule knows, None for all others.
pub fn attack_rule(rule: fn(PlayerControl, PlayerControl) -> Option<bool>) {
    let f = net_fn!("System.Func{PlayerControl,PlayerControl,bool?}", |source: PlayerControl, target: PlayerControl| -> Option<i32> { rule(source, target).map(i32::from) });
    let mut l = host::data("UTS.AttackRules");
    if l.is_null() { l = list(); host::set_data("UTS.AttackRules", &l); }
    push(&l, &f);
}
/// Bars beside points of the map in the replay: `layout` is asked once per round ("title|mark|mark", then a line "name|x|y" for each point),
/// `values` with every sample, one number per point for this player.
pub fn replay_markers(layout: fn() -> Option<String>, values: fn(u8) -> Option<Vec<f32>>) {
    host::set_data("UTS.ReplayMarkers.Layout", &net_fn!("System.Func{string}", | | -> Str { layout().map_or(Str::NULL, |l| Str::new(&l)) }));
    host::set_data("UTS.ReplayMarkers.Values", &net_fn!("System.Func{byte,float[]}", |player: u8| -> Managed { values(player).map_or(Managed::NULL, |v| floats(&v)) }));
}
/// `float[]` of .NET
fn floats(v: &[f32]) -> Managed {
    let l = thunk!("new|System.Collections.Generic.List{float}|" => Managed);
    for x in v { thunk!("call|System.Collections.Generic.List{float}|Add" => (), &l => &Managed, *x => f32); }
    thunk!("call|System.Collections.Generic.List{float}|ToArray" => Managed, &l => &Managed)
}
