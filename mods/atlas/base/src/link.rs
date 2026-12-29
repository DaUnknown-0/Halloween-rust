//! What the repair games of a sabotage know of it, and what they tell it. The sabotages live in `worlds` and `crisis`, the games in `mechanics`; the rex has
//! his own (`rex.rs`). A sabotage keeps its state here, in every frame or when something changes:
//! ```ignore
//! link::strain(&link::RUNAWAY);                                   // it begins: these words belong to the lever and the crank
//! link::set(link::State { active: true, level: over, left });     // 0 to 100, seconds
//! if link::mine(link::LEVER) { .. }                               // the local player holds the lever in its zone
//! games::open("brakelever", || ());                               // or "handbrake"; they close themselves when it is over
//! link::SMOKE.set(link::State { active: true, left, level: 0.0 });
//! link::on_hatch(move || request(hatch)); games::open("hatchcrank", || ());
//! link::TICKET.set(..); link::on_stamp(request); games::open("ticketpunch", || ());
//! ```
use crate::art;
use il2::prelude::*;

#[derive(Clone, Copy, Default)]
pub struct State { pub active: bool, /** 0 to 100 */ pub level: f32, /** seconds until it is lost */ pub left: f32 }
pub struct Watch(MainCell<Cell<State>>);
impl Watch {
    const fn new() -> Self { Watch(MainCell::new(Cell::new(State { active: false, level: 0.0, left: 0.0 }))) }
    pub fn set(&self, s: State) { self.0.set(s) }
    pub fn now(&self) -> State { self.0.get() }
}
pub static SMOKE: Watch = Watch::new();
pub static TICKET: Watch = Watch::new();

// ---------------------------------------------------------------------------------------------- two stations: lever and crank

pub const LEVER: u8 = 0;
pub const CRANK: u8 = 1;
/// The part of the way in which the lever brakes.
pub const PULL: (f32, f32) = (0.55, 0.85);
/// Turns a second that count at the crank.
pub const WIND: (f32, f32) = (0.6, 1.5);
/// The words of one station. `says`: nothing yet, more, too much, right.
pub struct Words { pub title: &'static str, pub gauge: &'static str, pub says: [&'static str; 4] }
/// The runaway train, and every crisis on a map of the game.
pub struct Strain {
    /// Of the bar below: "OVERSPEED 40%".
    pub bar: &'static str, pub lever: Words, pub crank: Words, pub panel: Option<&'static str>,
    /// Its own pictures, where there are any: `task_vc_<key>_<part>.png`.
    pub art: &'static str,
    /// Where the needle stands at 0 and at 100, in percent of the gauge.
    pub needle: (f32, f32),
}
pub static RUNAWAY: Strain = Strain {
    bar: "OVERSPEED", panel: None, art: "", needle: (50.0, 100.0),
    lever: Words { title: "PULL THE STEAM BRAKE", gauge: "OVERSPEED", says: ["GRAB THE LEVER", "PULL HARDER", "TOO HARD", "HOLDING"] },
    crank: Words { title: "WIND THE HANDBRAKE", gauge: "TEMPO", says: ["WIND CLOCKWISE", "FASTER", "TOO FAST", "BRAKING"] },
};
impl Strain {
    /// Its own picture of this part.
    pub fn picture(&self, part: &str) -> Option<String> { if self.art.is_empty() { return None; } Some(format!("task_vc_{}_{part}.png", self.art)).filter(|f| art::has_task(f)) }
}
static STRAIN: MainCell<Cell<&'static Strain>> = MainCell::new(Cell::new(&RUNAWAY));
static NOW: Watch = Watch::new();
static MINE: MainCell<[Cell<bool>; 2]> = MainCell::new([const { Cell::new(false) }; 2]);
pub fn strain(s: &'static Strain) { STRAIN.set(s) }
pub fn which() -> &'static Strain { STRAIN.get() }
pub fn set(s: State) { NOW.set(s) }
pub fn now() -> State { NOW.now() }
/// From the games: the local player does the right thing at this station. False as soon as the window closes.
pub fn input(station: u8, on: bool) { MINE[station as usize & 1].set(on) }
pub fn mine(station: u8) -> bool { MINE[station as usize & 1].get() }

// ---------------------------------------------------------------------------------------------- hatches, tickets

/// Turns until a hatch is open.
pub const HATCH: f32 = 2.5;
/// Seconds one holds the punch.
pub const PUNCH: f32 = 0.7;
type Told = MainCell<RefCell<Option<Box<dyn Fn()>>>>;
static OPENED: Told = MainCell::new(RefCell::new(None));
static STAMPED: Told = MainCell::new(RefCell::new(None));
/// Before `games::open("hatchcrank", ..)`: what happens when this hatch is open. The game takes it with it.
pub fn on_hatch(f: impl Fn() + 'static) { *OPENED.borrow_mut() = Some(Box::new(f)) }
/// Before `games::open("ticketpunch", ..)`: what happens when the ticket is stamped.
pub fn on_stamp(f: impl Fn() + 'static) { *STAMPED.borrow_mut() = Some(Box::new(f)) }
/// The games take what belongs to them when they open.
pub fn hatch() -> Option<Box<dyn Fn()>> { OPENED.take() }
pub fn stamp() -> Option<Box<dyn Fn()>> { STAMPED.take() }
