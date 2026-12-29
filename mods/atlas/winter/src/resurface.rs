//! Drive the ice machine over the scratched rink. It follows the mouse, heavily.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const W: i32 = 232;
const H: i32 = 144;
const PPU: f32 = 40.0;
const CORNER: f32 = 0.9;
const RADIUS: f32 = 0.5;
const SPEED: f32 = 3.4;
const GOAL: f32 = 0.9;
const RINK: Vector2 = v2(0.0, -0.15);
/// Half the size of the rink.
const HALF: Vector2 = v2(W as f32 / PPU / 2.0, H as f32 / PPU / 2.0);
const TRAIL: usize = 28;
/// Dots fainter than this are no scratches.
const SEEN: u8 = 40;
fn on_ice(p: Vector2) -> bool {
    let a = v2(p.x.abs(), p.y.abs());
    let c = a - HALF + v2(CORNER, CORNER);
    a.x <= HALF.x && a.y <= HALF.y && (c.x <= 0.0 || c.y <= 0.0 || c.sqr_magnitude() <= CORNER * CORNER)
}
fn place(n: i32) -> Vector2 { v2((n % W) as f32 + 0.5, (n / W) as f32 + 0.5) / PPU - HALF }
fn scratch(dots: &mut [[u8; 4]], pick: &mut dyn FnMut(usize) -> usize) {
    for (n, d) in dots.iter_mut().enumerate() { let g = 214 + pick(22) as u8; *d = if on_ice(place(n as i32)) { [g, g + 8, 255, 150 + pick(30) as u8] } else { [0; 4] }; }
    for _ in 0..70 {
        let (from, mut a, long, bend) = (v2(pick(W as usize) as f32, pick(H as usize) as f32), pick(628) as f32 / 100.0, 12 + pick(40), (pick(100) as f32 / 100.0 - 0.5) * 0.04);
        for n in 0..long {
            a += bend;
            let p = from + v2(a.cos(), a.sin()) * n as f32;
            if p.x < 0.0 || p.y < 0.0 || p.x >= W as f32 || p.y >= H as f32 { break; }
            let d = &mut dots[(p.y as i32 * W + p.x as i32) as usize];
            if d[3] > 0 { *d = [250, 252, 255, 235]; }
        }
    }
}
/// How many scratched dots are gone.
fn smoothen(dots: &mut [[u8; 4]], at: Vector2) -> usize {
    let (c, r) = ((at + HALF) * PPU, RADIUS * PPU);
    let mut n = 0;
    for y in ((c.y - r) as i32).max(0)..=((c.y + r) as i32).min(H - 1) {
        for x in ((c.x - r) as i32).max(0)..=((c.x + r) as i32).min(W - 1) {
            let a = &mut dots[(y * W + x) as usize][3];
            if *a == 0 || (v2(x as f32, y as f32) - c).sqr_magnitude() > r * r { continue; }
            if *a > SEEN { n += 1; }
            *a = 0;
        }
    }
    n
}
/// The machine, seen from the middle of the rink.
#[derive(Default)]
struct Machine { at: Vector2, speed: Vector2, heading: f32 }
impl Machine {
    fn steer(&mut self, to: Vector2, dt: f32) {
        let d = to - self.at;
        let want = if d.magnitude() > 0.05 { d.normalized() * (d.magnitude() * 2.8).min(SPEED) } else { Vector2::ZERO };
        self.speed = Vector2::lerp(self.speed, want, dt * 2.4);
    }
    fn roll(&mut self, dt: f32) {
        self.at = self.at + self.speed * dt;
        let edge = HALF - v2(0.25, 0.25);
        if self.at.x.abs() > edge.x { self.at.x = edge.x * self.at.x.signum(); self.speed.x = 0.0; }
        if self.at.y.abs() > edge.y { self.at.y = edge.y * self.at.y.signum(); self.speed.y = 0.0; }
        if self.speed.sqr_magnitude() > 0.04 { self.heading = turn_to(self.heading, angle(self.speed), dt * 240.0); }
    }
    /// Where its picture is: never over the boards, although it smoothens up to them.
    fn shown(&self) -> Vector2 {
        let d = to(self.heading);
        let (c, s) = (d.x.abs(), d.y.abs());
        let edge = HALF - v2(0.08 + c * 0.72 + s * 0.42, 0.08 + s * 0.72 + c * 0.42);
        let p = v2(self.at.x.clamp(-edge.x, edge.x), self.at.y.clamp(-edge.y, edge.y));
        let inner = HALF - v2(CORNER, CORNER);
        let q = v2(p.x.abs(), p.y.abs()) - inner;
        if q.x <= 0.0 || q.y <= 0.0 || q.magnitude() <= CORNER - 0.6 { return p; }
        let q = inner + q.normalized() * (CORNER - 0.6);
        v2(q.x * p.x.signum(), q.y * p.y.signum())
    }
}
#[derive(Default)]
pub struct Resurface { m: Machine, tex: Gc<Texture2D>, all: usize, left: usize, machine: Thing, line: Gc<LineRenderer>, trail: Vec<Vector2>, trail_in: f32, sparkle: Puffs, head: Head, since: f32, #[cfg(feature = "play")] lane: usize, #[cfg(feature = "play")] goal: Option<Vector2> }
impl Mechanic for Resurface {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.head = Head::new(k, MUSEUM, "", "DRIVE OVER THE SCRATCHED ICE");
        k.sprite(root, "task_resurface_rink.png", RINK, 1);
        let t = k.temp(Texture2D::new_Int32_Int32_TextureFormat_Boolean(W, H, TextureFormat::RGBA32, false));
        t.set_filterMode(FilterMode::Bilinear);
        t.set_wrapMode(TextureWrapMode::Clamp);
        self.tex = Gc::new(t);
        self.m.at = v2(-2.2, 1.2);
        if let Some(d) = dots(t) {
            scratch(d, &mut dice(pick(1 << 30) as u32));
            self.all = d.iter().filter(|d| d[3] > SEEN).count();
            self.left = self.all - smoothen(d, self.m.at);
        }
        t.Apply_Boolean(false);
        k.show(root, "ice", k.temp(art::cut(t, art::whole(t), MIDDLE, PPU)), RINK, 2);
        let at = RINK + self.m.at;
        self.trail = vec![at; TRAIL];
        let l = stroke(k, &self.trail, Color::new(0.55, 0.8, 1.0, 0.45), 0.7, 3);
        l.set_endColor(Color::new(0.55, 0.8, 1.0, 0.0));
        l.set_endWidth(0.4);
        self.line = Gc::new(l);
        self.machine = thing(k, "task_resurface_machine.png", at, 5);
        shadow(k, self.machine.o(), v2(0.06, -0.08), 1.5, 0.9, 4, 0.3);
        self.sparkle = puffs(k, 16, Color::WHITE.alpha(0.9), 6, RINK, [2.6, 0.2, 0.12, 0.0]);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let done = self.done();
        self.sparkle.tick(i.dt);
        self.head.tick(k, i.dt, if done { "SMOOTH AS GLASS" } else { "DRIVE OVER THE SCRATCHED ICE" });
        if done {
            self.since += i.dt;
            self.m.speed = Vector2::lerp(self.m.speed, Vector2::ZERO, i.dt * 3.0);
            (self.sparkle.from, self.sparkle.rate) = (RINK + v2(0.0, roll(-1.4, 1.4)), if self.since < 0.8 { 25.0 } else { 0.0 });
        } else { self.m.steer(i.at - RINK, i.dt); }
        let before = self.m.at;
        self.m.roll(i.dt);
        if let Some(d) = dots(self.tex.get()).filter(|_| !done) {
            let back = to(self.m.heading) * -0.25;
            let steps = (before.distance(self.m.at) / (RADIUS * 0.4)).ceil().max(1.0) as i32;
            let gone: usize = (1..=steps).map(|n| { let p = Vector2::lerp(before, self.m.at, n as f32 / steps as f32); smoothen(d, p) + smoothen(d, p + back) }).sum();
            self.left -= gone;
            if self.done() { for d in d { d[3] /= 4; } POP.play(0.5); }
            if gone > 0 { self.tex.Apply_Boolean(false); }
        }
        let at = RINK + self.m.shown();
        self.machine.put(at);
        self.machine.aim(self.m.heading);
        self.trail_in += i.dt;
        let moves = self.trail_in >= 0.05;
        if moves { self.trail_in = 0.0; self.trail.rotate_right(1); }
        self.trail[0] = at - to(self.m.heading) * 0.68;
        for (n, p) in self.trail.iter().enumerate().take(if moves { TRAIL } else { 1 }) { kit::point(self.line.get(), n as i32, *p, 3); }
    }
    fn progress(&self) -> f32 { ((self.all - self.left) as f32 / self.all.max(1) as f32 / GOAL).min(1.0) }
    fn done(&self) -> bool { (self.all - self.left) as f32 >= self.all as f32 * GOAL }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) {
        const LANES: [f32; 5] = [1.25, 0.4, -0.45, -1.3, -1.72];
        let wide = HALF.x - 0.25;
        let goal = *self.goal.get_or_insert(v2(-wide, LANES[0]));
        if self.m.at.distance(goal) < 0.35 {
            self.lane += 1;
            let n = self.lane;
            self.goal = Some(match LANES.get(n / 2) {
                Some(y) => v2(if (n / 2 % 2 == 0) == (n % 2 == 1) { wide } else { -wide }, *y),
                None => dots(self.tex.get()).and_then(|d| (0..W * H).step_by(3).find(|n| d[*n as usize][3] > SEEN)).map_or(goal, place),
            });
        }
        let d = goal - self.m.at;
        (RINK + goal + if d.sqr_magnitude() > 0.01 { d.normalized() * 0.8 } else { Vector2::ZERO }, false)
    }
}
#[test]
fn the_rink_gets_smooth() {
    let mut d = vec![[0; 4]; (W * H) as usize];
    scratch(&mut d, &mut dice(1));
    let all = d.iter().filter(|d| d[3] > SEEN).count();
    assert!(on_ice(Vector2::ZERO) && !on_ice(HALF) && all as i32 > W * H * 9 / 10);
    let n = smoothen(&mut d, Vector2::ZERO);
    assert!((1200..1300).contains(&n), "{n}");
    assert_eq!((smoothen(&mut d, Vector2::ZERO), d.iter().filter(|d| d[3] > SEEN).count()), (0, all - n));
}
#[test]
fn the_machine_stays_on_the_ice() {
    let mut m = Machine::default();
    for goal in [v2(9.0, 9.0), v2(-9.0, 9.0), v2(-9.0, -9.0), v2(9.0, -9.0)] {
        for _ in 0..300 {
            m.steer(goal, 1.0 / 60.0);
            m.roll(1.0 / 60.0);
            assert!(m.at.x.abs() < HALF.x && m.at.y.abs() < HALF.y && on_ice(m.shown()));
        }
        assert!(m.at.distance(goal) < 11.0);
    }
}
