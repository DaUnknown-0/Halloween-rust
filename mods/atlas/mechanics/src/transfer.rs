//! Copying: find the right track or photo and load it, then carry the device to its dock and send it.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const LONG: f32 = 6.5;
const HOME: Vector2 = v2(-2.2, 0.3);
const HALF: Vector2 = v2(0.9, 0.7);
static ICONS: [&str; 5] = ["dino", "mummy", "planet", "gem", "painting"];
struct Choice { at: Vector2, red: Red, right: bool }
#[derive(Default)]
pub struct Transfer { forest: bool, l: Vec<Choice>, item: Gc<Transform>, slot: Vector2, drag: bool, runs: Option<f32>, bar: Gc<Transform>, says: Say, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Transfer {
    pub fn new(forest: bool) -> Self { Transfer { forest, ..Default::default() } }
    fn choice(&mut self, r: SpriteRenderer, at: Vector2, right: bool) { self.l.push(Choice { at, red: Red::new(r, Color::rgb(1.0, 0.5, 0.5)), right }); }
}
/// The exhibit and two others, in a random order.
fn tracks(right: usize, pick: &mut dyn FnMut(usize) -> usize) -> [usize; 3] {
    let mut l: Vec<usize> = (0..ICONS.len()).filter(|i| *i != right).collect();
    shuffle(&mut l, pick);
    let mut l = [right, l[0], l[1]];
    shuffle(&mut l, pick);
    l
}
impl Mechanic for Transfer {
    fn build(&mut self, k: &Kit) {
        let (root, forest) = (k.root.get(), self.forest);
        k.sprite(root, if forest { "task_wald_panel.png" } else { "task_museum_panel.png" }, Vector2::ZERO, 0);
        k.rect(root, v2(0.0, -2.0), v2(5.2, 0.3), Color::rgb(0.15, 0.15, 0.18), 2);
        self.bar = Gc::new(k.rect(root, v2(-2.6, -2.0), v2(0.01, 0.24), Color::rgb(0.35, 0.85, 0.45), 3).transform());
        let says = match (k.step == 0, forest) { (true, true) => "FIND THE ANIMAL", (true, false) => "PICK THE MATCHING TRACK", (false, true) => "INSERT THE SD CARD", (false, false) => "DOCK THE AUDIO GUIDE" };
        self.says = Say::new(k.text(root, v2(0.0, 2.1), says, 2.4, Color::WHITE, 4));
        if k.step != 0 {
            self.slot = v2(1.6, if forest { -0.15 } else { -0.5 });
            k.sprite(root, if forest { "task_pc.png" } else { "task_dock.png" }, if forest { v2(1.6, 0.6) } else { self.slot }, 1);
            self.item = Gc::new(k.sprite(root, if forest { "task_sdcard.png" } else { "task_audioguide.png" }, HOME, 4).transform());
        } else if forest {
            let animal = pick(6);
            for i in 0..6 {
                let at = v2(-2.2 + (i % 3) as f32 * 2.2, 0.9 - (i / 3) as f32 * 1.65);
                self.choice(k.sprite(root, "task_photo.png", at, 2), at, i == animal);
                if i != animal { continue; }
                let d = k.sprite(root, "task_deer.png", at + v2(roll(-0.4, 0.4), -0.15), 3);
                grow(d.transform(), 0.45);
                d.set_color(Color::rgb(0.75, 0.85, 0.75));
            }
        } else {
            let icon = |n: usize, at: Vector2| k.sprite(root, &format!("task_icon_{}.png", ICONS[n]), at, 2);
            let right = pick(ICONS.len());
            k.text(root, v2(-2.5, 1.55), "EXHIBIT", 1.8, Color::WHITE, 3);
            icon(right, v2(-2.5, 0.6));
            for (i, n) in tracks(right, &mut pick).into_iter().enumerate() {
                let at = v2(-0.4 + i as f32 * 1.45, 0.4);
                k.text(root, at - v2(0.0, 0.8), &format!("TRACK {}", i + 1), 1.6, Color::WHITE, 3);
                self.choice(icon(n, at), at, n == right);
            }
        }
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        for c in &mut self.l { c.red.tick(i.dt); }
        if let Some(t) = &mut self.runs {
            *t = (*t + i.dt).min(LONG);
            let w = (5.2 * *t / LONG).max(0.01);
            self.bar.set_localScale(v3(w / 0.16, 0.24 / 0.16, 1.0));
            put(self.bar.get(), v2(-2.6 + w / 2.0, -2.0));
            return;
        }
        if self.l.is_empty() {
            self.drag |= i.pressed && i.at.distance(HOME) < 0.6;
            if !self.drag { return; }
            put(self.item.get(), i.at);
            if i.down { return; }
            self.drag = false;
            if i.at.distance(self.slot) >= 0.7 { return put(self.item.get(), HOME); }
            put(self.item.get(), self.slot + v2(0.0, if self.forest { -0.2 } else { 0.4 }));
            self.says.words("UPLOADING");
        } else {
            if !i.pressed || !self.l.iter().any(|c| c.right && kit::within(i.at, c.at, HALF)) {
                if i.pressed && self.l.iter().any(|c| kit::within(i.at, c.at, HALF)) { self.errors += 1; for c in self.l.iter_mut().filter(|c| !c.right) { c.red.hit(); } }
                return;
            }
            self.says.told(k, if self.forest { "COPYING" } else { "DOWNLOADING" });
        }
        self.runs = Some(0.0);
    }
    fn progress(&self) -> f32 { self.runs.map_or(0.0, |t| 0.5 + 0.5 * t / LONG) }
    fn done(&self) -> bool { self.runs == Some(LONG) }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            match self.l.iter().find(|c| c.right) { Some(c) => self.script.tap(c.at), None => self.script.drag(HOME, self.slot, 0.45) };
            self.script.wait(Vector2::ZERO, LONG + 1.0);
        }
        self.script.next(dt)
    }
}
#[test]
fn right_track_is_there() { let mut d = dice(2); for n in 0..50 { let l = tracks(n % 5, &mut d); assert!(l.contains(&(n % 5)) && l[0] != l[1] && l[1] != l[2] && l[0] != l[2]); } }
