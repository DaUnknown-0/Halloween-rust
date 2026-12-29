//! Feeding the plant: drop the meat into its mouth while it is open. It gets faster every time.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use games::Input;

const BITES: usize = 3;
const HEAD: Vector2 = v2(-1.0, 0.35);
const MOUTH: Vector2 = v2(-0.72, 0.35);
const PLATE: Vector2 = v2(2.2, -1.2);
const REST: Vector2 = v2(1.7, -0.58);
const STEM: Vector2 = v2(-1.0, -0.85);
const OPEN: [f32; BITES] = [1.15, 0.9, 0.7];
const SHUT: [f32; BITES] = [0.7, 0.6, 0.5];
const SNAPS: f32 = 0.12;
/// How far the mouth is open `t` seconds into its beat, and whether one can drop something in.
fn mouth(t: f32, beat: usize) -> (f32, bool) {
    let t = t - OPEN[beat];
    if t < 0.0 { return (1.0, true); }
    if t < SNAPS { return (1.0 - t / SNAPS, false); }
    let wide = ((t - SNAPS - SHUT[beat] + 0.15) / 0.15).clamp(0.0, 1.0);
    (wide, wide > 0.35)
}
#[derive(Default)]
pub struct Snap { stem: Thing, open: Thing, shut: Thing, tongs: Thing, meat: Thing, eaten: Vec<Thing>, neck: Stream, head: Head, at: Vector2, holds: bool, bites: usize, beat: f32, jolt: f32, chews: f32, clock: f32, errors: u32, #[cfg(feature = "play")] pause: f32, #[cfg(feature = "play")] goes: bool }
impl Mechanic for Snap {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, WALD, "task_snap_scene.png", "DROP IT IN WHILE IT IS OPEN");
        shadow(k, root, STEM + v2(0.04, -0.92), 1.0, 0.18, 2, 0.35);
        self.stem = thing(k, "task_snap_stem.png", STEM, 3);
        self.neck = Stream::new(k, Color::rgb(0.36, 0.66, 0.2), 0.13, 3, 8);
        self.neck.on(true);
        self.open = thing(k, "task_snap_head_open.png", HEAD, 5);
        self.shut = thing(k, "task_snap_head_shut.png", HEAD, 5).hidden();
        for h in [&self.open, &self.shut] { h.r().set_flipX(true); }
        k.sprite(root, "task_snap_plate.png", PLATE, 2);
        thing(k, "task_snap_meat.png", PLATE + v2(0.0, 0.12), 3).grow(0.9);
        self.at = REST;
        self.meat = thing(k, "task_snap_meat.png", REST, 9).hidden();
        self.tongs = held(k, root, "task_snap_tongs.png", REST, 10, v2(0.05, 0.2));
        plate_of(k, root, v2(2.2, 1.42), v2(2.0, 0.5), Color::new(0.2, 0.16, 0.14, 0.55), 3, Form::soft(0.2));
        self.eaten = (0..BITES).map(|i| { let mut m = thing(k, "task_snap_meat.png", v2(1.6 + i as f32 * 0.6, 1.5), 4); m.grow(0.6); m.paint(Color::new(0.25, 0.25, 0.25, 0.6)); m }).collect();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let done = self.done();
        let beat = self.bites.min(BITES - 1);
        self.clock += i.dt;
        less(&mut self.jolt, i.dt * 2.2);
        less(&mut self.chews, i.dt * 1.6);
        self.head.tick(k, i.dt, if done { "FED AND HAPPY" } else { "DROP IT IN WHILE IT IS OPEN" });
        let chews = self.chews > 0.0;
        if !chews { self.beat = (self.beat + i.dt) % (OPEN[beat] + SNAPS + SHUT[beat]); }
        let (wide, free) = if done || chews { (0.0, false) } else { mouth(self.beat, beat) };
        let shows = wide > 0.35;
        self.open.on(shows);
        self.shut.on(!shows);
        let at = HEAD + v2(if wide > 0.0 { -0.12 * (1.0 - wide) } else { 0.0 }, if chews { (self.clock * 14.0).sin().abs() * 0.06 } else { (self.clock * 2.0).sin() * 0.03 });
        self.open.put(at);
        self.shut.put(at);
        let j = shake(self.jolt, self.clock, 0.12);
        self.stem.put(STEM + j * 0.5);
        let (from, to) = (self.stem.at() + v2(0.01, 0.06), at + v2(-0.3, if shows { -0.56 } else { -0.38 }));
        let bend = v2(from.x - 0.18, (from.y + to.y) * 0.5);
        self.neck.draw(|k| from * (1.0 - k) * (1.0 - k) + bend * 2.0 * (1.0 - k) * k + to * k * k);
        if i.pressed && !done && kit::within(i.at, PLATE + v2(0.0, 0.1), v2(0.8, 0.45)) { self.holds = true; }
        self.holds &= !done;
        self.at = if self.holds { i.at } else { Vector2::lerp(self.at, REST, i.dt * 8.0) };
        let inside = self.holds && self.at.distance(MOUTH) < 0.55;
        // while it chews, one may wait with the next piece beside the closed mouth
        if inside && !free && wide < 0.6 && !chews {
            self.errors += 1;
            (self.jolt, self.holds) = (1.0, false);
            self.at = self.at + v2(1.4, 0.2);
            self.head.note(k, "TOO SLOW! IT SNAPPED", 1.3);
        }
        if self.holds && !i.down {
            self.holds = false;
            if inside && free {
                let m = &mut self.eaten[self.bites];
                m.paint(Color::WHITE);
                m.grow(0.75);
                self.bites += 1;
                self.chews = 1.0;
                self.beat = OPEN[self.bites.min(BITES - 1)] + SNAPS;
                if !self.done() { self.head.note(k, "FASTER NOW", 1.0); }
            }
        }
        self.meat.on(self.holds);
        self.tongs.put(self.at + j);
        self.tongs.aim(if self.holds { 8.0 } else { 0.0 });
        self.meat.put(self.at + j + v2(0.02, -0.06));
    }
    fn progress(&self) -> f32 { self.bites as f32 / BITES as f32 }
    fn done(&self) -> bool { self.bites >= BITES }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.pause += dt;
        if self.pause < 0.4 { return (self.at, false); }
        if !self.holds { self.goes = false; return (PLATE + v2(0.0, 0.1), self.pause % 0.2 < 0.1); }
        let wait = MOUTH + v2(1.2, 0.1);
        self.goes |= self.at.distance(wait) < 0.05 && self.chews <= 0.0 && self.beat < 0.08;
        if !self.goes { return (self.at.move_towards(wait, dt * 8.0), true); }
        if self.at.distance(MOUTH) < 0.15 { self.pause = 0.0; return (MOUTH, false); }
        (self.at.move_towards(MOUTH, dt * 14.0), true)
    }
}
#[test]
fn it_opens_and_snaps() {
    for b in 0..BITES {
        assert_eq!(mouth(0.1, b), (1.0, true));
        assert!(!mouth(OPEN[b] + 0.02, b).1, "closing");
        assert_eq!(mouth(OPEN[b] + SNAPS + 0.1, b), (0.0, false));
        assert!(mouth(OPEN[b] + SNAPS + SHUT[b] - 0.01, b).1, "nearly open again");
    }
}
