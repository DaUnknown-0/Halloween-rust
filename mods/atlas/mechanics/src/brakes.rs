//! A runaway train, and the crises on the maps of the game: one player holds a lever in its zone, another one winds a crank. What it is called and what it
//! looks like says `link::which()`.
use crate::{crank::{Crank, Grace, Tempo}, tools::*};
use atlas_base::prelude::*;
use games::Input;

const COLD: Color = Color::rgb(0.45, 0.75, 0.95);
#[derive(Default)]
struct Station(u8);
impl Station { fn tell(&self, on: bool) { link::input(self.0, on); } }
impl Drop for Station { fn drop(&mut self) { self.tell(false); } }
/// The panel of the sabotage, or that of the train.
pub fn panel(k: &Kit) { k.sprite(k.root.get(), link::which().panel.unwrap_or("task_train_panel.png"), Vector2::ZERO, 0); }
fn strain(bar: &mut Bar) {
    let s = link::now();
    let n = [s.level.round() as i32, s.left.ceil() as i32];
    bar.show(1.0 - s.level / 100.0, n, || format!("{} {}%     {}s", link::which().bar, n[0], n[1]));
}

const STAND: Vector2 = v2(1.5, -0.3);
const GAUGE: Vector2 = v2(-1.6, 0.35);
/// The lever of a crisis lies on a hub and gets shorter when one pulls it.
const HUB: Vector2 = v2(STAND.x, STAND.y - 0.62);
const LONG: f32 = 0.97;
const SHORT: f32 = 0.22;
enum Arm { Own(Gc<Transform>), Rod(Gc<LineRenderer>) }
enum Needle { Own(Gc<Transform>), Drawn(Gc<LineRenderer>) }
#[derive(Default)]
pub struct Lever { station: Station, grace: Grace, ends: (f32, f32), pull: f32, grab: bool, arm: Option<Arm>, needle: Option<Needle>, grip: Gc<Transform>, says: Say, bar: Bar, leave: bool, #[cfg(feature = "play")] clock: f32 }
impl Lever {
    fn grip(&self) -> Vector2 { if matches!(self.arm, Some(Arm::Own(_))) { v2(HUB.x, HUB.y + LONG * (1.0 + (SHORT - 1.0) * self.pull)) } else { v2(STAND.x + 0.25 * (1.0 - self.pull), self.height(self.pull)) } }
    fn height(&self, pull: f32) -> f32 { self.ends.0 + (self.ends.1 - self.ends.0) * pull }
    fn show(&mut self) {
        let p = self.grip();
        match &self.arm { Some(Arm::Own(t)) => t.set_localScale(v3(1.0 + 0.12 * self.pull, 1.0 + (SHORT - 1.0) * self.pull, 1.0)), Some(Arm::Rod(l)) => kit::point(l.get(), 1, p, 7), None => {} }
        if self.grip.alive() { self.grip.set_localPosition(p.xy0().with_z(-0.08)); }
        let over = (link::now().level / 100.0).clamp(0.0, 1.0);
        match &self.needle {
            Some(Needle::Own(t)) => { let (a, b) = link::which().needle; aim(t.get(), 135.0 - 2.7 * (a + (b - a) * over)); }
            Some(Needle::Drawn(l)) => kit::point(l.get(), 1, GAUGE + to(180.0 * (1.0 - over)) * 0.585, 6),
            None => {}
        }
        strain(&mut self.bar);
    }
}
impl Mechanic for Lever {
    fn build(&mut self, k: &Kit) {
        let (root, w) = (k.root.get(), link::which());
        self.station = Station(link::LEVER);
        panel(k);
        k.text(root, v2(0.0, 2.0), w.lever.title, 2.1, Color::WHITE, 6);
        let own = w.picture("lever").zip(w.picture("lever_arm"));
        self.ends = if own.is_some() { (HUB.y + LONG, HUB.y + LONG * SHORT) } else { (1.1, -1.3) };
        let (a, b) = (self.height(link::PULL.0), self.height(link::PULL.1));
        let zone = |x: f32, words: f32, wide: f32, alpha: f32| {
            k.rect(root, v2(STAND.x + x, (a + b) / 2.0), v2(wide, a - b), Color::new(0.43, 0.81, 0.49, alpha), 4);
            k.text(root, v2(STAND.x + words, (a + b) / 2.0), "HOLD", 1.1, Color::rgb(0.6, 1.0, 0.65), 6);
        };
        if let Some((stand, arm)) = own {
            k.sprite(root, &stand, STAND, 1);
            self.arm = Some(Arm::Own(Gc::new(k.sprite_at(root, &arm, 100.0, HUB, 7, v2(0.5, 2.0 / 120.0)).transform())));
            zone(0.95, 1.45, 0.16, 0.85);
        } else {
            k.sprite(root, "task_train_brake.png", STAND, 1);
            zone(0.55, 1.15, 0.18, 0.8);
            let rod = k.line(root, Color::rgb(0.62, 0.5, 0.22), 0.13, 7, 2);
            kit::point(rod, 0, v2(STAND.x, self.ends.1 - 0.4), 7);
            self.arm = Some(Arm::Rod(Gc::new(rod)));
            let grip = k.symbol(root, Vector2::ZERO, 2, 0.5, Color::rgb(0.8, 0.22, 0.18), 8).gameObject();
            k.symbol(grip, Vector2::ZERO, 2, 0.4, Color::rgb(1.0, 0.6, 0.55), 9);
            self.grip = Gc::new(grip.transform());
        }
        self.needle = Some(if let Some((gauge, needle)) = w.picture("gauge").zip(w.picture("needle")) {
            k.sprite(root, &gauge, GAUGE, 2);
            Needle::Own(Gc::new(k.sprite_at(root, &needle, 100.0, GAUGE, 6, v2(0.5, 4.0 / 60.0)).transform()))
        } else {
            k.sprite(root, "task_train_gauge.png", GAUGE, 2);
            let l = k.line(root, Color::rgb(0.2, 0.1, 0.1), 0.06, 6, 2);
            kit::point(l, 0, GAUGE, 6);
            k.symbol(root, GAUGE, 2, 0.16, Color::rgb(0.88, 0.7, 0.3), 7);
            k.text(root, GAUGE - v2(0.0, 1.0), w.lever.gauge, 1.1, Color::rgb(0.8, 0.8, 0.85), 6);
            Needle::Drawn(Gc::new(l))
        });
        self.says = Say::new(k.text(root, v2(-1.6, 1.55), "", 1.7, Color::WHITE, 6));
        self.bar = Bar::new(k, COLD);
        self.show();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if self.leave || !link::now().active { self.station.tell(false); self.leave = true; return; }
        self.grab |= i.pressed && i.at.distance(self.grip()) < 0.6;
        self.grab &= i.down;
        self.pull = if self.grab { towards(self.pull, part(i.at.y, self.ends.0, self.ends.1), i.dt * 3.5) } else { towards(self.pull, 0.0, i.dt * 0.45) };
        let (low, high) = link::PULL;
        let right = (low..=high).contains(&self.pull);
        let on = self.grace.tick(i.dt, right);
        self.station.tell(on);
        self.says.words(link::which().lever.says[if !self.grab && self.pull < 0.05 { 0 } else if self.pull < low { 1 } else if self.pull > high { 2 } else { 3 }]);
        self.says.color(if right { RIGHT } else { NOT_YET });
        self.show();
    }
    fn progress(&self) -> f32 { 1.0 - link::now().level / 100.0 }
    fn done(&self) -> bool { false }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.clock += dt;
        (if self.clock < 0.1 { self.grip() } else { v2(STAND.x + 0.1, self.height((self.clock / 0.8).min(1.0) * (link::PULL.0 + link::PULL.1) / 2.0)) }, true)
    }
}

