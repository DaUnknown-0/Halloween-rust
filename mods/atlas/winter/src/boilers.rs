//! Three boilers under pressure: turn the wheels until all three needles stand in the green, and hold them there.
use crate::shapes::*;
use atlas_base::{kit::Rotary, prelude::*};
use atlas_mechanics::tools::*;
use games::Input;

const N: usize = 3;
const GREEN: [f32; 2] = [0.3, 0.62];
const HOLD: f32 = 2.0;
const BAR: f32 = -0.2;
const FACE: f32 = 0.5;
const TURN: &str = "TURN THE WHEELS: ALL THREE IN THE GREEN";
fn gauge(i: usize) -> Vector2 { v2((i as f32 - 1.0) * 2.1, 0.82) }
fn wheel(i: usize) -> Vector2 { v2((i as f32 - 1.0) * 2.1, -1.05) }
/// Where the needle points.
fn hand(pressure: f32) -> f32 { 225.0 - 270.0 * pressure }
fn green(pressure: f32) -> bool { (GREEN[0]..=GREEN[1]).contains(&pressure) }
struct Boiler { pressure: f32, rises: f32, hiss: f32, turn: Rotary, turned: f32, needle: Gc<Transform>, wheel: Gc<Transform>, lamp: Paint, steam: Gc<SpriteRenderer>, steams: bool }
#[derive(Default)]
pub struct Boilers { l: Vec<Boiler>, held: f32, shown: f32, bar: Gc<Transform>, clock: f32, says: Say, done: bool, #[cfg(feature = "play")] hand: Option<(usize, f32, bool)> }
impl Boilers {
    fn show(&mut self) {
        let t = self.clock;
        for (i, b) in self.l.iter_mut().enumerate() {
            aim(b.needle.get(), hand(b.pressure) - 90.0 + if b.pressure >= 1.0 { (t * 60.0 + i as f32).sin() * 3.0 } else { 0.0 });
            b.lamp.set(match b.pressure { p if green(p) => if self.held > 0.0 && (t * 4.0).fract() < 0.5 { Color::rgb(0.7, 1.0, 0.7) } else { Color::rgb(0.4, 1.0, 0.45) }, p if p > GREEN[1] => Color::rgb(0.9, 0.35, 0.2), _ => Color::rgb(0.3, 0.45, 0.7) });
            let steams = b.hiss > 0.0;
            if core::mem::replace(&mut b.steams, steams) != steams { b.steam.gameObject().SetActive(steams); }
            if steams { let k = (t * 2.0 + i as f32 * 0.3).fract(); grow(b.steam.transform(), 0.7 + 0.5 * k); b.steam.set_color(Color::WHITE.alpha(0.9 * (1.0 - k))); }
        }
        let w = (3.2 * self.held / HOLD).clamp(0.01, 3.2);
        if core::mem::replace(&mut self.shown, w) != w { stretch(self.bar.get(), w / 0.16, 0.07 / 0.16); put(self.bar.get(), v2(-1.6 + w / 2.0, BAR)); }
    }
}
impl Mechanic for Boilers {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_boilers_pipes.png", v2(0.0, -0.05), 1);
        let mut rates = [0.045, 0.07, 0.095];
        shuffle(&mut rates, &mut pick);
        self.l = (0..N).map(|i| {
            let g = gauge(i);
            let zone = |a: f32, b: f32, r: f32, c: Color, w: f32, order: i32| { arc(k, g, r, hand(a), hand(b) - hand(a), c, w, order); };
            k.sprite(root, "task_boilers_gauge.png", g, 3);
            zone(0.0, 1.0, FACE, Color::new(0.25, 0.22, 0.2, 0.7), 0.03, 4);
            zone(GREEN[0], GREEN[1], FACE - 0.04, Color::rgb(0.3, 0.75, 0.35), 0.11, 5);
            zone(0.85, 1.0, FACE - 0.04, Color::rgb(0.85, 0.22, 0.18), 0.11, 5);
            for n in 0..=10 {
                let (d, long) = (to(hand(n as f32 / 10.0)), n % 5 == 0);
                let l = k.line(root, Color::rgb(0.2, 0.18, 0.16), if long { 0.035 } else { 0.02 }, 6, 2);
                kit::point(l, 0, g + d * (FACE + 0.02), 6);
                kit::point(l, 1, g + d * (FACE - if long { 0.16 } else { 0.1 }), 6);
            }
            let needle = k.group(root, "needle", g);
            kit::set_order(needle.transform(), 7);
            k.rect(needle, v2(0.0, 0.2), v2(0.05, 0.46), Color::rgb(0.6, 0.12, 0.1), 7);
            disc(k, root, g, 0.14, Color::rgb(0.25, 0.22, 0.2), 8);
            let steam = k.sprite(root, "task_boilers_steam.png", g + v2(0.45, 0.7), 9);
            hide(steam);
            let lamp = Paint::new(disc(k, root, g + v2(0.8, -0.6), 0.2, Color::rgb(0.25, 0.2, 0.18), 6));
            let w = k.sprite(root, "task_boilers_wheel.png", wheel(i), 5);
            Boiler { pressure: roll(0.72, 0.93), rises: rates[i] + roll(-0.008, 0.008), hiss: 0.0, turn: Rotary::new(wheel(i), 0.0, 0.75), turned: 0.0, needle: Gc::new(needle.transform()), wheel: Gc::new(w.transform()), lamp, steam: Gc::new(steam), steams: false }
        }).collect();
        k.rect(root, v2(0.0, BAR), v2(3.2, 0.1), Color::new(0.08, 0.07, 0.06, 0.8), 6);
        self.bar = Gc::new(k.rect(root, v2(-1.6, BAR), v2(0.01, 0.07), Color::rgb(0.45, 1.0, 0.5), 7).transform());
        self.says = head(k, TURN);
        self.show();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        if self.done { return self.show(); }
        for b in &mut self.l {
            b.turn.tick(i);
            if !b.turn.held { b.pressure = (b.pressure + b.rises * i.dt).min(1.0); } else if b.turn.delta != 0.0 {
                // half a turn takes off a quarter, whichever way
                b.pressure = (b.pressure - b.turn.delta.abs() / 360.0 * 0.55).max(0.0);
                b.turned += b.turn.delta;
                aim(b.wheel.get(), b.turned);
            }
            b.hiss = if b.pressure >= 1.0 { 1.0 } else { (b.hiss - i.dt).max(0.0) };
        }
        let all = self.l.iter().all(|b| green(b.pressure));
        self.held = if all { (self.held + i.dt).min(HOLD) } else { (self.held - i.dt * 3.0).max(0.0) };
        self.says.told(k, if all { "HOLD IT THERE" } else { TURN });
        if self.held >= HOLD { self.done = true; POP.play(0.6); self.says.told(k, "PRESSURE RELEASED"); }
        self.show();
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else { self.l.iter().filter(|b| green(b.pressure)).count() as f32 / N as f32 * 0.45 + self.held / HOLD * 0.55 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if let Some((n, a, near)) = &mut self.hand {
            let (low, press) = (self.l[*n].pressure <= GREEN[0] + 0.025, !core::mem::replace(near, false));
            if press && !low { *a += 9.5 * dt; }
            let p = (wheel(*n) + to(a.to_degrees()) * 0.5, press && !low);
            if low { self.hand = None; }
            return p;
        }
        let worst = (0..N).filter(|i| self.l[*i].pressure > GREEN[1] - 0.12).max_by(|a, b| self.l[*a].pressure.total_cmp(&self.l[*b].pressure));
        self.hand = worst.filter(|_| !self.done).map(|n| (n, 0.0, true));
        (worst.map_or(Vector2::ZERO, |n| wheel(n) + v2(0.5, 0.0)), false)
    }
}
#[test]
fn the_slowest_boiler_waits_for_the_others() {
    // one turns a wheel once a second, the slowest boiler first: all three stay in the green long enough
    let mut p = [0.93_f32; N];
    let rises = [0.053, 0.078, 0.103];
    let mut t = 0.0;
    for i in 0..N { while p[i] > GREEN[0] { t += 0.01; for n in 0..N { p[n] = if n == i { p[n] - 0.0055 } else { (p[n] + rises[n] * 0.01).min(1.0) }; } } }
    assert!(t < 5.0 && p.iter().all(|p| *p < GREEN[1]) && (0..N).all(|n| p[n] + rises[n] * HOLD < GREEN[1]), "{t} {p:?}");
}
