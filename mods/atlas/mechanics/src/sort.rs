//! Rubbish into the right bins; in the forest also into the compost, and the leaves off the grate into a bucket. Afterwards a lever empties the bins.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

struct Bin { key: &'static str, label: &'static str, items: &'static [&'static str] }
const fn bin(key: &'static str, label: &'static str, items: &'static [&'static str]) -> Bin { Bin { key, label, items } }
#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Museum, Forest, Park, Grate }
static MUSEUM: [Bin; 3] = [bin("paper", "PAPER", &["brochure", "ticket"]), bin("glass", "GLASS", &["bottle", "jar"]), bin("rest", "OTHER", &["wrapper", "apple"])];
static FOREST: [Bin; 2] = [bin("compost", "COMPOST", &["apple", "peel", "egg", "leaves"]), bin("sack", "PACKAGING", &["can", "carton", "wrapper"])];
static PARK: [Bin; 3] = [bin("food", "FOOD", &["popcorn", "candy", "hotdog"]), bin("recycle", "RECYCLING", &["cup", "can", "bottle"]), bin("paper", "PAPER", &["ticket", "brochure"])];
static GRATE: [Bin; 1] = [bin("compost", "BUCKET", &["leaves", "twig"])];
const HALF: Vector2 = v2(0.85, 1.1);

struct Item { of: Gc<Transform>, bin: usize, home: Vector2, gone: bool }
pub struct Sort { kind: Kind, items: Vec<Item>, bins: Vec<(Red, Vector2)>, drag: Option<(usize, Vector2)>, placed: usize, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Sort {
    pub fn new(kind: Kind) -> Self { Sort { kind, items: Vec::new(), bins: Vec::new(), drag: None, placed: 0, errors: 0, #[cfg(feature = "play")] script: Default::default() } }
    fn table(&self) -> &'static [Bin] { match self.kind { Kind::Museum => &MUSEUM, Kind::Forest => &FOREST, Kind::Park => &PARK, Kind::Grate => &GRATE } }
}
impl Mechanic for Sort {
    fn build(&mut self, k: &Kit) {
        let (root, bins, grate) = (k.root.get(), self.table(), self.kind == Kind::Grate);
        k.sprite(root, if grate || self.kind == Kind::Forest { "task_wald_panel.png" } else { "task_museum_panel.png" }, Vector2::ZERO, 0);
        if grate { k.sprite(root, "task_grate.png", v2(-0.8, 0.35), 1); }
        let gap = if bins.len() == 3 { 2.2 } else { 2.6 };
        for (n, b) in bins.iter().enumerate() {
            let c = if grate { v2(2.55, -1.2) } else { v2((n as f32 - (bins.len() - 1) as f32 / 2.0) * gap, -1.3) };
            self.bins.push((Red::new(k.sprite(root, &format!("task_bin_{}.png", b.key), c, 2), Color::rgb(1.0, 0.45, 0.45)), c));
            k.text(root, c + v2(0.0, -0.2), b.label, 1.8, Color::WHITE, 3);
        }
        // every bin gets something
        for i in 0..if grate { 6 } else { 4 } {
            let b = if i < bins.len() { i } else { pick(bins.len()) };
            let (x, y) = (i as f32, roll(-0.2, 0.2));
            let home = if grate { v2(-2.9 + (i % 3) as f32 * 1.1 + y, 1.0 - (i / 3) as f32 * 1.2 + roll(-0.2, 0.2)) } else { v2(-2.4 + x * 1.6 + y, 1.25 + roll(-0.3, 0.3)) };
            let t = k.sprite(root, &format!("task_trash_{}.png", bins[b].items[pick(bins[b].items.len())]), home, 4 + i as i32).transform();
            aim(t, roll(-35.0, 35.0));
            grow(t, 1.25);
            self.items.push(Item { of: Gc::new(t), bin: b, home, gone: false });
        }
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        for b in &mut self.bins { b.0.tick(i.dt); }
        if self.done() { return; }
        if i.pressed && self.drag.is_none() {
            let near = self.items.iter().enumerate().filter(|(_, t)| !t.gone).map(|(n, t)| (n, at(t.of.get()) - i.at)).min_by(|a, b| a.1.magnitude().total_cmp(&b.1.magnitude()));
            self.drag = near.filter(|n| n.1.magnitude() < 0.55);
        }
        let Some((n, off)) = self.drag else { return };
        let (it, p) = (&mut self.items[n], i.at + off);
        put(it.of.get(), p);
        if i.down { return; }
        self.drag = None;
        match self.bins.iter().rposition(|b| kit::within(p, b.1, HALF)) {
            Some(b) if b == it.bin => { UObject::Destroy(it.of.gameObject()); it.gone = true; self.placed += 1; }
            hit => { put(it.of.get(), it.home); if let Some(b) = hit { self.bins[b].0.hit(); self.errors += 1; } }
        }
    }
    fn progress(&self) -> f32 { self.placed as f32 / self.items.len().max(1) as f32 }
    fn done(&self) -> bool { self.placed > 0 && self.placed == self.items.len() }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for t in self.items.iter().filter(|t| !t.gone) { self.script.drag(t.home, self.bins[t.bin].1 + v2(0.0, 0.3), 0.4); } }
        self.script.next(dt)
    }
}

const NEED: f32 = 2.2;
const PIVOT: Vector2 = v2(-2.5, -1.6);
const BOX: Vector2 = v2(0.7, -0.4);
pub struct Lever { forest: bool, lever: Gc<Transform>, container: Gc<Transform>, says: Say, held: f32, angle: f32, clock: f32, done: bool }
impl Lever { pub fn new(forest: bool) -> Self { Lever { forest, lever: Gc::default(), container: Gc::default(), says: Say::default(), held: 0.0, angle: 0.0, clock: 0.0, done: false } } }
impl Mechanic for Lever {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, if self.forest { "task_wald_panel.png" } else { "task_museum_panel.png" }, Vector2::ZERO, 0);
        self.container = Gc::new(k.sprite(root, "task_container.png", BOX, 2).transform());
        self.lever = Gc::new(k.sprite_at(root, "task_lever.png", 100.0, PIVOT, 3, v2(0.5, 20.0 / 230.0)).transform());
        self.says = Say::new(k.text(root, v2(0.7, 1.7), "HOLD THE LEVER", 2.6, Color::WHITE, 4));
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.clock += i.dt;
        let holding = i.down && i.at.distance(PIVOT) < 2.6 && i.at.x < PIVOT.x + 1.4;
        let before = self.angle;
        self.angle = towards(self.angle, if holding { -40.0 } else { 0.0 }, 220.0 * i.dt);
        if self.angle != before { aim(self.lever.get(), self.angle); }
        if self.done { return; }
        let pulled = holding && self.angle <= -35.0;
        let shake = if pulled { v2((self.clock * 55.0).sin(), (self.clock * 43.0).cos()) * 0.05 } else { Vector2::ZERO };
        put(self.container.get(), BOX + shake);
        if !pulled { return; }
        self.held += i.dt;
        let percent = (self.progress() * 100.0).round() as i64;
        self.says.number(percent, || format!("{percent}%"));
        if self.held >= NEED { self.done = true; games::visual(TaskTypes::EmptyGarbage); }
    }
    fn progress(&self) -> f32 { (self.held / NEED).min(1.0) }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) { (PIVOT + v2(0.0, 1.9), self.clock > 0.06) }
}
