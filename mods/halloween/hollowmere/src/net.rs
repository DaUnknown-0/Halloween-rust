//! The messages of Hollowmere: module `hw_base::MANOR` (236) on channel 230, then one byte that says what. Same bytes as C#.
use game::*;

pub type Sub = fn(u8, MessageReader, PlayerControl);
/// Who handles this sub byte.
pub fn on(sub: u8, f: Sub) { hw_base::MANOR.on(sub, f) }
/// To everybody else. In Freeplay nothing goes out.
pub fn tell(sub: u8, write: impl FnOnce(MessageWriter)) { hw_base::MANOR.send(sub, write); }
pub fn require_host(from: PlayerControl, what: &str) -> bool { common::net::require_host(from, what) }
