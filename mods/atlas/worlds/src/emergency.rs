//! What the three sabotages of the train share: how they end, how a number of seconds travels, the colour of their line.
use atlas_base::prelude::*;

/// How it ended.
pub const FIXED: u8 = 0;
pub const MEETING: u8 = 1;
pub const LOST: u8 = 2;

pub fn tenths(seconds: f32) -> u16 { (seconds * 10.0).round_ties_even().clamp(0.0, 65535.0) as u16 }
pub fn color(blink: bool) -> Color { if blink { Color::rgb(1.0, 0.45, 0.4) } else { Color::rgb(1.0, 0.29, 0.25) } }
/// Of the map file, if it makes sense.
pub fn seconds(wanted: f32, or: f32) -> f32 { if wanted > 5.0 { wanted } else { or } }
/// Every third frame is often enough for a countdown and a hint.
pub struct Pace(Cell<f32>);
impl Pace {
    pub const fn new() -> MainCell<Pace> { MainCell::new(Pace(Cell::new(0.0))) }
    /// The seconds since the last look, or None when it is not time yet.
    pub fn look(&self) -> Option<f32> { let dt = self.0.get() + engine::delta_time(); let now = engine::frame_count() % 3 == 0; self.0.set(if now { 0.0 } else { dt }); now.then_some(dt) }
}
/// Host: the next sabotage has to wait.
pub fn rest() { sabotage::game_pause(30.0); sabotage::pause(30.0); }
/// Host: the impostors win. In Freeplay the round goes on.
pub fn impostors_win(why: &str) {
    if now::free_play() { return info!("[Atlas/World] {why}: the round would end now"); }
    info!("[Atlas/World] {why}: the impostors win");
    if let Some(m) = GameManager::Instance().live() { m.RpcEndGame(GameOverReason::ImpostorBySabotage, false); }
}
