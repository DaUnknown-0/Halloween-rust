//! Turn the glass tiles until the light reaches all three lamps.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const E: u8 = 1;
const N: u8 = 2;
const W: u8 = 4;
const S: u8 = 8;
const CELL: f32 = 1.2;
const ORIGIN: Vector2 = v2(-1.0, 1.1);
fn cell(i: usize) -> Vector2 { ORIGIN + v2((i % 3) as f32, -((i / 3) as f32)) * CELL }
/// A quarter to the left, k times.
fn turned(m: u8, k: u8) -> u8 { let k = k % 4; (m << k | m >> (4 - k)) & 15 }
/// After so many quarters it looks the same again.
fn symmetry(m: u8) -> u8 { match m { 15 => 1, 5 | 10 => 2, _ => 4 } }
/// The tiles row by row: what is open when it lies right, and how many quarters it lies wrong.
#[derive(Default, Clone, Copy)]
struct Glass { open: [u8; 9], quarters: [u8; 9], source: usize }
impl Glass {
    /// Three ways from the source to the three lamps, and something in the tiles nobody needs.
    fn make(pick: &mut dyn FnMut(usize) -> usize) -> Glass {
        let mut g = Glass { source: pick(3), ..Glass::default() };
        g.open[g.source * 3] = W;
        for lamp in 0..3 {
            let (bend, mut r) = (pick(3), g.source);
            for c in 0..3 {
                while c == bend && r != lamp {
                    let down = lamp > r;
                    g.open[r * 3 + c] |= if down { S } else { N };
                    r = if down { r + 1 } else { r - 1 };
                    g.open[r * 3 + c] |= if down { N } else { S };
                }
                g.open[r * 3 + c] |= E;
                if c < 2 { g.open[r * 3 + c + 1] |= W; }
            }
        }
        for m in &mut g.open { if *m == 0 { *m = if pick(2) == 0 { E | W } else { E | S }; } else if m.count_ones() == 1 { *m |= turned(*m, 2); } }
        loop {
            for i in 0..9 { g.quarters[i] = pick(4) as u8 % symmetry(g.open[i]); }
            if g.quarters.iter().sum::<u8>() >= 4 && g.lamps(g.lit()) < 3 { return g; }
        }
    }
    fn now(&self, i: usize) -> u8 { turned(self.open[i], self.quarters[i]) }
    fn lit(&self) -> [bool; 9] {
        let mut seen = [false; 9];
        let mut l = Vec::with_capacity(9);
        if self.now(self.source * 3) & W != 0 { seen[self.source * 3] = true; l.push(self.source * 3); }
        while let Some(i) = l.pop() {
            for (bit, back, there, n) in [(E, W, i % 3 < 2, i + 1), (W, E, i % 3 > 0, i.wrapping_sub(1)), (N, S, i > 2, i.wrapping_sub(3)), (S, N, i < 6, i + 3)] {
                if there && self.now(i) & bit != 0 && !seen[n] && self.now(n) & back != 0 { seen[n] = true; l.push(n); }
            }
        }
        seen
    }
    fn lamp(&self, lit: [bool; 9], r: usize) -> bool { lit[r * 3 + 2] && self.now(r * 3 + 2) & E != 0 }
    fn lamps(&self, lit: [bool; 9]) -> usize { (0..3).filter(|r| self.lamp(lit, *r)).count() }
}
/// Which picture shows these openings, and turned how far.
fn piece(m: u8) -> (&'static str, u8) {
    [("task_tile_straight.png", E | W), ("task_tile_corner.png", E | S), ("task_tile_tee.png", E | W | S), ("task_tile_cross.png", 15)]
        .iter().find_map(|(f, b)| (0..4).find(|k| turned(*b, *k) == m).map(|k| (*f, k))).unwrap_or(("task_tile_cross.png", 0))
}
struct Tile { of: Gc<SpriteRenderer>, base: f32, shown: f32 }
#[derive(Default)]
pub struct Light { g: Glass, tiles: Vec<Tile>, lamps: Vec<Gc<SpriteRenderer>>, lit: usize, #[cfg(feature = "play")] script: kit::Script }
impl Light {
    fn shine(&mut self, k: &Kit) {
        let lit = self.g.lit();
        self.lit = self.g.lamps(lit);
        for (r, l) in self.lamps.iter().enumerate() { l.set_sprite(k.picture(if self.g.lamp(lit, r) { "task_lamp_on.png" } else { "task_lamp_off.png" })); }
        for (t, on) in self.tiles.iter().zip(lit) { t.of.set_color(if on { Color::rgb(1.0, 0.92, 0.55) } else { Color::rgb(0.55, 0.58, 0.66) }); }
    }
}
impl Mechanic for Light {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        self.g = Glass::make(&mut pick);
        for i in 0..9 {
            k.sprite(root, "task_tile_bg.png", cell(i), 1);
            let (file, base) = piece(self.g.open[i]);
            let r = k.sprite(root, file, cell(i), 2);
            grow(r.transform(), 0.98);
            let base = base as f32 * 90.0;
            let shown = base + self.g.quarters[i] as f32 * 90.0;
            aim(r.transform(), shown);
            self.tiles.push(Tile { of: Gc::new(r), base, shown });
        }
        k.sprite(root, "task_light_source.png", cell(self.g.source * 3) - v2(1.1, 0.0), 2);
        self.lamps = (0..3).map(|r| Gc::new(k.sprite(root, "task_lamp_off.png", cell(r * 3 + 2) + v2(1.05, 0.0), 2))).collect();
        self.shine(k);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        for (t, q) in self.tiles.iter_mut().zip(self.g.quarters) {
            let to = t.base + q as f32 * 90.0;
            if t.shown != to { t.shown = turn_to(t.shown, to, 900.0 * i.dt); aim(t.of.transform(), t.shown); }
        }
        if self.done() || !i.pressed { return; }
        let Some(n) = (0..9).find(|n| kit::within(i.at, cell(*n), Vector2::ONE * (CELL / 2.0))) else { return };
        self.g.quarters[n] = (self.g.quarters[n] + 3) % 4;
        self.shine(k);
    }
    fn progress(&self) -> f32 { self.lit as f32 / 3.0 }
    fn done(&self) -> bool { self.lit == 3 }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for n in 0..9 { for _ in 0..self.g.quarters[n] % symmetry(self.g.open[n]) { self.script.tap(cell(n)); } } }
        self.script.next(dt)
    }
}
#[test]
fn every_glass_can_be_solved() {
    assert_eq!((turned(E, 1), turned(N, 1), turned(W, 1), turned(S, 1)), (N, W, S, E));
    let mut d = dice(1);
    for _ in 0..500 {
        let g = Glass::make(&mut d);
        assert!(g.lamps(g.lit()) < 3);
        let right = Glass { quarters: [0; 9], ..g };
        assert_eq!(right.lamps(right.lit()), 3);
        for m in g.open { let (_, k) = piece(m); assert!(k < 4 && m.count_ones() > 1); }
    }
}
