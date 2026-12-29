//! The reactor of Hollowmere in winter: two players keep the five seals of their circle free of ice, which creeps back.
use crate::shapes::*;
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const N: usize = 5;
const CIRCLE: Vector2 = v2(-0.55, -0.15);
const SPOTS: [Vector2; N] = [v2(0.0, 1.42), v2(0.95, 1.0), v2(0.95, -0.99), v2(-0.95, -0.99), v2(-0.95, 1.0)];
const FREE: f32 = 0.3;
/// Rubbing so far takes off all the ice.
const RUB: f32 = 0.99;
const SHINE: Color = Color::rgb(1.0, 0.72, 0.3);
fn spot(i: usize) -> Vector2 { CIRCLE + SPOTS[i] }
/// The place at the reactor. Whoever closes the window leaves it.
#[derive(Default)]
struct Seat { console: Option<i32>, taken: bool }
impl Seat {
    fn take(&mut self, on: bool) {
        if core::mem::replace(&mut self.taken, on) == on { return; }
        if let Some(c) = self.console { sabotage::update(SystemTypes::Reactor, if on { ADD_USER } else { REMOVE_USER } | c as u8 & CONSOLE_MASK); }
    }
}
impl Drop for Seat { fn drop(&mut self) { self.take(false); } }
struct Seal { ice: f32, grows: bool, cover: Gc<SpriteRenderer>, shown: f32, glow: Paint, rune: Paint }
#[derive(Default)]
pub struct Seals { seat: Seat, l: Vec<Seal>, heart: Paint, grace: f32, creeps: f32, held: f32, last: Option<Vector2>, clock: f32, bits: Bits, says: Say, status: Say, crumbs: Color, done: bool, leave: bool }
impl Seals {
    fn free(&self) -> usize { self.l.iter().filter(|s| s.ice < FREE).count() }
    fn show(&mut self) {
        let pulse = 0.85 + 0.15 * (self.clock * 6.0).sin();
        for s in &mut self.l {
            if core::mem::replace(&mut s.shown, s.ice) != s.ice {
                s.cover.set_color(Color::WHITE.alpha((s.ice * 1.25).min(1.0)));
                grow(s.cover.transform(), 0.55 + 0.45 * s.ice);
            }
            let free = s.ice < FREE;
            s.glow.set(SHINE.alpha(if free { 0.75 * pulse } else { 0.0 }));
            s.rune.set(if free { Color::rgb(1.0, 0.9, 0.6) } else { Color::rgb(0.35, 0.33, 0.38) });
        }
        self.heart.set(SHINE.alpha(if self.seat.taken || self.done { 0.45 * pulse } else { 0.0 }));
    }
}
impl Mechanic for Seals {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.seat.console = k.console;
        self.creeps = 1.4;
        self.crumbs = k.tint("#bits", Color::new(0.85, 0.95, 1.0, 0.9));
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_seals_circle.png", CIRCLE, 1);
        self.heart = Paint::new(glow(k, root, CIRCLE, 2.2, Color::CLEAR, 2));
        self.l = (0..N).map(|i| {
            let p = spot(i);
            let light = Paint::new(glow(k, root, p, 1.2, Color::CLEAR, 3));
            k.sprite(root, "task_seals_seal.png", p, 4);
            let rune = k.sprite(root, &format!("task_seals_rune{i}.png"), p, 5);
            grow(rune.transform(), 0.4);
            Seal { ice: 1.0, grows: false, cover: Gc::new(k.sprite(root, "task_seals_ice.png", p, 6)), shown: 1.0, glow: light, rune: Paint::new(rune) }
        }).collect();
        let t = k.text(root, v2(2.45, 0.1), "", 1.7, Color::WHITE, 8);
        t.set_enableWordWrapping(true);
        t.rectTransform().set_sizeDelta(v2(1.5, 1.2));
        self.status = Say::new(t);
        self.says = words(k, 2.12, 2.2, "RUB OFF THE ICE");
        self.show();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt, 2.5);
        let reactor = sabotage::system::<ReactorSystemType>(SystemTypes::Reactor).filter(|_| self.seat.console.is_some());
        if !self.done && !self.leave && reactor.is_some_and(|r| !r.IsActive()) {
            if self.seat.taken { self.done = true; } else { self.leave = true; }
            self.seat.take(false);
        }
        if self.done || self.leave { return self.show(); }
        self.creeps -= i.dt;
        if self.creeps <= 0.0 {
            self.creeps = roll(1.6, 2.6);
            let from = pick(N);
            if let Some(n) = (0..N).map(|n| (from + n) % N).find(|n| self.l[*n].ice < 0.05 && !self.l[*n].grows) { self.l[n].grows = true; }
        }
        let rubbed = self.last.filter(|_| i.down).map_or(0.0, |l| i.at.distance(l).min(0.25));
        self.last = i.down.then_some(i.at);
        for (n, s) in self.l.iter_mut().enumerate() {
            if s.grows { s.ice = (s.ice + 0.3 * i.dt).min(1.0); s.grows = s.ice < 1.0; }
            if rubbed <= 0.0 || s.ice <= 0.0 || i.at.distance(spot(n)) >= 0.42 { continue; }
            (s.ice, s.grows) = ((s.ice - rubbed / RUB).max(0.0), false);
            if Random::value() < rubbed * 6.0 { self.bits.add(spark(k, i.at, 0.05, self.crumbs, 9), i.at, 9, self.crumbs, v2(roll(-1.0, 1.0), roll(0.2, 1.1)), 0.45, 0.0); }
        }
        // a seal that freezes over for a moment does not count
        self.grace = if self.free() == N { 0.3 } else { self.grace - i.dt };
        let held = self.grace > 0.0;
        self.seat.take(held);
        self.held = if held { self.held + i.dt } else { 0.0 };
        self.done = self.seat.console.is_none() && self.held > 2.5;
        self.says.told(k, if held { "KEEP THE SEALS FREE" } else { "RUB OFF THE ICE" });
        self.status.told(k, if !held { "" } else if self.seat.console.is_none() || reactor.is_some_and(|r| r.UserCount() >= 2) { "HOLDING..." } else { "WAITING FOR PARTNER" });
        self.show();
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else if self.seat.taken { 0.5 + (self.held / 2.5).min(1.0) * 0.3 } else { self.free() as f32 / N as f32 * 0.45 } }
    fn done(&self) -> bool { self.done }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) {
        let t = self.clock;
        let worst = (0..N).filter(|n| self.l[*n].ice > 0.02).max_by(|a, b| self.l[*a].ice.total_cmp(&self.l[*b].ice));
        (worst.map_or(CIRCLE - v2(0.0, 0.2), |n| spot(n) + v2((t * 22.0).sin() * 0.22, (t * 15.0).cos() * 0.08)), t > 0.1)
    }
}
il2::on_test! {
    "atlas_seats" => |_| format!("{} at the reactor", sabotage::system::<ReactorSystemType>(SystemTypes::Reactor).map_or(-1, |r| r.UserCount()));
}
