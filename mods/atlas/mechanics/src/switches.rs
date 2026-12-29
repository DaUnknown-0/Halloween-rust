//! The lights of our maps: blown fuses in the museum, tripped breakers in the forest. Everybody works on the same five.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const N: usize = 5;
const SPARE: Vector2 = v2(2.8, -1.3);
fn slot(i: usize) -> Vector2 { v2(-2.6 + i as f32 * 1.15, -0.2) }
#[derive(Default)]
pub struct Switches { forest: bool, parts: Vec<(Gc<SpriteRenderer>, Gc<SpriteRenderer>, f32)>, /** without a ship */ own: (u8, u8), shown: Option<u8>, wrong: u8, spare: Gc<Transform>, lever: Option<(usize, f32)>, drag: bool, #[cfg(feature = "play")] script: kit::Script }
impl Switches {
    pub fn new(forest: bool) -> Self { Switches { forest, wrong: 0xFF, ..Default::default() } }
    /// How they stand and how they should.
    fn now(&self) -> (u8, u8) { sabotage::system::<SwitchSystem>(SystemTypes::Electrical).map_or(self.own, |s| (s.ActualSwitches(), s.ExpectedSwitches())) }
    fn flip(&mut self, i: usize) { if sabotage::system::<SwitchSystem>(SystemTypes::Electrical).is_some() { sabotage::update(SystemTypes::Electrical, i as u8); } else { self.own.0 ^= 1 << i; } }
}
impl Mechanic for Switches {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let want = pick(32) as u8;
        self.own = ((want + 1 + pick(31) as u8) % 32, want);
        k.sprite(root, if self.forest { "task_wald_panel.png" } else { "task_steel_panel.png" }, Vector2::ZERO, 0);
        for p in (0..N).map(slot) {
            let part;
            if self.forest {
                grow(k.sprite(root, "task_switch_plate.png", p, 1).transform(), 0.55);
                part = k.sprite_at(root, "task_switch_lever.png", 100.0, p, 2, v2(0.5, 10.0 / 150.0));
                grow(part.transform(), 0.55);
            } else {
                k.rect(root, p, v2(0.8, 1.2), Color::rgb(0.12, 0.13, 0.15), 1);
                part = k.sprite(root, "task_fuse_ok.png", p, 2);
            }
            let lamp = k.sprite(root, "task_lamp_off.png", p + v2(0.0, 1.25), 2);
            grow(lamp.transform(), 0.55);
            self.parts.push((Gc::new(part), Gc::new(lamp), 0.0));
        }
        if !self.forest {
            self.spare = Gc::new(k.sprite(root, "task_fuse_new.png", SPARE, 5).transform());
            k.text(root, SPARE + v2(0.0, 0.75), "SPARES", 1.6, Color::WHITE, 3);
        }
        k.text(root, v2(0.0, 2.15), if self.forest { "RESET THE BREAKERS" } else { "REPLACE THE BLOWN FUSES" }, 2.2, Color::WHITE, 3);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let (now, want) = self.now();
        self.wrong = (now ^ want) & 31;
        if self.shown.replace(self.wrong) != Some(self.wrong) {
            for (n, (part, lamp, _)) in self.parts.iter().enumerate() {
                let ok = self.wrong >> n & 1 == 0;
                lamp.set_sprite(k.picture(if ok { "task_lamp_on.png" } else { "task_lamp_off.png" }));
                if !self.forest { part.set_sprite(k.picture(if ok { "task_fuse_ok.png" } else { "task_fuse_dead.png" })); }
            }
        }
        if self.forest {
            for (n, (part, _, a)) in self.parts.iter_mut().enumerate() {
                let to = if now >> n & 1 == 1 { 0.0 } else { 180.0 };
                if *a != to { *a = towards(*a, to, 900.0 * i.dt); aim(part.transform(), *a); }
            }
        }
        if self.done() { return; }
        if self.forest {
            if i.pressed { self.lever = (0..N).find(|n| kit::within(i.at, slot(*n), v2(0.45, 0.9))).map(|n| (n, i.at.y)); }
            if !i.down { self.lever = None; }
            let Some((n, y)) = self.lever.filter(|l| (i.at.y - l.1).abs() > 0.45) else { return };
            self.lever = None;
            if (i.at.y > y) != (now >> n & 1 == 1) { self.flip(n); }
            return;
        }
        self.drag |= i.pressed && i.at.distance(SPARE) < 0.55;
        if !self.drag { return; }
        put(self.spare.get(), i.at);
        if i.down { return; }
        self.drag = false;
        put(self.spare.get(), SPARE);
        if let Some(n) = (0..N).find(|n| self.wrong >> n & 1 == 1 && i.at.distance(slot(*n)) < 0.55) { self.flip(n); }
    }
    fn progress(&self) -> f32 { 1.0 - self.wrong.count_ones().min(5) as f32 / N as f32 }
    fn done(&self) -> bool { self.wrong == 0 }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            for n in (0..N).filter(|n| self.wrong >> n & 1 == 1) {
                let up = if self.now().0 >> n & 1 == 1 { -0.8 } else { 0.8 };
                if self.forest { self.script.drag(slot(n), slot(n) + v2(0.0, up), 0.2); } else { self.script.drag(SPARE, slot(n), 0.3); }
            }
            self.script.wait(Vector2::ZERO, 0.2);
        }
        self.script.next(dt)
    }
}