const WHEEL: Vector2 = v2(0.9, -0.2);
const R: f32 = 1.05;
#[derive(Default)]
pub struct Wheel { station: Station, crank: Crank, grace: Grace, tempo: Tempo, wheel: Gc<Transform>, says: Say, bar: Bar, leave: bool, #[cfg(feature = "play")] clock: f32 }
impl Wheel { fn show(&mut self) { aim(self.wheel.get(), self.crank.angle); self.tempo.show(self.crank.speed); strain(&mut self.bar); } }
impl Mechanic for Wheel {
    fn build(&mut self, k: &Kit) {
        let (root, w) = (k.root.get(), link::which());
        self.station = Station(link::CRANK);
        self.crank = Crank::new(WHEEL, 0.2, R + 0.5, 0.0);
        panel(k);
        k.text(root, v2(0.0, 2.0), w.crank.title, 2.1, Color::WHITE, 6);
        self.wheel = Gc::new(k.sprite(root, w.picture("wheel").as_deref().unwrap_or("task_train_wheel.png"), WHEEL, 3).transform());
        aim(k.symbol(root, WHEEL + v2(0.0, R + 0.35), 0, 0.28, Color::WHITE.alpha(0.55), 3).transform(), -90.0);
        self.tempo = Tempo::new(k, v2(-2.0, 0.6), 0.65, 0.13, 2.2, link::WIND, w.crank.gauge);
        self.says = Say::new(k.text(root, v2(-2.0, 1.5), "", 1.7, Color::WHITE, 6));
        self.bar = Bar::new(k, COLD);
        self.show();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if self.leave || !link::now().active { self.station.tell(false); self.leave = true; return; }
        self.crank.tick(i, false);
        let (speed, (slow, fast)) = (self.crank.speed, link::WIND);
        let right = (slow..=fast).contains(&speed);
        let on = self.grace.tick(i.dt, right);
        self.station.tell(on);
        self.says.words(link::which().crank.says[if speed < 0.05 { 0 } else if speed < slow { 1 } else if speed > fast { 2 } else { 3 }]);
        self.says.color(if right { RIGHT } else { NOT_YET });
        self.show();
    }
    fn progress(&self) -> f32 { 1.0 - link::now().level / 100.0 }
    fn done(&self) -> bool { false }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) { self.clock += dt; (WHEEL + to(90.0 - self.clock * 360.0) * (R * 0.9), self.clock > 0.05) }
}

