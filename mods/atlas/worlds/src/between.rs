//! What the two halves of this package tell each other. Whoever needs something from the other half asks here.
use atlas_base::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Weather { #[default] Clear, Rain, Fog, Storm }
static WEATHER: MainCell<Cell<Weather>> = MainCell::new(Cell::new(Weather::Clear));
/// Set by the weather of the forest, `Clear` when its map goes.
pub fn set_weather(w: Weather) { WEATHER.set(w) }
pub fn weather() -> Weather { WEATHER.get() }

static RIDING: MainCell<Cell<Option<fn(u8) -> bool>>> = MainCell::new(Cell::new(None));
/// The ferries say who sits in one of them: whoever does is not moved by anything else.
pub fn riders(f: fn(u8) -> bool) { RIDING.set(Some(f)) }
pub fn riding(id: u8) -> bool { RIDING.get().is_some_and(|f| f(id)) }
