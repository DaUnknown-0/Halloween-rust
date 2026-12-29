//! The observatory: turn the dome until the constellation of the card stands in the slit, then tap its three bright stars.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

/// The slit, and the sky behind it, which is a strip that comes round again.
const X: f32 = 0.75;
const HALF: f32 = 1.0;
const LOW: f32 = -1.75;
const HIGH: f32 = 1.85;
const STRIP: f32 = 12.0;
const CARD: Vector2 = v2(-2.45, 0.3);
const STAR: Color = Color::rgb(1.0, 0.97, 0.85);
const GOLD: Color = Color::rgb(1.0, 0.82, 0.3);
const INK_BLUE: Color = Color::rgb(0.2, 0.17, 0.25);
/// Stars, the three bright ones, and the lines between them.
struct Constellation { name: &'static str, stars: &'static [Vector2], bright: [usize; 3], lines: &'static [(usize, usize)] }
static SKY: [Constellation; 3] = [
    Constellation { name: "ORION", stars: &[v2(-0.5, 1.0), v2(0.45, 0.9), v2(-0.18, 0.0), v2(0.0, 0.06), v2(0.18, 0.12), v2(-0.4, -0.95), v2(0.5, -0.9)], bright: [0, 3, 6], lines: &[(0, 1), (0, 2), (1, 4), (2, 3), (3, 4), (2, 5), (4, 6)] },
    Constellation { name: "BIG DIPPER", stars: &[v2(-0.9, 0.45), v2(-0.55, 0.55), v2(-0.25, 0.45), v2(0.1, 0.3), v2(0.15, -0.15), v2(0.75, -0.2), v2(0.7, 0.35)], bright: [0, 5, 6], lines: &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 3)] },
    Constellation { name: "GEMINI", stars: &[v2(-0.3, 1.05), v2(0.3, 0.95), v2(-0.35, 0.35), v2(0.3, 0.3), v2(-0.45, -0.35), v2(0.35, -0.3), v2(-0.55, -1.0), v2(0.45, -0.95)], bright: [0, 1, 7], lines: &[(0, 2), (2, 4), (4, 6), (1, 3), (3, 5), (5, 7), (2, 3)] },
];
fn wrap(x: f32) -> f32 { (x + STRIP / 2.0).rem_euclid(STRIP) - STRIP / 2.0 }
/// How far this constellation is from the middle of the slit.
fn away(of: usize, turned: f32) -> f32 { wrap(of as f32 * 4.0 + turned) }
/// The part of a line that one sees through the slit, None when there is none.
fn cut(a: Vector2, b: Vector2) -> Option<(Vector2, Vector2)> {
    let (a, b) = if a.x > b.x { (b, a) } else { (a, b) };
    if b.x <= X - HALF || a.x >= X + HALF { return None; }
    let at = |x: f32| Vector2::lerp(a, b, ((x - a.x) / (b.x - a.x).max(1e-4)).clamp(0.0, 1.0));
    Some((if a.x < X - HALF { at(X - HALF) } else { a }, if b.x > X + HALF { at(X + HALF) } else { b }))
}
/// Seen only while it is in the slit.
struct Dot { of: Gc<SpriteRenderer>, order: i32, seen: bool }
impl Dot {
    fn new(r: SpriteRenderer, order: i32) -> Dot { r.set_enabled(false); Dot { of: Gc::new(r), order, seen: false } }
    fn put(&mut self, p: Vector2) {
        let seen = (p.x - X).abs() <= HALF;
        if core::mem::replace(&mut self.seen, seen) != seen { self.of.set_enabled(seen); }
        if seen { put_at(self.of.transform(), p, self.order); }
    }
}
struct Star { of: usize, n: usize, at: Vector2, dot: Dot, glow: Option<Dot>, ring: Option<Dot> }
#[derive(Default)]
pub struct Dome { goal: usize, turned: f32, dust: Vec<(Vector2, Dot)>, stars: Vec<Star>, lines: Vec<(usize, Vector2, Vector2, Gc<LineRenderer>, bool)>, drag: Option<(Vector2, f32)>, lit: Vec<usize>, wrong: Option<(usize, f32)>, clock: f32, says: Say, errors: u32, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Dome {
    fn there(&self) -> bool { away(self.goal, self.turned).abs() < 0.35 }
    fn show(&mut self) {
        for (p, d) in &mut self.dust { d.put(v2(X + wrap(p.x + self.turned), p.y)); }
        let middle = |of: usize| v2(X + away(of, self.turned), 0.05);
        for s in &mut self.stars {
            s.at = middle(s.of) + SKY[s.of].stars[s.n];
            for d in [Some(&mut s.dot), s.glow.as_mut(), s.ring.as_mut()].into_iter().flatten() { d.put(s.at); }
        }
        for (of, a, b, l, seen) in &mut self.lines {
            let part = cut(middle(*of) + *a, middle(*of) + *b);
            if core::mem::replace(seen, part.is_some()) != part.is_some() { l.set_enabled(part.is_some()); }
            if let Some((a, b)) = part { kit::point(l.get(), 0, a, 2); kit::point(l.get(), 1, b, 2); }
        }
    }
    fn tap(&mut self, k: &Kit, p: Vector2) {
        let near = self.stars.iter().enumerate().filter(|s| s.1.glow.is_some() && s.1.dot.seen).map(|(n, s)| (n, p.distance(s.at))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|n| n.1 < 0.3);
        let Some((n, _)) = near else { return };
        if let Some((old, _)) = self.wrong.take() { self.stars[old].dot.of.set_color(STAR); }
        let s = &self.stars[n];
        if s.of != self.goal {
            s.dot.of.set_color(Color::rgb(1.0, 0.35, 0.3));
            self.wrong = Some((n, 0.35));
            self.errors += 1;
            return;
        }
        if self.lit.contains(&s.n) { return; }
        self.lit.push(s.n);
        s.dot.of.set_color(GOLD);
        grow(s.dot.of.transform(), 0.3);
        if let Some(r) = &s.ring { r.of.set_color(GOLD.alpha(0.55)); }
        if self.lit.len() < 3 { return; }
        self.done = true;
        for l in self.lines.iter().filter(|l| l.0 == self.goal) { let c = GOLD.alpha(0.95); l.3.SetColors(c, c); l.3.set_startWidth(0.06); l.3.set_endWidth(0.06); }
        self.says.told(k, "CHARTED!");
    }
}
impl Mechanic for Dome {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let mut luck = Luck::of_round(1301);
        self.goal = luck.below(SKY.len());
        self.turned = loop { let t = luck.range(0.0, STRIP); if away(self.goal, t).abs() >= 2.2 { break t; } };
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.rect(root, v2(X, (LOW + HIGH) / 2.0), v2(HALF * 2.0 + 0.1, HIGH - LOW + 0.1), Color::rgb(0.05, 0.07, 0.18), 1);
        let mut luck = Luck::new(77);
        self.dust = (0..46).map(|_| {
            let p = v2(luck.range(0.0, STRIP), luck.range(LOW + 0.1, HIGH - 0.1));
            (p, Dot::new(disc(k, root, Vector2::ZERO, luck.range(0.05, 0.11), Color::new(0.8, 0.85, 1.0, luck.range(0.35, 0.7)), 2), 2))
        }).collect();
        for (of, c) in SKY.iter().enumerate() {
            for (a, b) in c.lines {
                let l = k.line(root, Color::new(0.6, 0.75, 1.0, 0.45), 0.035, 2, 2);
                l.set_enabled(false);
                self.lines.push((of, c.stars[*a], c.stars[*b], Gc::new(l), false));
            }
            for n in 0..c.stars.len() {
                let bright = c.bright.contains(&n);
                self.stars.push(Star {
                    of, n, at: Vector2::ZERO,
                    glow: bright.then(|| Dot::new(glow(k, root, Vector2::ZERO, 0.6, Color::new(1.0, 0.95, 0.75, 0.35), 3), 3)),
                    dot: Dot::new(disc(k, root, Vector2::ZERO, if bright { 0.24 } else { 0.15 }, STAR, 4), 4),
                    ring: (bright && of == self.goal).then(|| Dot::new(disc(k, root, Vector2::ZERO, 0.5, GOLD.alpha(0.0), 3), 3)),
                });
            }
        }
        k.sprite(root, "task_dome_dome.png", v2(X, -0.1), 6);
        k.sprite(root, "task_dome_card.png", CARD, 6);
        let (c, on_card) = (&SKY[self.goal], |p: Vector2| CARD + v2(0.0, 0.12) + p * 0.55);
        for (a, b) in c.lines {
            let l = k.line(root, INK_BLUE.alpha(0.6), 0.03, 7, 2);
            for (i, n) in [a, b].into_iter().enumerate() { kit::point(l, i as i32, on_card(c.stars[*n]), 7); }
        }
        for (n, p) in c.stars.iter().enumerate() {
            let bright = c.bright.contains(&n);
            k.symbol(root, on_card(*p), if bright { 3 } else { 2 }, if bright { 0.2 } else { 0.11 }, if bright { Color::rgb(0.75, 0.45, 0.1) } else { INK_BLUE }, 8);
        }
        k.text(root, CARD - v2(0.0, 0.78), c.name, 1.5, INK_BLUE, 8);
        self.says = words(k, 2.12, 2.2, "FIND THIS CONSTELLATION");
        self.show();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        for s in &self.stars {
            let Some(g) = s.glow.as_ref().filter(|g| g.seen) else { continue };
            g.of.set_color(Color::new(1.0, 0.95, 0.75, if self.done && s.of == self.goal { 0.7 } else { 0.28 + 0.12 * (self.clock * 3.0 + s.n as f32 * 1.7 + s.of as f32).sin() }));
        }
        if self.done { return; }
        if let Some((n, left)) = &mut self.wrong { *left -= i.dt; if *left <= 0.0 { self.stars[*n].dot.of.set_color(STAR); self.wrong = None; } }
        if i.pressed && kit::within(i.at, v2(X, (LOW + HIGH) / 2.0), v2(2.5, (HIGH - LOW) / 2.0 + 0.2)) { self.drag = Some((i.at, 0.0)); }
        if let Some((last, way)) = self.drag {
            let d = i.at - last;
            let way = way + d.x.abs() + d.y.abs();
            self.drag = i.down.then_some((i.at, way));
            if d.x != 0.0 { self.turned = (self.turned + d.x).rem_euclid(STRIP); self.show(); }
            if !i.down && way < 0.15 { self.tap(k, i.at); }
        }
        if !self.done { self.says.told(k, if self.there() { "TAP ITS THREE BRIGHT STARS" } else { "FIND THIS CONSTELLATION" }); }
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else { self.lit.len() as f32 / 3.0 * 0.85 + if self.there() { 0.1 } else { 0.0 } } }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            let way = -away(self.goal, self.turned);
            let n = (way.abs() / 2.4).ceil().max(1.0);
            let a = v2(X - way / n / 2.0, -1.2);
            for _ in 0..n as i32 { self.script.drag(a, a + v2(way / n, 0.0), 0.3); }
            self.script.wait(v2(X, 0.0), 0.3);
            for b in SKY[self.goal].bright { self.script.tap(v2(X, 0.05) + SKY[self.goal].stars[b]).wait(v2(X, 0.0), 0.15); }
            self.script.wait(v2(X, 0.0), 1.0);
        }
        self.script.next(dt)
    }
}
#[test]
fn the_sky_comes_round_and_ends_at_the_slit() {
    assert!((away(2, 6.0) - 2.0).abs() < 1e-5 && (away(1, 7.0) + 1.0).abs() < 1e-5);
    // a constellation that is found is whole in the slit
    for c in &SKY { assert!(c.stars.iter().all(|s| s.x.abs() <= HALF)); assert!(c.lines.iter().all(|(a, b)| a.max(b) < &c.stars.len())); }
    let (a, b) = cut(v2(X + 2.0, 1.0), v2(X, 0.0)).unwrap();
    assert_eq!((a, b), (v2(X, 0.0), v2(X + HALF, 0.5)));
    assert!(cut(v2(X + 1.5, 0.0), v2(X + 3.0, 0.0)).is_none());
}