const HATCH: Vector2 = v2(-0.6, 0.2);
const HANDLE: Vector2 = v2(2.3, -0.6);
const ARM: f32 = 0.7;
/// Smoke in the cars: wind a hatch in the roof open. Only the clockwise way counts.
#[derive(Default)]
pub struct Hatch { turn: kit::Rotary, turned: f32, angle: f32, shut: Gc<SpriteRenderer>, open: Gc<SpriteRenderer>, arm: Gc<LineRenderer>, knob: Gc<Transform>, says: Say, bar: Bar, then: Option<Box<dyn Fn()>>, /** seconds since it is open */ opened: Option<f32>, leave: bool, done: bool, #[cfg(feature = "play")] clock: f32 }
impl Hatch {
    fn show(&mut self) {
        let p = HANDLE + to(self.angle) * ARM;
        kit::point(self.arm.get(), 1, p, 6);
        self.knob.set_localPosition(p.xy0().with_z(-0.08));
        let n = [(self.progress() * 100.0).round() as i32, link::SMOKE.now().left.ceil() as i32];
        self.bar.show(self.progress(), n, || format!("HATCH {}%     SMOKE {}s", n[0], n[1]));
    }
}
impl Mechanic for Hatch {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.then = link::hatch();
        self.turn = kit::Rotary::new(HANDLE, 0.15, ARM + 0.5);
        self.angle = 90.0;
        panel(k);
        k.text(root, v2(0.0, 2.0), "OPEN THE ROOF HATCH", 2.1, Color::WHITE, 6);
        self.shut = Gc::new(k.sprite(root, "task_train_hatch.png", HATCH, 2));
        self.open = Gc::new(k.sprite(root, "task_train_hatch_open.png", HATCH, 2));
        self.open.set_enabled(false);
        k.symbol(root, HANDLE, 2, 0.5, Color::rgb(0.2, 0.2, 0.23), 5);
        self.arm = Gc::new(k.line(root, Color::rgb(0.72, 0.56, 0.24), 0.12, 6, 2));
        kit::point(self.arm.get(), 0, HANDLE, 6);
        self.knob = Gc::new(k.symbol(root, Vector2::ZERO, 2, 0.4, Color::rgb(0.8, 0.22, 0.18), 7).transform());
        aim(k.symbol(root, HANDLE + v2(0.0, ARM + 0.3), 0, 0.26, Color::WHITE.alpha(0.55), 5).transform(), -90.0);
        self.says = Say::new(k.text(root, v2(2.3, 1.2), "WIND CLOCKWISE", 1.6, Color::rgb(1.0, 0.85, 0.45), 6));
        self.bar = Bar::new(k, Color::rgb(0.95, 0.75, 0.35));
        self.show();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if self.leave || self.done { return; }
        if let Some(t) = &mut self.opened { *t += i.dt; self.leave = *t >= 0.8; return self.show(); }
        if !link::SMOKE.now().active { self.leave = true; return; }
        self.turn.tick(i);
        let by = -self.turn.delta.min(0.0);
        self.turned += by;
        self.angle = (self.angle - by) % 360.0;
        self.says.words(if self.turn.held { "KEEP WINDING" } else { "WIND CLOCKWISE" });
        if self.turned >= link::HATCH * 360.0 {
            self.shut.set_enabled(false);
            self.open.set_enabled(true);
            self.says.words("OPEN");
            self.says.color(RIGHT);
            // whoever opened the window only with `games::open` hears of it there
            if let Some(f) = self.then.take() { f(); self.opened = Some(0.0); } else { self.done = true; }
        }
        self.show();
    }
    fn progress(&self) -> f32 { (self.turned / (link::HATCH * 360.0)).min(1.0) }
    fn done(&self) -> bool { self.done }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) { self.clock += dt; (HANDLE + to(90.0 - self.clock * 504.0) * ARM, self.clock > 0.05) }
}
