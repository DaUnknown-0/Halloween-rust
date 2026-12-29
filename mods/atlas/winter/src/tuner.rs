//! The radio of Hollowmere in winter: knock the ice off the antenna, then find the voice with the big knob and smooth it out with the small one.
use crate::shapes::*;
use atlas_base::{kit::Rotary, prelude::*};
use atlas_mechanics::tools::*;
use games::Input;

const ICE: [Vector2; 3] = [v2(-2.3, 1.2), v2(-2.05, 0.2), v2(-2.55, -0.8)];
const RADIO: Vector2 = v2(0.85, -0.15);
const SCREEN: Vector2 = v2(0.85, 0.32);
const WIDE: Vector2 = v2(2.9, 1.15);
const BAND: Vector2 = v2(0.85, -0.52);
const LONG: f32 = 2.8;
const COARSE: Vector2 = v2(0.05, -1.27);
const FINE: Vector2 = v2(1.75, -1.27);
/// So near counts.
const NEAR: [f32; 2] = [0.035, 0.07];
const POINTS: usize = 56;
struct Chunk { of: Gc<SpriteRenderer>, hits: u32, shake: f32 }
#[derive(Default)]
pub struct Tuner {
    live: bool, ice: bool, chunks: Vec<Chunk>, dim: f32, radio: Vec<Gc<SpriteRenderer>>, turns: [Rotary; 2], at: [f32; 2], goal: [f32; 2], marker: Gc<Transform>, wave: Curve, shade: Option<Color>, held: f32, warned: f32, clock: f32,
    bits: Bits, says: Say, done: bool, leave: bool, #[cfg(feature = "play")] script: kit::Script,
}
impl Tuner {
    fn broken(&self) -> usize { self.chunks.iter().filter(|c| c.hits >= 2).count() }
    fn tuning(&self) -> bool { self.broken() == self.chunks.len() }
    fn off(&self, n: usize) -> f32 { (self.at[n] - self.goal[n]).abs() }
    fn voice(&self) -> f32 { (1.0 - self.off(0) / 0.15).max(0.0) }
    fn fine(&self) -> f32 { (1.0 - self.off(1) / 0.6).max(0.0) }
    fn paint(&self) { let v = 1.0 - self.dim; for r in &self.radio { r.set_color(Color::rgb(v, v, v * 1.05)); } }
    fn hit(&mut self, k: &Kit, n: usize) {
        let c = &mut self.chunks[n];
        (c.hits, c.shake) = (c.hits + 1, 0.2);
        let color = k.tint("#bits", Color::rgb(0.8, 0.93, 1.0));
        for _ in 0..if c.hits == 1 { 3 } else { 9 } { self.bits.add(spark(k, ICE[n], 0.07, color, 8), ICE[n], 8, color, v2(roll(-1.6, 1.6), roll(0.4, 2.2)), 0.6, roll(-300.0, 300.0)); }
        if c.hits == 1 { c.of.set_color(k.tint("#crack", Color::new(0.85, 0.95, 1.0, 0.8))); grow(c.of.transform(), 0.85); } else { hide(c.of.get()); }
    }
    fn show(&mut self) {
        let (t, tuning) = (self.clock, self.tuning());
        let voice = if tuning { self.voice() } else { 0.0 };
        let noise = match () { _ if self.done => 0.0, _ if tuning => (1.0 - voice * 0.6 - voice * self.fine() * 0.4).clamp(0.0, 1.0), _ => 0.25 };
        let high = if self.done { 0.32 } else { 0.3 * voice };
        self.wave.draw(5, |s| {
            let x = -WIDE.x / 2.0 + 0.1 + (WIDE.x - 0.2) * s;
            let mut y = high * (x * 5.0 + t * 7.0).sin() * (0.65 + 0.35 * (x * 1.3 + t * 2.1).sin());
            if noise > 0.0 { y += noise * 0.42 * hiss(x * 7.0 + 30.0, t * 13.0); }
            if noise > 0.3 { y += noise * 0.12 * roll(-1.0, 1.0); }
            SCREEN + v2(x, y.clamp(0.07 - WIDE.y / 2.0, WIDE.y / 2.0 - 0.07))
        });
        let c = if tuning { Color::lerp(Color::rgb(0.55, 0.85, 0.6), Color::rgb(0.65, 1.0, 0.7), voice) } else { Color::new(0.4, 0.55, 0.45, 0.6) };
        if self.shade.replace(c) != Some(c) { self.wave.of.SetColors(c, c); }
    }
}
/// Soft noise from -1 to 1, moving with the time.
fn hiss(x: f32, t: f32) -> f32 {
    let dot = |x: i32, t: i32| { let n = (x.wrapping_mul(374_761_393) ^ t.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177); ((n ^ n >> 16) & 0xFFFF) as f32 / 32767.5 - 1.0 };
    let (xi, ti) = (x.floor() as i32, t.floor() as i32);
    let (u, v) = (smooth(x - x.floor()), smooth(t - t.floor()));
    lerp(lerp(dot(xi, ti), dot(xi + 1, ti), u), lerp(dot(xi, ti + 1), dot(xi + 1, ti + 1), u), v) * 0.7
}
impl Mechanic for Tuner {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let comms = || sabotage::system::<HudOverrideSystemType>(SystemTypes::Comms);
        self.live = k.console.is_some() && comms().is_some();
        // Glacier keeps its antenna free of ice
        self.ice = k.t("ICE") != "OFF";
        let mut luck = Luck::of_round(4242);
        self.goal = [luck.range(0.15, 0.85), if luck.unit() < 0.5 { -1.0 } else { 1.0 } * luck.range(0.35, 0.8)];
        self.at[0] = loop { let v = roll(0.05, 0.95); if (v - self.goal[0]).abs() >= 0.3 { break v; } };
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_tuner_antenna.png", v2(-2.35, -0.05), 1);
        if self.ice { self.chunks = ICE.iter().enumerate().map(|(i, p)| { let r = k.sprite(root, "task_tuner_ice.png", *p, 3); aim(r.transform(), i as f32 * 37.0); Chunk { of: Gc::new(r), hits: 0, shake: 0.0 } }).collect(); }
        let radio = k.sprite(root, "task_tuner_radio.png", RADIO, 1);
        pill(k, root, RADIO + v2(-0.015, 0.425), v2(3.0, 1.27), Color::rgb(0.06, 0.14, 0.1), 3, 0.4);
        self.wave = Curve::new(k.line(root, Color::rgb(0.55, 1.0, 0.6), 0.045, 5, POINTS as i32), POINTS);
        k.rect(root, BAND, v2(LONG + 0.1, 0.12), Color::rgb(0.12, 0.09, 0.07), 3);
        for i in 0..=10 { k.rect(root, BAND + v2(LONG * (i as f32 / 10.0 - 0.5), 0.11), v2(0.03, if i % 5 == 0 { 0.16 } else { 0.09 }), Color::new(0.95, 0.88, 0.7, 0.85), 4); }
        self.marker = Gc::new(k.rect(root, BAND + v2(LONG * (self.at[0] - 0.5), 0.0), v2(0.06, 0.3), Color::rgb(1.0, 0.35, 0.2), 5).transform());
        let (a, b) = (k.sprite(root, "task_tuner_knob.png", COARSE, 4), k.sprite(root, "task_tuner_knob.png", FINE, 4));
        aim(a.transform(), self.at[0] * -720.0);
        grow(b.transform(), 0.68);
        self.radio = [radio, a, b].into_iter().map(Gc::new).collect();
        k.text(root, COARSE - v2(0.85, 0.0), "COARSE", 1.4, Color::WHITE, 6);
        k.text(root, FINE + v2(0.75, 0.0), "FINE", 1.4, Color::WHITE, 6);
        self.dim = if self.ice { 0.5 } else { 0.0 };
        self.paint();
        self.turns = [Rotary::new(COARSE, 0.12, 0.62), Rotary::new(FINE, 0.08, 0.48)];
        self.says = words(k, 2.12, 2.2, if self.ice { "KNOCK THE ICE OFF" } else { "FIND THE VOICE" });
        self.show();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt, 7.0);
        for (c, p) in self.chunks.iter_mut().zip(ICE).filter(|c| c.0.shake > 0.0) {
            c.shake = (c.shake - i.dt).max(0.0);
            put(c.of.transform(), p + v2((self.clock * 70.0).sin() * 0.05 * c.shake / 0.2, 0.0));
        }
        self.leave |= !self.done && self.live && sabotage::system::<HudOverrideSystemType>(SystemTypes::Comms).is_some_and(|s| !s.IsActive());
        if self.done || self.leave {
            if self.dim > 0.0 { self.dim = 0.0; self.paint(); }
            return self.show();
        }
        if !self.tuning() {
            self.warned -= i.dt;
            if i.pressed {
                if let Some(n) = (0..self.chunks.len()).find(|n| self.chunks[*n].hits < 2 && i.at.distance(ICE[*n]) < 0.42) { self.hit(k, n); }
                if i.at.distance(COARSE) < 0.65 || i.at.distance(FINE) < 0.5 { self.warned = 1.2; }
            }
            self.says.told(k, if self.warned > 0.0 { "FREE THE ANTENNA FIRST" } else { "KNOCK THE ICE OFF" });
            return self.show();
        }
        if self.dim > 0.0 { self.dim = towards(self.dim, 0.0, i.dt * 2.0); self.paint(); }
        for (n, (whole, low)) in [(720.0, 0.0), (360.0, -1.0)].into_iter().enumerate() {
            self.turns[n].tick(i);
            if self.turns[n].delta == 0.0 { continue; }
            self.at[n] = (self.at[n] - self.turns[n].delta / whole).clamp(low, 1.0);
            aim(self.radio[n + 1].transform(), self.at[n] * -whole);
            if n == 0 { put(self.marker.get(), BAND + v2(LONG * (self.at[0] - 0.5), 0.0)); }
        }
        self.show();
        let found = self.off(0) < NEAR[0];
        let clear = found && self.off(1) < NEAR[1];
        self.held = if clear { self.held + i.dt } else { 0.0 };
        self.says.told(k, if clear { "CLEAR!" } else if found { "NOW SMOOTH IT OUT" } else { "FIND THE VOICE" });
        if self.held < 0.6 { return; }
        if self.live { sabotage::update(SystemTypes::Comms, 0); }
        self.done = true;
        self.says.told(k, "WE HEAR YOU");
    }
    fn progress(&self) -> f32 {
        if self.done { return 1.0; }
        if !self.tuning() { return self.broken() as f32 / ICE.len() as f32 * 0.3; }
        let good = self.voice() * (0.55 + 0.45 * self.fine()) * 0.95;
        if self.ice { 0.3 + 0.7 * good } else { good }
    }
    fn done(&self) -> bool { self.done }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let s = &mut self.script;
            for (c, p) in self.chunks.iter().zip(ICE) { for _ in c.hits..2 { s.tap(p); } }
            s.wait(COARSE, 0.2).arc(COARSE, 0.4, 90.0, (self.at[0] - self.goal[0]) * 720.0, 0.9).arc(FINE, 0.3, 90.0, (self.at[1] - self.goal[1]) * 360.0, 0.6).wait(Vector2::ZERO, 1.5);
        }
        self.script.next(dt)
    }
}
#[test]
fn the_noise_is_soft_and_moves() {
    let l: Vec<f32> = (0..2000).map(|i| hiss(20.0 + i as f32 * 0.013, 5.0)).collect();
    assert!(l.iter().all(|v| v.abs() <= 0.7) && l.iter().any(|v| *v > 0.3) && l.iter().any(|v| *v < -0.3));
    assert!(l.windows(2).all(|w| (w[0] - w[1]).abs() < 0.05));
    assert!((hiss(21.3, 5.0) - hiss(21.3, 6.0)).abs() > 1e-3);
}
