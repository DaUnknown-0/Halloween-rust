//! Museum: three rings of a tomb door. Each click turns one ring by an eighth and the next smaller one with it.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const MIDDLE: Vector2 = v2(0.0, -0.1);
const BANDS: [(f32, f32); 3] = [(1.55, 2.1), (1.0, 1.54), (0.45, 0.99)];
fn click(at: &mut [u8; 3], ring: usize) { at[ring] = (at[ring] + 1) % 8; if ring < 2 { at[ring + 1] = (at[ring + 1] + 1) % 8; } }
fn start(pick: &mut dyn FnMut(usize) -> usize) -> [u8; 3] { loop { let l = [0; 3].map(|_| pick(8) as u8); if l.iter().sum::<u8>() >= 6 { return l; } } }
/// Which rings to click, from the outer one inwards.
#[cfg(any(test, feature = "play"))]
fn solve(mut at: [u8; 3]) -> Vec<usize> { let mut l = Vec::new(); for i in 0..3 { while at[i] != 0 { click(&mut at, i); l.push(i); } } l }

#[derive(Default)]
pub struct Tomb { rings: Vec<Gc<SpriteRenderer>>, at: [u8; 3], shown: [f32; 3], #[cfg(feature = "play")] script: kit::Script }
impl Tomb { fn tint(&self) { for (r, p) in self.rings.iter().zip(self.at) { r.set_color(if p == 0 { Color::rgb(1.0, 0.95, 0.75) } else { Color::WHITE }); } } }
impl Mechanic for Tomb {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let part = |file: &str, p: Vector2, order: i32, by: f32| { let r = k.sprite(root, file, p, order); grow(r.transform(), by); r };
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        self.rings = (0..3).map(|i| Gc::new(part(&format!("task_tomb_ring{i}.png"), MIDDLE, 1 + i, 0.8))).collect();
        part("task_tomb_center.png", MIDDLE, 4, 0.8);
        part("task_tomb_marker.png", MIDDLE + v2(0.0, 2.25), 5, 0.7);
        self.at = start(&mut pick);
        self.shown = self.at.map(|p| p as f32 * -45.0);
        for (r, a) in self.rings.iter().zip(self.shown) { aim(r.transform(), a); }
        self.tint();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        for n in 0..3 {
            let to = self.at[n] as f32 * -45.0;
            if self.shown[n] != to { self.shown[n] = turn_to(self.shown[n], to, 360.0 * i.dt); aim(self.rings[n].transform(), self.shown[n]); }
        }
        if self.done() || !i.pressed { return; }
        let d = i.at.distance(MIDDLE);
        if let Some(n) = BANDS.iter().position(|b| (b.0..=b.1).contains(&d)) { click(&mut self.at, n); self.tint(); }
    }
    fn progress(&self) -> f32 { self.at.iter().filter(|p| **p == 0).count() as f32 / 3.0 }
    fn done(&self) -> bool { self.at == [0; 3] }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for n in solve(self.at) { let r = (BANDS[n].0 + BANDS[n].1) / 2.0; self.script.tap(MIDDLE + v2(r, r) * 0.7).wait(MIDDLE, 0.12); } }
        self.script.next(dt)
    }
}
#[test]
fn opens() {
    let mut d = dice(3);
    for _ in 0..200 { let mut at = start(&mut d); for n in solve(at) { click(&mut at, n); } assert_eq!(at, [0; 3]); }
}
