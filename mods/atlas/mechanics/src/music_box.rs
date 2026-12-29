//! Rex: wind the music box in time. His roar knocks the crank back.
use crate::{crank::{Crank, Grace, Tempo}, tools::*};
use atlas_base::prelude::*;
use games::Input;

const MIDDLE: Vector2 = v2(1.85, -0.55);
const ARM: f32 = 0.95;
const BOX: Vector2 = v2(-0.95, -0.55);
/// Pins around the drum, on each of the 18 rows.
const PINS: usize = 3;
struct Pin { of: Gc<SpriteRenderer>, shown: bool }
/// Where a pin stands on the drum: 0 and 1 are its rims.
fn drum(n: usize, angle: f32) -> f32 { ((n % PINS) as f32 / PINS as f32 - angle / 360.0 + (n / PINS) as f32 * 0.137).rem_euclid(1.0) }
/// What both games of the rex show at the bottom.
pub fn sleep(bar: &mut Bar) { let r = rex::now(); let n = [r.sleep.floor() as i32, r.left.ceil() as i32]; bar.show(r.sleep / 100.0, n, || format!("REX ASLEEP {}%     {}s", n[0], n[1])); }
pub const SLEEP: Color = Color::rgb(0.45, 0.75, 0.95);
/// Tells the sabotage what the hand does. False when the window goes.
#[derive(Default)]
pub struct Station(u8);
impl Station { pub fn new(n: u8) -> Self { Station(n) } pub fn tell(&self, on: bool) { rex::input(self.0, on); } }
impl Drop for Station { fn drop(&mut self) { self.tell(false); } }

