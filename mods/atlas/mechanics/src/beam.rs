//! Museum: turn the mirrors until the laser touches every lamp. In the carnival the searchlights.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const COLS: usize = 5;
const ROWS: usize = 4;
const CELL: f32 = 0.95;
/// Lamps the beam has to touch.
const LAMPS: usize = 4;
fn cell(i: usize) -> Vector2 { v2(-1.6 + (i % COLS) as f32 * CELL, 1.45 - (i / COLS) as f32 * CELL) }
/// Direction: right, down as columns and rows.
type Way = (i32, i32);
fn on(i: usize, (x, y): Way) -> Option<usize> {
    let (c, r) = ((i % COLS) as i32 + x, (i / COLS) as i32 + y);
    ((0..COLS as i32).contains(&c) && (0..ROWS as i32).contains(&r)).then_some((r * COLS as i32 + c) as usize)
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Mirror { at: usize, slash: bool, right: bool }
#[derive(Default, Clone)]
struct Vault { from: usize, mirrors: Vec<Mirror>, lamps: Vec<usize> }
impl Vault {
    fn make(pick: &mut dyn FnMut(usize) -> usize) -> Vault {
        'again: loop {
            let mut v = Vault { from: pick(ROWS) * COLS, ..Vault::default() };
            let (mut at, mut way) = (Some(v.from), (1, 0));
            let (mut path, mut used) = (Vec::new(), [false; COLS * ROWS]);
            for _ in 0..3 {
                for _ in 0..1 + pick(2) {
                    let Some(i) = at.filter(|i| !used[*i]) else { continue 'again };
                    used[i] = true;
                    path.push(i);
                    at = on(i, way);
                }
                let Some(i) = at.filter(|i| !used[*i]) else { continue 'again };
                used[i] = true;
                let next = if way.1 == 0 { (0, if pick(2) == 0 { -1 } else { 1 }) } else { (1, 0) };
                let slash = next == turned(way, true);
                v.mirrors.push(Mirror { at: i, slash, right: slash });
                way = next;
                at = on(i, way);
            }
            while let Some(i) = at.filter(|i| !used[*i]) { used[i] = true; path.push(i); at = on(i, way); }
            if path.len() < 5 { continue; }
            // not the first field: the beam always touches that one
            path.remove(0);
            for _ in 0..LAMPS { v.lamps.push(path.swap_remove(pick(path.len()))); }
            for m in &mut v.mirrors { m.slash ^= pick(10) < 7; }
            if v.mirrors.iter().filter(|m| m.slash != m.right).count() < 2 { for m in &mut v.mirrors[..2] { m.slash = !m.right; } }
            // the wrong way may be right as well
            if v.hits(&v.trace().1) < LAMPS { return v; }
        }
    }
    /// The corners of the beam and the fields it touches.
    fn trace(&self) -> (Vec<Vector2>, [bool; COLS * ROWS]) {
        let mut points = vec![cell(self.from) - v2(CELL * 0.7, 0.0)];
        let mut lit = [false; COLS * ROWS];
        let (mut i, mut way) = (self.from, (1, 0));
        for _ in 0..40 {
            lit[i] = true;
            if let Some(m) = self.mirrors.iter().find(|m| m.at == i) { points.push(cell(i)); way = turned(way, m.slash); }
            let Some(n) = on(i, way) else { points.push(cell(i) + v2(way.0 as f32, -way.1 as f32) * (CELL * 0.5)); break };
            i = n;
        }
        (points, lit)
    }
    fn hits(&self, lit: &[bool]) -> usize { self.lamps.iter().filter(|l| lit[**l]).count() }
}
fn turned((x, y): Way, slash: bool) -> Way { if slash { (-y, -x) } else { (y, x) } }

#[derive(Default)]
pub struct Beam { v: Vault, mirrors: Vec<Gc<Transform>>, lamps: Vec<Gc<SpriteRenderer>>, beam: Gc<LineRenderer>, hit: usize, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Beam {
    fn shine(&mut self, k: &Kit) {
        let (points, lit) = self.v.trace();
        self.beam.set_positionCount(points.len() as i32);
        for (i, p) in points.iter().enumerate() { kit::point(self.beam.get(), i as i32, *p, 5); }
        self.hit = self.v.hits(&lit);
        for (r, i) in self.lamps.iter().zip(&self.v.lamps) { r.set_sprite(k.picture(if lit[*i] { "task_lamp_on.png" } else { "task_lamp_off.png" })); }
        for (t, m) in self.mirrors.iter().zip(&self.v.mirrors) { aim(t.get(), if m.slash { 0.0 } else { 90.0 }); }
    }
}
impl Mechanic for Beam {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let part = |file: &str, p: Vector2, order: i32, by: f32| { let r = k.sprite(root, file, p, order); grow(r.transform(), by); r };
        k.sprite(root, "task_steel_panel.png", Vector2::ZERO, 0);
        for i in 0..COLS * ROWS { k.rect(root, cell(i), Vector2::ONE * (CELL - 0.06), Color::rgb(0.2, 0.22, 0.27), 1); }
        self.v = Vault::make(&mut pick);
        part("task_emitter.png", cell(self.v.from) - v2(CELL * 1.05, 0.0), 3, 0.8);
        self.lamps = self.v.lamps.iter().map(|i| Gc::new(part("task_lamp_off.png", cell(*i), 3, 0.6))).collect();
        self.mirrors = self.v.mirrors.iter().map(|m| Gc::new(part("task_mirror.png", cell(m.at), 4, 0.8).transform())).collect();
        let (color, width) = if k.map.key == "park" { (Color::new(1.0, 0.88, 0.45, 0.9), 0.11) } else { (Color::new(1.0, 0.2, 0.2, 0.9), 0.07) };
        self.beam = Gc::new(k.line(root, color, width, 5, 2));
        self.shine(k);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.done || !i.pressed { return; }
        let Some(m) = self.v.mirrors.iter_mut().find(|m| kit::within(i.at, cell(m.at), Vector2::ONE * (CELL / 2.0))) else { return };
        m.slash = !m.slash;
        self.shine(k);
        if self.hit == LAMPS { self.done = true; games::visual(TaskTypes::PrimeShields); }
    }
    fn progress(&self) -> f32 { self.hit as f32 / LAMPS as f32 }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for m in self.v.mirrors.iter().filter(|m| m.slash != m.right) { self.script.tap(cell(m.at)); } self.script.wait(Vector2::ZERO, 0.3); }
        self.script.next(dt)
    }
}
#[test]
fn every_vault_can_be_solved() {
    let mut d = dice(9);
    for _ in 0..500 {
        let mut v = Vault::make(&mut d);
        assert_eq!((v.lamps.len(), v.mirrors.len()), (LAMPS, 3));
        assert!(v.hits(&v.trace().1) < LAMPS);
        for m in &mut v.mirrors { m.slash = m.right; }
        assert_eq!(v.hits(&v.trace().1), LAMPS);
    }
}
