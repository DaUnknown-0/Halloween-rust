//! A crank that keeps its swing, and the gauge that shows how fast it turns.
use crate::tools::*;
use atlas_base::{kit::Rotary, prelude::*};
use games::Input;

/// `speed` in turns a second, clockwise. The clockwise way counts down the angle.
#[derive(Default)]
pub struct Crank { turn: Rotary, pub angle: f32, pub speed: f32 }
impl Crank {
    pub fn new(middle: Vector2, inner: f32, outer: f32, angle: f32) -> Self { Crank { turn: Rotary::new(middle, inner, outer), angle, speed: 0.0 } }
    /// `free`: the hand cannot hold it.
    pub fn tick(&mut self, i: Input, free: bool) {
        self.turn.tick(i);
        if self.turn.held && !free {
            self.angle += self.turn.delta;
            self.speed += (-self.turn.delta / 360.0 / i.dt.max(0.001) - self.speed) * (1.0 - (-i.dt / 0.28).exp());
        } else {
            self.speed *= (-1.6 * i.dt).exp();
            self.angle -= self.speed * 360.0 * i.dt;
        }
        self.angle %= 360.0;
    }
}
#[derive(Default)]
pub struct Tempo { needle: Gc<LineRenderer>, middle: Vector2, r: f32, max: f32, shown: f32 }
impl Tempo {
    pub fn new(k: &Kit, middle: Vector2, r: f32, width: f32, max: f32, zone: (f32, f32), label: &str) -> Tempo {
        let part = |a: f32, b: f32, color: Color| arc(k, middle, r, 180.0 - a / max * 180.0, (a - b) / max * 180.0, color, width, 4);
        part(0.0, zone.0, Color::rgb(0.35, 0.38, 0.45));
        part(zone.0, zone.1, Color::rgb(0.43, 0.81, 0.49));
        part(zone.1, max, Color::rgb(0.9, 0.3, 0.25));
        let root = k.root.get();
        let needle = k.line(root, Color::rgb(0.96, 0.94, 0.89), 0.06, 6, 2);
        kit::point(needle, 0, middle, 6);
        k.symbol(root, middle, 2, 0.16, Color::rgb(0.88, 0.7, 0.3), 7);
        k.text(root, middle - v2(0.0, 0.2), label, 1.1, Color::rgb(0.8, 0.8, 0.85), 6);
        let mut t = Tempo { needle: Gc::new(needle), middle, r, max, shown: -1.0 };
        t.show(0.0);
        t
    }
    pub fn show(&mut self, speed: f32) {
        let s = speed.clamp(0.0, self.max);
        if core::mem::replace(&mut self.shown, s) != s { kit::point(self.needle.get(), 1, self.middle + to(180.0 - s / self.max * 180.0) * (self.r - 0.05), 6); }
    }
}
/// A quarter second beside it still counts.
#[derive(Default)]
pub struct Grace(f32);
impl Grace { pub fn tick(&mut self, dt: f32, right: bool) -> bool { self.0 = if right { 0.25 } else { self.0 - dt }; self.0 > 0.0 } }
#[test]
fn swinging() {
    let mut c = Crank::new(Vector2::ZERO, 0.1, 2.0, 90.0);
    let at = |c: &mut Crank, n: i32, down: bool| c.tick(Input { dt: 0.01, at: to(90.0 - n as f32 * 3.6), down, pressed: n == 0 }, false);
    for n in 0..200 { at(&mut c, n, true); }
    assert!((c.speed - 1.0).abs() < 0.01, "{}", c.speed);
    let a = c.angle;
    for n in 200..220 { at(&mut c, n, false); }
    assert!((0.7..0.75).contains(&c.speed) && kit::turn(c.angle, a) > 50.0);
    let mut g = Grace::default();
    assert!(g.tick(0.1, true) && g.tick(0.2, false) && !g.tick(0.1, false));
}
