//! The telescope: turn the focus until the comet is sharp, then keep it in the crosshair while it wanders off.
use crate::shapes::*;
use atlas_base::{kit::Rotary, prelude::*};
use atlas_mechanics::tools::{sign, *};
use games::Input;

const VIEW: Vector2 = v2(-0.75, -0.05);
const R: f32 = 1.85;
const KNOB: Vector2 = v2(2.35, 0.1);
const DRIFT: f32 = 0.42;
const RING: f32 = 0.36;
const HOLD: f32 = 3.0;
/// The comet turns round this far from the middle.
const EDGE: f32 = 1.3;
const FAR: Color = Color::new(1.0, 0.45, 0.4, 0.65);
#[derive(Default)]
pub struct Scope {
    blur: f32, sharp: Option<f32>, found: bool, comet: Vector2, moved: Vector2, speed: Vector2, heading: f32, pan: Option<Vector2>, held: f32, turn: Rotary, turned: f32, sled: Option<f32>, clock: f32,
    pictures: Vec<Gc<SpriteRenderer>>, sleigh: Gc<SpriteRenderer>, knob: Gc<Transform>, stars: Vec<(Vector2, f32, Gc<SpriteRenderer>, bool)>, drawn: Option<(Vector2, f32)>, cross: Vec<Gc<LineRenderer>>, shade: Option<Color>, ticks: Vec<Gc<SpriteRenderer>>, lit: usize, says: Say, done: bool,
    #[cfg(feature = "play")] script: kit::Script, #[cfg(feature = "play")] mouse: Option<Vector2>,
}
/// Back into the circle and the other way.
fn bounce(at: Vector2, edge: f32) -> Option<(Vector2, f32)> { let l = at.magnitude(); (l > edge).then(|| (at * (edge / l), angle(at * -1.0))) }
impl Scope {
    fn off(&self) -> Vector2 { self.comet + self.moved }
    fn show(&mut self) {
        let blur = if self.found { 0.0 } else { (self.blur.abs() / 0.6).min(1.0) };
        let (c, g) = (VIEW + self.off(), v2(0.32, 0.12) * blur);
        for (r, p) in self.pictures.iter().zip([c, c + g, c - g]) { put(r.transform(), p); }
        let (moved, blurred) = (self.drawn.is_none_or(|d| d.0 != self.moved), self.drawn.is_none_or(|d| d.1 != blur));
        self.drawn = Some((self.moved, blur));
        if blurred {
            for (i, r) in self.pictures.iter().enumerate() { r.set_color(Color::WHITE.alpha(if i == 0 { 1.0 - 0.55 * blur } else { 0.45 * blur })); }
            grow(self.pictures[0].transform(), 1.0 + 0.15 * blur);
        }
        for (p, size, r, seen) in self.stars.iter_mut().filter(|_| moved || blurred) {
            let before = *seen;
            if moved {
                let q = v2((p.x + self.moved.x + 3.0).rem_euclid(6.0) - 3.0, (p.y + self.moved.y + 3.0).rem_euclid(6.0) - 3.0);
                *seen = q.magnitude() < R;
                if *seen != before { r.set_enabled(*seen); }
                if *seen { put_at(r.transform(), VIEW + q, 2); }
            }
            if *seen && (blurred || !before) { grow(r.transform(), *size * (1.0 + 2.2 * blur)); }
        }
        let c = match () { _ if self.done => Color::new(0.45, 1.0, 0.55, 0.9), _ if self.found && self.off().magnitude() < RING => Color::new(0.5, 1.0, 0.6, 0.8), _ => FAR };
        if self.shade.replace(c) != Some(c) { for l in &self.cross { l.SetColors(c, c); } }
        let lit = (self.held / HOLD * 12.0 + 0.001) as usize;
        if core::mem::replace(&mut self.lit, lit) != lit { for (i, t) in self.ticks.iter().enumerate() { t.set_color(if i < lit { Color::new(0.5, 1.0, 0.6, 0.95) } else { Color::WHITE.alpha(0.2) }); } }
    }
    /// Somebody else is out there tonight.
    fn sleigh(&mut self, dt: f32) {
        let Some(t) = self.sled.as_mut().filter(|_| self.clock > 1.2) else { return };
        if *t == 0.0 { show(self.sleigh.get()); }
        *t += dt;
        let p = v2(-R - 0.6 + *t * 1.5, 0.95 + (*t * 2.2).sin() * 0.12);
        put(self.sleigh.transform(), VIEW + p);
        if p.x >= R + 0.6 { hide(self.sleigh.get()); self.sled = None; }
    }
}
impl Mechanic for Scope {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.blur = sign() * roll(0.6, 1.0);
        self.comet = Random::insideUnitCircle() * 0.45;
        self.heading = roll(0.0, 360.0);
        self.sled = (Random::value() < 0.05).then_some(0.0);
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.rect(root, VIEW, v2(R * 2.0, R * 2.0), Color::rgb(0.04, 0.06, 0.16), 1);
        let mut luck = Luck::new(31);
        self.stars = (0..70).map(|_| {
            let (p, size) = (v2(luck.range(-3.0, 3.0), luck.range(-3.0, 3.0)), luck.range(0.05, 0.12));
            (p, size, Gc::new(disc(k, root, VIEW, size, Color::new(0.85, 0.9, 1.0, luck.range(0.5, 0.9)), 2)), true)
        }).collect();
        self.pictures = [4, 3, 3].iter().map(|o| Gc::new(k.sprite(root, "task_scope_comet.png", VIEW, *o))).collect();
        self.sleigh = Gc::new(k.sprite(root, "task_scope_sleigh.png", VIEW, 4));
        hide(self.sleigh.get());
        for d in [v2(R, 0.0), v2(0.0, R)] { let l = k.line(root, FAR, 0.025, 6, 2); kit::point(l, 0, VIEW - d, 6); kit::point(l, 1, VIEW + d, 6); self.cross.push(Gc::new(l)); }
        self.cross.push(Gc::new(arc(k, VIEW, RING, 0.0, 360.0, FAR, 0.03, 6)));
        self.ticks = (0..12).map(|i| Gc::new(disc(k, root, VIEW + to(90.0 - i as f32 * 30.0) * 0.6, 0.09, Color::WHITE.alpha(0.2), 6))).collect();
        Dark::new(k, v2(-3.25, -2.25), v2(3.25, 2.25), Color::rgb(0.03, 0.03, 0.05), 8, true).set(VIEW, R);
        k.sprite(root, "task_scope_ring.png", VIEW, 9);
        pill(k, root, KNOB - v2(0.0, 0.22), v2(1.6, 2.25), Color::rgb(0.32, 0.21, 0.13), 9, 0.18);
        self.knob = Gc::new(k.sprite(root, "task_scope_knob.png", KNOB, 10).transform());
        k.text(root, KNOB - v2(0.0, 0.95), "FOCUS", 1.5, Color::WHITE, 11);
        self.turn = Rotary::new(KNOB, 0.15, 0.9);
        self.says = words(k, 2.12, 2.2, "TURN THE FOCUS WHEEL");
        self.show();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        if self.done { self.sleigh(i.dt); return; }
        if !self.found {
            self.turn.tick(i);
            if self.turn.delta != 0.0 { self.blur -= self.turn.delta / 360.0; self.turned += self.turn.delta; aim(self.knob.get(), self.turned); }
            self.sharp = (self.blur.abs() < 0.05).then(|| self.sharp.unwrap_or(0.0) + i.dt);
            if self.sharp.is_some_and(|t| t > 0.35) { self.found = true; self.speed = to(self.heading) * DRIFT; }
            self.says.told(k, if self.blur.abs() < 0.25 { "ALMOST SHARP" } else { "TURN THE FOCUS WHEEL" });
            return self.show();
        }
        self.sleigh(i.dt);
        self.heading += (self.clock * 0.9).sin() * 40.0 * i.dt;
        self.speed = Vector2::lerp(self.speed, to(self.heading) * DRIFT, (i.dt * 0.8).min(1.0));
        self.comet = self.comet + self.speed * i.dt;
        if let Some((at, back)) = bounce(self.off(), EDGE) {
            self.comet = at - self.moved;
            self.heading = back + roll(-40.0, 40.0);
            self.speed = to(self.heading) * DRIFT;
        }
        if i.pressed && i.at.distance(VIEW) < R { self.pan = Some(i.at); }
        if !i.down { self.pan = None; }
        if let Some(last) = self.pan.replace(i.at).filter(|_| i.down) {
            self.moved = self.moved + i.at - last;
            if let Some((at, _)) = bounce(self.off(), EDGE + 0.2) { self.moved = at - self.comet; }
        } else { self.pan = None; }
        let on = self.off().magnitude() < RING;
        self.held = if on { (self.held + i.dt).min(HOLD) } else { (self.held - i.dt * 0.5).max(0.0) };
        self.done = self.held >= HOLD;
        self.says.told(k, if self.done { "GOT IT!" } else if on { "HOLD IT THERE" } else { "KEEP IT IN THE CROSSHAIR" });
        self.show();
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else if self.found { 0.4 + self.held / HOLD * 0.6 } else { (1.0 - self.blur.abs() / 1.1).max(0.0) * 0.4 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if !self.found {
            if self.script.is_empty() { self.script.wait(KNOB, 0.3).arc(KNOB, 0.55, 90.0, self.blur * 360.0, 1.0).wait(KNOB + v2(0.0, 0.55), 0.6); }
            return self.script.next(dt);
        }
        let first = self.mouse.is_none();
        let p = self.mouse.unwrap_or(VIEW) - self.off() * if first { 0.0 } else { (dt * 5.0).min(1.0) };
        self.mouse = Some(p);
        (p, !first)
    }
}
#[test]
fn the_comet_stays_in_the_picture() {
    assert!(bounce(v2(0.5, 0.5), EDGE).is_none());
    let (at, back) = bounce(v2(3.0, 0.0), EDGE).unwrap();
    assert!((at.x - EDGE).abs() < 1e-5 && (back.abs() - 180.0).abs() < 1e-3);
}
