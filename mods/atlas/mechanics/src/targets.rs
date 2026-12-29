//! Click twelve: moths that flutter through the gallery, or the animals of the census, where an owl costs two.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const GOAL: i32 = 12;
const JAR: Vector2 = v2(2.9, -1.8);
struct Live { of: Gc<SpriteRenderer>, t: Gc<Transform>, at: Vector2, way: Vector2, owl: bool, clock: f32, shown: bool }
struct Caught { of: Gc<Transform>, from: Vector2, to: Vector2, t: f32, size: Vector3, order: i32 }
#[derive(Default)]
pub struct Targets { census: bool, torch: Gc<Transform>, back: Gc<SpriteRenderer>, live: Vec<Live>, caught: Vec<Caught>, says: Say, hits: i32, pause: f32, red: f32, errors: u32, #[cfg(feature = "play")] tap: f32 }
impl Targets {
    pub fn new(census: bool) -> Self { Targets { census, ..Default::default() } }
    fn spawn(&mut self, k: &Kit) {
        let root = k.root.get();
        if !self.census {
            let at = v2(roll(-3.0, 3.0), roll(-1.8, 1.9));
            let of = k.sprite(root, "task_moth.png", at, 4);
            grow(of.transform(), 0.8);
            return self.live.push(Live { of: Gc::new(of), t: Gc::new(of.transform()), at, way: to(roll(0.0, 360.0)) * 1.2, owl: false, clock: roll(0.0, 10.0), shown: true });
        }
        let (owl, side) = (Random::value() < 0.25, sign());
        let at = v2(side * 4.0, if owl { roll(0.6, 1.8) } else { roll(-1.9, 0.2) });
        let of = k.sprite(root, if owl { "task_owl.png" } else if sign() < 0.0 { "task_deer.png" } else { "task_boar.png" }, at, 3);
        of.transform().set_localScale(v3(-side * 0.8, 0.8, 1.0));
        of.set_enabled(false);
        self.live.push(Live { of: Gc::new(of), t: Gc::new(of.transform()), at, way: v2(-side * roll(1.6, 2.6), 0.0), owl, clock: 0.0, shown: false });
    }
}
impl Mechanic for Targets {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.back = Gc::new(k.sprite(root, if self.census { "task_clearing.png" } else { "task_gallery.png" }, Vector2::ZERO, 0));
        if !self.census {
            k.sprite(root, "task_jar.png", JAR, 2);
            self.torch = Gc::new(k.sprite(root, "task_torch.png", Vector2::ZERO, 6).transform());
        }
        self.says = Say::new(k.text(root, v2(-2.7, 2.15), &format!("0/{GOAL}"), 2.6, Color::WHITE, 7));
        for _ in 0..if self.census { 2 } else { 5 } { self.spawn(k); }
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.red > 0.0 { self.red = (self.red - i.dt * 2.0).max(0.0); self.back.set_color(Color::lerp(Color::WHITE, Color::rgb(1.0, 0.6, 0.6), self.red * 0.6)); }
        if !self.census { put_at(self.torch.get(), i.at, 6); }
        let census = self.census;
        self.live.retain_mut(|l| {
            let t = l.t.get();
            if census {
                l.at = l.at + l.way * i.dt;
                put_at(t, l.at, 3);
                let shown = l.at.x.abs() < 3.2;
                if core::mem::replace(&mut l.shown, shown) != shown { l.of.set_enabled(shown); }
                // it is away when it has crossed the clearing, not where it starts
                let away = l.at.x.abs() > 4.3;
                if away { UObject::Destroy(l.of.gameObject()); }
                return !away;
            }
            l.clock += i.dt;
            let x = to((l.clock * 3.1).sin() * 220.0 * i.dt);
            l.way = v2(l.way.x * x.x - l.way.y * x.y, l.way.x * x.y + l.way.y * x.x);
            l.at = l.at + l.way * i.dt;
            if l.at.x.abs() > 3.2 { l.way.x = -l.at.x.signum() * l.way.x.abs(); }
            if l.at.y > 2.1 || l.at.y < -2.0 { l.way.y = -l.at.y.signum() * l.way.y.abs(); }
            put_at(t, l.at, 4);
            aim(t, (l.clock * 20.0).sin() * 12.0);
            true
        });
        self.caught.retain_mut(|c| {
            c.t += i.dt / 0.45;
            if c.t >= 1.0 { UObject::Destroy(c.of.gameObject()); return false; }
            put_at(c.of.get(), Vector2::lerp(c.from, c.to, c.t), c.order);
            c.size = c.size * (1.0 - i.dt * 2.0);
            c.of.set_localScale(c.size);
            true
        });
        if self.done() { return; }
        self.pause -= i.dt;
        if self.pause <= 0.0 && self.live.len() < if census { 3 } else { 5 } { self.spawn(k); self.pause = if census { roll(0.4, 0.8) } else { 0.2 }; }
        if !i.pressed { return; }
        let near = self.live.iter().enumerate().map(|(n, l)| (n, l.at.distance(i.at))).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((n, _)) = near.filter(|n| n.1 < if census { 0.7 } else { 0.4 }) else { return };
        let l = self.live.remove(n);
        if l.owl { self.hits = (self.hits - 2).max(0); self.red = 1.0; self.errors += 1; UObject::Destroy(l.of.gameObject()); } else {
            self.hits += 1;
            let t = l.t.get();
            self.caught.push(Caught { order: if census { 3 } else { 4 }, from: l.at, to: if census { l.at + v2(0.0, 0.6) } else { JAR }, t: 0.0, size: t.localScale(), of: Gc::new(t) });
            games::visual(TaskTypes::ClearAsteroids);
        }
        self.says.number(self.hits as i64, || format!("{}/{GOAL}", self.hits));
    }
    fn progress(&self) -> f32 { self.hits as f32 / GOAL as f32 }
    fn done(&self) -> bool { self.hits >= GOAL }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.tap -= dt;
        let Some(l) = self.live.iter().find(|l| !l.owl && l.at.x.abs() < 3.1).filter(|_| self.tap <= 0.0) else { return (v2(0.0, 2.3), false) };
        self.tap = if self.census { 0.5 } else { 0.4 };
        (l.at + l.way * 0.02, true)
    }
}
