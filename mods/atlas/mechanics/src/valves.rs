//! Forest Station: open five valves in the order of their numbers. Whoever turns a later one first lets off steam and starts again.
use crate::tools::*;
use atlas_base::{kit::Rotary, prelude::*};
use games::Input;

/// Degrees until a valve is open.
const NEED: f32 = 200.0;
/// So far a wrong one may be turned.
const SLACK: f32 = 40.0;
struct Valve { at: Vector2, number: usize, of: Gc<SpriteRenderer>, turn: Rotary, turned: f32, rest: f32 }
#[derive(Default)]
pub struct Valves { l: Vec<Valve>, steam: Gc<SpriteRenderer>, cloud: f32, next: usize, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for Valves {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_pipes.png", Vector2::ZERO, 1);
        let mut n = [0, 1, 2, 3, 4];
        shuffle(&mut n, &mut pick);
        self.l = n.iter().enumerate().map(|(i, n)| {
            let at = v2((130 + i as i32 * 120 - 360) as f32, (260 - if i % 2 == 0 { 150 } else { 330 }) as f32) / 100.0;
            let of = k.sprite(root, "task_valve.png", at, 2);
            grow(of.transform(), 0.85);
            k.rect(root, at + v2(0.0, 0.95), v2(0.5, 0.42), Color::rgb(0.95, 0.92, 0.8), 3);
            k.text(root, at + v2(0.0, 0.93), &(n + 1).to_string(), 2.6, Color::BLACK, 4);
            Valve { at, number: *n, of: Gc::new(of), turn: Rotary::new(at, 0.15, 0.8), turned: 0.0, rest: 0.0 }
        }).collect();
        let steam = k.sprite(root, "task_steam.png", Vector2::ZERO, 6);
        steam.set_color(Color::WHITE.alpha(0.0));
        self.steam = Gc::new(steam);
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if self.cloud > 0.0 { self.cloud = (self.cloud - i.dt * 1.5).max(0.0); self.steam.set_color(Color::WHITE.alpha(self.cloud)); }
        let mut burst = None;
        for v in &mut self.l {
            v.turn.tick(i);
            v.rest += i.dt;
            // a wrong one that is left alone turns back
            if v.number > self.next && v.rest > 1.0 && v.turned > 0.0 { v.turned = (v.turned - i.dt * SLACK).max(0.0); }
            if v.turn.delta == 0.0 || v.number < self.next { continue; }
            v.rest = 0.0;
            v.turned += v.turn.delta.abs();
            if v.number > self.next { if v.turned > SLACK { burst = Some(v.at); } continue; }
            aim(v.of.transform(), v.turned);
            if v.turned >= NEED { self.next += 1; v.of.set_color(Color::rgb(0.6, 1.0, 0.6)); }
        }
        let Some(p) = burst else { return };
        (self.next, self.cloud) = (0, 1.0);
        for v in &mut self.l { v.turned = 0.0; aim(v.of.transform(), 0.0); v.of.set_color(Color::WHITE); }
        put(self.steam.transform(), p + v2(0.0, 0.6));
        self.steam.set_color(Color::WHITE);
    }
    fn progress(&self) -> f32 { self.next as f32 / 5.0 }
    fn done(&self) -> bool { self.next == 5 }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for n in self.next..5 { if let Some(v) = self.l.iter().find(|v| v.number == n) { self.script.arc(v.at, 0.5, -60.0, NEED + 20.0, 0.55); } } }
        self.script.next(dt)
    }
}
