//! The reactor of our maps: two players at two stations. In the museum one keeps the finger on a moving print, in the forest the hose on the highest flame.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const MIDDLE: Vector2 = v2(-0.6, -0.1);
const BURNS: f32 = 2.2;
/// The place at the reactor. Whoever closes the window leaves it.
#[derive(Default)]
struct Seat { console: u8, taken: bool }
impl Seat {
    fn take(&mut self, on: bool) {
        if core::mem::replace(&mut self.taken, on) == on { return; }
        sabotage::update(SystemTypes::Reactor, if on { ADD_USER } else { REMOVE_USER } | self.console & CONSOLE_MASK);
    }
}
impl Drop for Seat { fn drop(&mut self) { self.take(false); } }
#[derive(Default)]
pub struct HoldTrack { fire: bool, seat: Seat, grace: f32, clock: f32, next: f32, flames: Vec<(Gc<SpriteRenderer>, Vector2)>, hot: usize, mark: Gc<SpriteRenderer>, aimed: Vector2, hose: Gc<LineRenderer>, says: Say, done: bool }
impl HoldTrack {
    pub fn new(fire: bool) -> Self { HoldTrack { fire, ..Default::default() } }
    fn heat(&self) { for (i, (f, _)) in self.flames.iter().enumerate() { f.set_color(Color::WHITE.alpha(if i == self.hot { 1.0 } else { 0.55 })); } }
}
impl Mechanic for HoldTrack {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.seat.console = k.console.unwrap_or(0) as u8;
        if self.fire {
            k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
            k.rect(root, v2(0.0, -0.1), v2(6.4, 3.8), Color::rgb(0.14, 0.1, 0.08), 1);
            self.flames = (0..4).map(|i| { let p = v2(-2.3 + i as f32 * 1.55, roll(-1.2, 0.9)); (Gc::new(k.sprite(root, "task_flame.png", p, 2)), p) }).collect();
            self.hose = Gc::new(k.line(root, Color::new(0.45, 0.7, 1.0, 0.85), 0.12, 4, 2));
            self.hose.set_enabled(false);
            kit::point(self.hose.get(), 0, v2(3.4, -2.4), 4);
            self.mark = Gc::new(k.sprite(root, "task_marker.png", Vector2::ZERO, 5));
            self.hot = pick(4);
            self.next = roll(1.4, 2.4);
            self.aimed = self.flames[self.hot].1 + v2(0.0, 0.4);
            self.heat();
        } else {
            k.sprite(root, "task_steel_panel.png", Vector2::ZERO, 0);
            grow(k.sprite(root, "task_scanner.png", MIDDLE, 1).transform(), 1.2);
            self.mark = Gc::new(k.sprite(root, "task_marker.png", MIDDLE, 3));
            grow(self.mark.transform(), 1.4);
            self.aimed = MIDDLE;
        }
        self.says = Say::new(k.text(root, if self.fire { v2(0.0, 2.15) } else { v2(2.3, 0.2) }, "", 2.1, Color::WHITE, 6));
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.done { return; }
        self.clock += i.dt;
        let reactor = sabotage::system::<ReactorSystemType>(SystemTypes::Reactor);
        if reactor.is_some_and(|r| !r.IsActive()) { self.seat.take(false); self.done = true; return; }
        let on;
        if self.fire {
            self.next -= i.dt;
            if self.next <= 0.0 { self.hot = (self.hot + 1 + pick(3)) % 4; self.next = roll(1.4, 2.4); self.heat(); }
            for (n, (f, _)) in self.flames.iter().enumerate() { grow(f.transform(), BURNS * if n == self.hot { 1.25 + 0.15 * (self.clock * 18.0).sin() } else { 0.7 + 0.08 * (self.clock * 9.0 + n as f32).sin() }); }
            put(self.mark.transform(), i.at);
            kit::point(self.hose.get(), 1, i.at, 4);
            self.hose.set_enabled(i.down);
            self.aimed = self.flames[self.hot].1 + v2(0.0, 0.4);
            on = i.down && i.at.distance(self.aimed) < 0.75;
        } else {
            self.aimed = MIDDLE + v2((self.clock * 0.9).sin(), (self.clock * 1.3 + 1.0).sin() * 1.2);
            put(self.mark.transform(), self.aimed);
            on = i.down && i.at.distance(self.aimed) < 0.55;
            self.mark.set_color(if on { Color::rgb(0.5, 1.0, 0.6) } else { Color::WHITE.alpha(0.9) });
        }
        // slipping off for a moment does not count
        self.grace = if on { 0.3 } else { self.grace - i.dt };
        self.seat.take(self.grace > 0.0);
        if !self.seat.taken { self.says.told(k, if self.fire { "HIT THE FLAMES" } else { "TRACK THE PRINT" }); }
        else { self.says.words(if reactor.is_some_and(|r| r.UserCount() >= 2) { "HOLDING..." } else { "WAITING FOR PARTNER" }); }
    }
    fn progress(&self) -> f32 { if self.seat.taken { 0.5 } else { 0.0 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) { (self.aimed, true) }
}
