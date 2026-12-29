//! A string of lights: behind a broken bulb all are dark. Find it, pull it out, screw in a spare. On the last step two are broken.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const COUNT: usize = 8;
const BOX: Vector2 = v2(2.25, -1.5);
/// So far out and the bulb comes loose.
const PULL: f32 = 0.75;
const FIND: &str = "FIND THE BROKEN BULB";
const SCREW: &str = "SCREW IN A SPARE";
static HUE: [Color; 5] = [Color::rgb(1.0, 0.3, 0.25), Color::rgb(0.35, 0.9, 0.4), Color::rgb(1.0, 0.8, 0.25), Color::rgb(0.35, 0.6, 1.0), Color::rgb(1.0, 0.55, 0.2)];
fn wire(x: f32) -> f32 { 0.92 - 0.2 * (core::f32::consts::PI * (x + 3.2) / 3.2).sin().abs() }
fn no_light() -> Color { Color::WHITE.alpha(0.0) }
struct Bulb { of: Gc<SpriteRenderer>, paint: Paint }
impl Bulb { fn new(r: SpriteRenderer) -> Bulb { Bulb { of: Gc::new(r), paint: Paint::new(r) } } }
/// `n`: its place from left to right.
struct Lamp { n: usize, at: Vector2, bulb: Option<Bulb>, dead: bool, tested: bool, glow: Paint, flicker: f32, spin: f32 }
/// Beginning at the plug.
#[derive(Default)]
pub struct Bulbs { lamps: Vec<Lamp>, broken: usize, fixed: usize, held: Option<(Option<usize>, Bulb)>, bits: Bits, clock: f32, hint: f32, says: Say, done: bool, #[cfg(feature = "play")] script: kit::Script }
/// Which bulbs along the wire are broken: never the first one, otherwise nothing would shine.
fn broken(two: bool, pick: &mut dyn FnMut(usize) -> usize) -> Vec<usize> {
    if !two { return vec![1 + pick(COUNT - 1)]; }
    let a = 1 + pick(COUNT - 3);
    vec![a, a + 1 + pick(COUNT - a - 1)]
}
impl Bulbs {
    fn empty(&self) -> bool { self.lamps.iter().any(|l| l.bulb.is_none()) }
    fn say(&mut self, k: &Kit, s: &'static str) { self.says.told(k, s); self.hint = 1.4; }
    fn paint(&mut self) {
        let mut power = true;
        for l in &mut self.lamps {
            power &= l.bulb.is_some() && !l.dead;
            let Some(b) = &mut l.bulb else { l.glow.set(no_light()); continue };
            let on = if self.done { (self.clock * 3.0 + l.n as f32 * 0.37).fract() < 0.85 } else { power != (l.flicker > 0.0 && l.flicker % 0.12 < 0.06) };
            let hue = HUE[l.n % HUE.len()];
            b.paint.set(match () {
                _ if l.dead => if l.tested { Color::rgb(0.45, 0.38, 0.33) } else { Color::rgb(0.36, 0.36, 0.4) },
                _ if on => Color::lerp(hue, Color::WHITE, 0.25),
                _ => Color::rgb(hue.r * 0.32, hue.g * 0.32, hue.b * 0.32 + 0.05),
            });
            l.glow.set(if on && !l.dead { hue.alpha(0.35) } else { no_light() });
        }
    }
}
impl Mechanic for Bulbs {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_bulbs_rail.png", v2(0.0, 0.67), 1);
        let l = k.line(root, Color::rgb(0.12, 0.22, 0.12), 0.05, 3, 33);
        for i in 0..33 { let x = lerp(-3.2, 3.2, i as f32 / 32.0); kit::point(l, i, v2(x, wire(x)), 3); }
        let left = pick(2) == 0;
        let side = if left { -1.0 } else { 1.0 };
        k.sprite(root, "task_bulbs_plug.png", v2(3.1 * side, wire(3.2 * side) - 0.05), 4).set_flipX(!left);
        let dead = broken(k.step >= 2, &mut pick);
        self.broken = dead.len();
        self.lamps = (0..COUNT).map(|i| {
            let n = if left { i } else { COUNT - 1 - i };
            let x = -2.8 + n as f32 * 0.8;
            let at = v2(x, wire(x) - 0.34);
            k.sprite(root, "task_bulbs_cap.png", at + v2(0.0, 0.28), 6);
            let glow = Paint::new(disc(k, root, at, 0.75, no_light(), 4));
            let dead = dead.contains(&i);
            let bulb = k.sprite(root, if dead { "task_bulbs_dead.png" } else { "task_bulbs_bulb.png" }, at, 7);
            Lamp { n, at, bulb: Some(Bulb::new(bulb)), dead, tested: false, glow, flicker: 0.0, spin: 0.0 }
        }).collect();
        k.sprite(root, "task_bulbs_box.png", BOX, 5);
        k.text(root, BOX - v2(1.45, 0.0), "SPARES", 1.7, Color::WHITE, 6);
        self.says = head(k, FIND);
        self.paint();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt, 9.0);
        if self.hint > 0.0 {
            self.hint -= i.dt;
            if self.hint <= 0.0 && !self.done { self.says.told(k, if self.empty() { SCREW } else { FIND }); }
        }
        for l in &mut self.lamps {
            l.flicker = (l.flicker - i.dt).max(0.0);
            if l.spin <= 0.0 { continue; }
            l.spin = (l.spin - i.dt * 2.5).max(0.0);
            if let Some(b) = &l.bulb { aim(b.of.transform(), (l.spin * 40.0).sin() * 18.0 * l.spin); }
        }
        self.paint();
        if self.done { return; }
        if i.pressed && self.held.is_none() {
            let near = self.lamps.iter().enumerate().filter(|l| l.1.bulb.is_some()).map(|(n, l)| (n, i.at.distance(l.at))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|n| n.1 < 0.34);
            match near {
                Some((n, _)) if !self.lamps[n].dead => { self.lamps[n].flicker = 0.45; self.say(k, "THIS ONE WORKS"); }
                Some((n, _)) => {
                    let l = &mut self.lamps[n];
                    (l.tested, l.spin) = (true, 0.0);
                    let c = Color::new(1.0, 0.95, 0.7, 0.9);
                    self.bits.add(disc(k, k.root.get(), l.at, 0.6, c, 9), l.at, 9, c, v2(0.0, 3.0), 0.4, 0.0);
                    self.held = l.bulb.as_ref().map(|b| (Some(n), Bulb::new(b.of.get())));
                    SPARK.play(0.4);
                    self.say(k, "BURNT OUT! PULL IT OUT");
                }
                None if self.empty() && kit::within(i.at, BOX, v2(0.8, 0.5)) => self.held = Some((None, Bulb::new(k.sprite(k.root.get(), "task_bulbs_bulb.png", i.at, 9)))),
                None => {}
            }
        }
        let Some((from, bulb)) = self.held.take() else { return };
        let t = bulb.of.transform();
        put(t, i.at);
        let from = from.map(|n| (n, i.at - self.lamps[n].at));
        if let Some((_, off)) = from { aim(t, (off.magnitude() / PULL).min(1.0) * 200.0); }
        if i.down { self.held = Some((from.map(|f| f.0), bulb)); return; }
        let Some((n, off)) = from else {
            let Some(l) = self.lamps.iter_mut().rev().find(|l| l.bulb.is_none() && i.at.distance(l.at) < 0.5) else { return self.bits.add(bulb.of.get(), i.at, 9, Color::WHITE, v2(0.0, 0.5), 0.6, 300.0) };
            put(t, l.at);
            layer(bulb.of.get(), 7);
            (l.bulb, l.dead, l.spin) = (Some(bulb), false, 1.0);
            self.fixed += 1;
            POP.play(0.55);
            if self.lamps.iter().all(|l| l.bulb.is_some() && !l.dead) { self.done = true; self.says.told(k, "MERRY AND BRIGHT"); } else { self.say(k, "ANOTHER ONE IS BROKEN"); }
            return;
        };
        if off.magnitude() < PULL { put(t, self.lamps[n].at); return aim(t, 0.0); }
        self.lamps[n].bulb = None;
        self.bits.add(bulb.of.get(), i.at, 7, Color::rgb(0.45, 0.38, 0.33), v2(off.x * 2.0, 1.0), 0.9, 300.0);
        CLICK.play(0.5);
        self.say(k, SCREW);
    }
    fn progress(&self) -> f32 { (self.fixed as f32 + self.lamps.iter().filter(|l| l.bulb.is_none()).count() as f32 * 0.5) / self.broken.max(1) as f32 }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let s = &mut self.script;
            s.tap(self.lamps[0].at).wait(self.lamps[0].at, 0.3);
            for l in self.lamps.iter().filter(|l| l.dead || l.bulb.is_none()) {
                if l.bulb.is_some() { s.drag(l.at, l.at + v2(0.35, -0.9), 0.3).wait(l.at, 0.15); }
                s.drag(BOX, l.at, 0.4).wait(l.at, 0.2);
            }
        }
        self.script.next(dt)
    }
}
#[test]
fn the_first_bulb_always_works() {
    let mut l = Luck::new(3);
    for n in 0..500 {
        let b = broken(n % 2 == 0, &mut |n| l.below(n));
        assert_eq!(b.len(), if n % 2 == 0 { 2 } else { 1 });
        assert!(b.iter().all(|b| (1..COUNT).contains(b)) && b.windows(2).all(|w| w[0] < w[1]), "{b:?}");
    }
}
