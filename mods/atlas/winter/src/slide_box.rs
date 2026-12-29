//! The puzzle box: four bolts, and the one whose rune glows is the next. A wrong one, and all snap back.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const N: usize = 4;
const TRAVEL: f32 = 0.55;
const FIGURE: Vector2 = v2(-0.3, 0.75);
/// Where a bolt lies and to which side it goes.
const BOLTS: [(Vector2, f32); N] = [(v2(-1.0, 0.15), -1.0), (v2(0.4, 0.15), 1.0), (v2(-1.0, -0.85), -1.0), (v2(0.4, -0.85), 1.0)];
const SIZE: Vector2 = v2(1.2, 0.38);
const RUNE: Color = Color::rgb(1.0, 0.85, 0.45);
struct Bolt { of: Gc<Transform>, glow: Gc<SpriteRenderer>, light: Paint, seal: Paint, rune: Paint, out: f32, rattle: f32, shown: Vector2 }
#[derive(Default)]
pub struct SlideBox { order: Vec<usize>, next: usize, l: Vec<Bolt>, grab: Option<(usize, f32)>, snap: f32, open: f32, lid: Gc<Transform>, figure: Gc<SpriteRenderer>, front: bool, shine: Gc<SpriteRenderer>, clock: f32, bits: Bits, says: Say, errors: u32, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl SlideBox {
    fn open_bolt(&self, i: usize) -> bool { self.order[..self.next].contains(&i) }
    fn show(&mut self) {
        let pulse = 0.75 + 0.25 * (self.clock * 5.0).sin();
        let next = self.order.get(self.next).copied();
        for i in 0..N {
            let open = self.open_bolt(i);
            let b = &mut self.l[i];
            let mut p = BOLTS[i].0 + v2(BOLTS[i].1 * b.out, 0.0);
            if b.rattle > 0.0 { p.x += (self.clock * 70.0).sin() * 0.05; }
            if core::mem::replace(&mut b.shown, p) != p { put(b.of.get(), p); put(b.glow.transform(), p); }
            let on = next == Some(i);
            let paint = |off: Color, on_: Color, open_: Color| if on { Color::lerp(off, on_, pulse) } else if open { open_ } else { off };
            b.seal.set(paint(Color::rgb(0.95, 0.9, 0.76), Color::rgb(1.0, 0.95, 0.6), Color::rgb(0.8, 0.74, 0.6)));
            b.rune.set(paint(Color::rgb(0.3, 0.17, 0.1), Color::rgb(0.9, 0.3, 0.08), Color::rgb(0.5, 0.4, 0.3)));
            b.light.set(RUNE.alpha(if on { 0.55 * pulse } else { 0.0 }));
        }
        // it turns on its foot
        if self.done { let c = (self.clock * 5.0).cos(); stretch(self.figure.transform(), c * 0.9 + if c >= 0.0 { 0.1 } else { -0.1 }, 1.0); }
    }
    fn unlock(&mut self, k: &Kit, i: usize) {
        self.l[i].out = TRAVEL;
        self.grab = None;
        self.next += 1;
        let p = BOLTS[i].0 + v2(BOLTS[i].1 * (TRAVEL + SIZE.x / 2.0), 0.0);
        for _ in 0..4 { self.bits.add(spark(k, p, 0.04, RUNE, 12), p, 12, RUNE, v2(roll(-0.8, 0.8), roll(0.3, 1.2)), 0.35, 0.0); }
        if self.next < N { return; }
        self.done = true;
        show(self.figure.get());
        self.says.told(k, "IT OPENS!");
    }
    fn rise(&mut self, k: &Kit, dt: f32) {
        if self.open < 1.0 {
            self.open = (self.open + dt / 0.3).min(1.0);
            let e = ease(self.open);
            aim(self.lid.get(), 12.0 * e + (self.open * 14.0).sin() * 3.0 * (1.0 - self.open));
            let y = lerp(-0.9, 0.2, e);
            put(self.figure.transform(), FIGURE + v2(0.0, y));
            let front = FIGURE.y + y >= 0.85;
            if core::mem::replace(&mut self.front, front) != front { layer(self.figure.get(), 5); }
            self.shine.set_color(Color::new(1.0, 0.9, 0.6, 0.4 * e));
        } else if Random::value() < dt * 6.0 {
            let (p, c) = (FIGURE + v2(roll(-0.6, 0.6), roll(0.2, 1.0)), Color::new(1.0, 0.95, 0.7, 0.9));
            self.bits.add(glow(k, k.root.get(), p, 0.18, c, 12), p, 12, c, v2(0.0, 0.3), 0.6, 0.0);
        }
    }
}
impl Mechanic for SlideBox {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let mut luck = Luck::of_round(5150);
        self.order = (0..N).collect();
        shuffle(&mut self.order, &mut |n| luck.below(n));
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        self.shine = Gc::new(glow(k, root, FIGURE + v2(0.0, 0.2), 2.6, Color::CLEAR, 1));
        self.figure = Gc::new(k.sprite_at(root, "task_slidebox_figure.png", 100.0, FIGURE - v2(0.0, 0.9), 2, v2(0.5, 0.0)));
        hide(self.figure.get());
        k.sprite(root, "task_slidebox_box.png", v2(-0.3, -0.4), 3);
        self.lid = Gc::new(k.sprite_at(root, "task_slidebox_lid.png", 100.0, v2(-2.236, 1.01), 4, v2(0.06, 0.3)).transform());
        self.l = BOLTS.iter().enumerate().map(|(i, (p, side))| {
            pill(k, root, *p + v2(side * TRAVEL / 2.0, 0.0), SIZE + v2(TRAVEL + 0.1, 0.1), Color::rgb(0.22, 0.13, 0.08), 5, 0.14);
            let light = glow(k, root, *p, 1.0, Color::CLEAR, 6);
            let bolt = k.group(root, "bolt", *p);
            k.sprite(bolt, "task_slidebox_bolt.png", Vector2::ZERO, 7);
            let seal = pill(k, bolt, Vector2::ZERO, v2(0.5, 0.32), Color::WHITE, 8, 0.12);
            let rune = k.sprite(bolt, &format!("task_slidebox_rune{i}.png"), Vector2::ZERO, 9);
            grow(rune.transform(), 0.36);
            Bolt { of: Gc::new(bolt.transform()), glow: Gc::new(light), light: Paint::new(light), seal: Paint::new(seal), rune: Paint::new(rune), out: 0.0, rattle: 0.0, shown: *p }
        }).collect();
        self.says = words(k, 2.12, 2.2, "SLIDE THE GLOWING BOLT");
        self.show();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt, 3.0);
        if self.done { self.rise(k, i.dt); return self.show(); }
        self.snap = (self.snap - i.dt).max(0.0);
        if i.pressed { self.grab = (0..N).rev().find(|n| kit::within(i.at, BOLTS[*n].0 + v2(BOLTS[*n].1 * self.l[*n].out, 0.0), SIZE * 0.5 + v2(0.05, 0.08))).map(|n| (n, i.at.x)); }
        if !i.down { self.grab = None; }
        let next = self.order[self.next];
        let pulled = self.grab.map(|(n, x)| (n, (i.at.x - x) * BOLTS[n].1));
        for n in 0..N {
            let open = self.open_bolt(n);
            let b = &mut self.l[n];
            b.rattle = (b.rattle - i.dt).max(0.0);
            b.out = match pulled { _ if open => towards(b.out, TRAVEL, i.dt * 6.0), Some((p, way)) if p == n && n == next => way.clamp(0.0, TRAVEL), _ => towards(b.out, 0.0, i.dt * if self.snap > 0.0 { 9.0 } else { 4.0 }) };
        }
        if self.l[next].out >= TRAVEL * 0.9 { self.unlock(k, next); }
        if let Some((n, _)) = pulled.filter(|(n, way)| *n != next && !self.open_bolt(*n) && *way > 0.16) {
            self.errors += 1;
            self.l[n].rattle = 0.3;
            (self.next, self.snap, self.grab) = (0, 0.3, None);
        }
        if !self.done { self.says.told(k, if self.snap > 0.0 { "SNAP! START AGAIN" } else { "SLIDE THE GLOWING BOLT" }); }
        self.show();
    }
    fn progress(&self) -> f32 { self.next as f32 / N as f32 }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for n in &self.order[self.next..] { let (p, side) = BOLTS[*n]; self.script.drag(p, p + v2(side * (TRAVEL + 0.2), 0.0), 0.25); } self.script.wait(Vector2::ZERO, 1.2); }
        self.script.next(dt)
    }
}