#[derive(Default)]
pub struct MusicBox { station: Station, crank: Crank, grace: Grace, tempo: Tempo, stun: f32, roars: i32, note: f32, arm: Gc<LineRenderer>, knob: Gc<Transform>, pins: Vec<Pin>, sparks: Vec<(Gc<SpriteRenderer>, Vector2, Color, f32)>, says: Say, bar: Bar, leave: bool, #[cfg(feature = "play")] clock: f32 }
impl MusicBox {
    fn show(&mut self) {
        let p = MIDDLE + to(self.crank.angle) * ARM;
        kit::point(self.arm.get(), 1, p, 6);
        self.knob.set_localPosition(p.xy0().with_z(-0.08));
        for (n, pin) in self.pins.iter_mut().enumerate() {
            let y = drum(n, self.crank.angle);
            let shown = (0.08..=0.92).contains(&y);
            if core::mem::replace(&mut pin.shown, shown) != shown { pin.of.set_enabled(shown); }
            if shown { pin.of.transform().set_localPosition(v3(BOX.x - 1.3 + (n / PINS) as f32 * 0.153, BOX.y - 0.2 + (y - 0.5) * 0.44, -0.05)); }
        }
        self.tempo.show(self.crank.speed);
        sleep(&mut self.bar);
    }
}
impl Mechanic for MusicBox {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.station = Station::new(rex::MUSIC);
        self.roars = rex::now().roars;
        self.crank = Crank::new(MIDDLE, 0.15, 1.5, 90.0);
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        k.text(root, v2(0.9, 1.95), "WIND THE MUSIC BOX", 2.1, Color::WHITE, 6);
        let part = |x: f32, y: f32, w: f32, h: f32, c: Color, order: i32| { k.rect(root, BOX + v2(x, y), v2(w, h), c, order); };
        part(0.0, 0.0, 3.7, 2.0, Color::rgb(0.07, 0.05, 0.04), 1);
        part(0.0, 0.0, 3.55, 1.85, Color::rgb(0.45, 0.27, 0.15), 2);
        part(0.0, 0.05, 3.0, 1.25, Color::rgb(0.1, 0.07, 0.05), 3);
        part(0.0, 0.5, 2.8, 0.09, Color::rgb(0.72, 0.76, 0.8), 5);
        for i in 0..18 { let s = (i % 4) as f32; part(-1.3 + i as f32 * 0.153, 0.36 - s * 0.015, 0.07, 0.25 - s * 0.03, Color::rgb(0.8, 0.84, 0.88), 5); }
        part(0.0, -0.2, 2.85, 0.6, Color::rgb(0.35, 0.26, 0.08), 3);
        part(0.0, -0.2, 2.75, 0.5, Color::rgb(0.86, 0.67, 0.3), 4);
        self.pins = (0..18 * PINS).map(|_| Pin { of: Gc::new(k.symbol(root, Vector2::ZERO, 2, 0.07, Color::rgb(0.35, 0.25, 0.05), 5)), shown: true }).collect();
        let edge = BOX.x + 1.78;
        k.rect(root, v2((edge + MIDDLE.x) / 2.0, MIDDLE.y), v2(MIDDLE.x - edge, 0.14), Color::rgb(0.62, 0.5, 0.22), 3);
        arc(k, MIDDLE, ARM, 0.0, 360.0, Color::WHITE.alpha(0.18), 0.03, 3);
        aim(k.symbol(root, MIDDLE + v2(0.0, ARM + 0.28), 0, 0.28, Color::WHITE.alpha(0.55), 3).transform(), -90.0);
        self.arm = Gc::new(k.line(root, Color::rgb(0.85, 0.68, 0.32), 0.16, 6, 2));
        kit::point(self.arm.get(), 0, MIDDLE, 6);
        k.symbol(root, MIDDLE, 2, 0.34, Color::rgb(0.72, 0.56, 0.24), 7);
        let knob = k.symbol(root, Vector2::ZERO, 2, 0.5, Color::rgb(0.95, 0.78, 0.38), 8).gameObject();
        k.symbol(knob, Vector2::ZERO, 2, 0.4, Color::rgb(1.0, 0.93, 0.7), 9);
        self.knob = Gc::new(knob.transform());
        self.tempo = Tempo::new(k, v2(-0.95, 0.95), 0.7, 0.14, 2.0, rex::CRANK, "TEMPO");
        self.says = Say::new(k.text(root, v2(1.85, 1.25), "", 1.8, Color::WHITE, 6));
        self.bar = Bar::new(k, SLEEP);
        self.show();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let r = rex::now();
        if self.leave || !r.awake { self.station.tell(false); self.leave = true; return; }
        if core::mem::replace(&mut self.roars, r.roars) != r.roars { self.crank.speed = -0.45; self.crank.angle += 70.0; self.stun = 0.35; }
        self.stun = (self.stun - i.dt).max(0.0);
        self.crank.tick(i, self.stun > 0.0);
        let (speed, (slow, fast)) = (self.crank.speed, rex::CRANK);
        let right = (slow..=fast).contains(&speed);
        let on = self.grace.tick(i.dt, right);
        self.station.tell(on);
        if speed > 0.05 {
            self.note += speed * i.dt * 3.0;
            while self.note >= 1.0 {
                self.note -= 1.0;
                rex::note(0.55, if speed > fast { 1.0 + (speed - fast) * 0.35 } else if speed < slow { 1.0 - (slow - speed) * 0.12 } else { 1.0 });
                let (p, c) = (BOX + v2(roll(-1.2, 1.2), 0.55), if right { Color::rgb(1.0, 0.85, 0.45) } else { Color::rgb(0.7, 0.72, 0.78) });
                self.sparks.push((Gc::new(k.symbol(k.root.get(), p, 2, 0.12, c, 9)), p, c, 1.0));
            }
        }
        self.sparks.retain_mut(|(r, p, c, life)| {
            *life -= i.dt * 0.9;
            if *life <= 0.0 { UObject::Destroy(r.gameObject()); return false; }
            *p = *p + v2((*life * 9.0).sin() * 0.24, 0.8) * i.dt;
            put(r.transform(), *p);
            r.set_color(c.alpha(*life));
            true
        });
        self.says.words(if self.stun > 0.0 { "THE REX SHAKES IT!" } else if speed < 0.05 { "KEEP WINDING" } else if speed < slow { "FASTER" } else if speed > fast { "TOO FAST" } else { "IN TIME" });
        self.says.color(if right { RIGHT } else if self.stun > 0.0 { Color::rgb(1.0, 0.55, 0.5) } else { NOT_YET });
        self.show();
    }
    fn progress(&self) -> f32 { rex::now().sleep / 100.0 }
    fn done(&self) -> bool { false }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) { self.clock += dt; (MIDDLE + to(90.0 - self.clock * 378.0) * ARM, self.clock > 0.05) }
}
#[test]
fn pins_run_with_the_crank() { for n in [0, 7, 53] { let (a, b) = (drum(n, 90.0), drum(n, 80.0)); assert!((0.0..1.0).contains(&a) && ((b - a).rem_euclid(1.0) - 10.0 / 360.0).abs() < 1e-5); } }
