//! Messages of the two mods: channel 230, which belongs to Unknown's Collection, then the byte of the module. Same bytes as in C#.
//! ```ignore
//! pub static MODES: Module = Module::new(&SEASON, 240, "HalloweenModes");
//! MODES.open();                                    // once, in the base crate
//! MODES.on(3, |sub, r, from| { .. });              // the part that serves this sub byte, or `on_range(0..=9, f)`
//! MODES.send(3, |w| w.Write_Byte(7));              // to everybody else; nothing in Freeplay
//! ```
//! Who sent it stands in `from`, never in the payload: `net::require_host(from, "Zombie.Bite")`, `net::require_owner_or_host(from, owner, "..")`.
use crate::prelude::*;
pub use common::net::*;
pub use common::rpc::can_send;
use common::rpc;
use std::ops::RangeInclusive;

pub const CHANNEL: u8 = 230;
/// Sub byte, the rest of the message, who sent it.
pub type Sub = fn(u8, MessageReader, PlayerControl);
pub struct Module { of: &'static Season, pub id: u8, pub tag: &'static str, subs: MainCell<RefCell<Vec<(RangeInclusive<u8>, Sub)>>> }
static OPEN: MainCell<RefCell<Vec<&'static Module>>> = MainCell::new(RefCell::new(Vec::new()));

impl Module {
    pub const fn new(of: &'static Season, id: u8, tag: &'static str) -> Self { Module { of, id, tag, subs: MainCell::new(RefCell::new(Vec::new())) } }
    pub fn on(&self, sub: u8, f: Sub) { self.on_range(sub..=sub, f) }
    pub fn on_range(&self, subs: RangeInclusive<u8>, f: Sub) {
        let mut l = self.subs.borrow_mut();
        if l.iter().any(|s| s.0.start() <= subs.end() && subs.start() <= s.0.end()) { self.of.error(format!("[{}] sub bytes {subs:?} are served twice", self.tag)); }
        l.push((subs, f));
    }
    pub fn open(&'static self) {
        OPEN.borrow_mut().push(self);
        // the handler finds the module by its byte
        if let Err(e) = guard(|| register(self.tag, self.id, receive)) { self.of.error(format!("[{}] registration failed: {e}", self.tag)); }
    }
    /// To everybody else. Nothing goes out in Freeplay or before the own player stands in the lobby; false then.
    pub fn send(&self, sub: u8, write: impl FnOnce(MessageWriter)) -> bool { self.send_to(-1, sub, write) }
    /// To one client.
    pub fn send_to(&self, client: i32, sub: u8, write: impl FnOnce(MessageWriter)) -> bool {
        if now::free_play() || !can_send() { return false; }
        rpc::send_raw(CHANNEL, client, |w| { w.Write_Byte(self.id); w.Write_Byte(sub); write(w) });
        true
    }
}
fn receive(r: MessageReader, from: PlayerControl) {
    let id = rpc::module();
    let Some(m) = OPEN.borrow().iter().copied().find(|m| m.id == id) else { return };
    let sub = r.ReadByte();
    let f = m.subs.borrow().iter().find(|s| s.0.contains(&sub)).map(|s| s.1);
    match f { Some(f) => if let Err(e) = guard(|| f(sub, r, from)) { m.of.error(format!("[{}] message {sub}: {e}", m.tag)); }, None => m.of.warn(format!("[{}] unknown message {sub}", m.tag)) }
}

/// The Collection reads the channel. In this DLL it serves our modules itself; the C# one takes a handler.
fn register(tag: &'static str, module: u8, h: rpc::Handler) {
    if common::collection::here() || il2::own::active() || host::api().is_none() { return rpc::guest(CHANNEL, module, tag, h); }
    HANDLERS.borrow_mut().push((module, tag, h));
    // one closure per module would need its number inside: the first byte is gone by the time we are called
    let f = net_fn!("System.Action{Hazel.MessageReader}", |r: MessageReader| { outside(module, r) });
    thunk!("call|UnknownsCollection.UCRpc|Register" => (), module => u8, &f => &Managed);
}
static HANDLERS: MainCell<RefCell<Vec<(u8, &'static str, rpc::Handler)>>> = MainCell::new(RefCell::new(Vec::new()));
fn outside(module: u8, r: MessageReader) {
    let h = HANDLERS.borrow().iter().find(|h| h.0 == module).map(|h| (h.1, h.2));
    let sender = thunk!("sget|UnknownsCollection.UCRpc|Sender" => PlayerControl);
    if let Some((tag, h)) = h { rpc::run(tag, module, h, r, sender); }
}
