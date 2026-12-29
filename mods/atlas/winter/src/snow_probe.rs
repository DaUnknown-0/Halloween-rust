//! How deep is the snow? Push the probe down and let go when it hits the ground. The card with the hole then says which level belongs on the board.
use crate::{parts::*, shapes::{sign, *}};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const DANGER: [Color; 4] = [Color::rgb(0.35, 0.78, 0.35), Color::rgb(0.98, 0.85, 0.2), Color::rgb(0.98, 0.55, 0.15), Color::rgb(0.88, 0.2, 0.18)];
const LOW: f32 = 0.5;
const HIGH: f32 = 2.3;
/// The same for both stations of a task, another one in the next round and for every player.
fn level(round: i32, task: u32, who: u8) -> usize {
    let mut h = (round as u32).wrapping_mul(73856093) ^ task.wrapping_mul(19349663) ^ (who as u32).wrapping_mul(83492791) ^ 0x5bd1_e995;
    h ^= h >> 13;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 16;
    (h % 4) as usize
}
fn level_of(k: &Kit) -> usize { k.task.get().live().map_or_else(|| pick(4), |t| level(ShipStatus::Instance().live().map_or(0, |s| s.GetInstanceID()), t.Id(), now::me().map_or(0, |m| m.PlayerId()))) }
/// Somewhere in the middle of the depths of a level.
fn depth(level: usize) -> f32 { LOW + (HIGH - LOW) / 4.0 * (level as f32 + 0.5) + roll(-0.12, 0.12) }
fn row(depth: f32) -> f32 { lerp(0.92, -1.12, part(depth, LOW, HIGH)) }
/// The card with the four levels.
#[derive(Default)]
struct Card { of: Thing, notch: Thing, hole: Thing }
impl Card {
    fn new(k: &Kit, file: &str, at: Vector2, order: i32) -> Card {
        let g = k.group(k.root.get(), "card", at);
        let high = (row(LOW) - row(HIGH)) / 4.0;
        shadow(k, g, v2(0.08, -0.1), 1.32, 2.6, order - 1, 0.3);
        k.sprite(g, file, Vector2::ZERO, order);
        for (i, c) in DANGER.into_iter().enumerate() { pill(k, g, v2(0.17, row(LOW) - high * (i as f32 + 0.5)), v2(0.6, high - 0.06), c, order + 1, 0.07); }
        let notch = Thing::new(plate_of(k, g, Vector2::ZERO, v2(0.98, 0.07), Color::rgb(0.16, 0.13, 0.11), order + 3, Form::soft(0.035))).hidden();
        Card { of: Thing::of(g), notch, hole: Thing::new(pill(k, g, Vector2::ZERO, v2(0.24, 0.17), Color::rgb(0.2, 0.17, 0.15), order + 4, 0.085)).hidden() }
    }
    fn punch(&mut self, depth: f32) { for (t, x) in [(&mut self.notch, 0.02), (&mut self.hole, -0.36)] { t.put(v2(x, row(depth))); t.on(true); } }
}

const TOP: f32 = 0.6;
const X: f32 = -1.4;
const FLOOR: f32 = -1.95;
const SNOW: (f32, f32) = (-3.0, 0.2);
const WINDOW: f32 = 0.45;
const ROD: Color = Color::rgb(0.75, 0.78, 0.82);
const BENT: Color = Color::rgb(0.71, 0.27, 0.25);
const HANGS: Form = Form { pivot: v2(0.5, 1.0), ..Form::round(0.045) };
#[derive(Default, Clone, Copy, PartialEq)]
enum Is { #[default] Sinks, Touches, Bent, Done }
#[derive(Default)]
pub struct SnowProbe { grip: Thing, rod: Thing, tip: Thing, rock: Fill, card: Card, puff: Puffs, head: Head, is: Is, since: f32, ground: f32, depth: f32, long: f32, clock: f32, shakes: f32, errors: u32 }
impl SnowProbe {
    fn go(&mut self, is: Is) { (self.is, self.since) = (is, 0.0); }
    fn place(&mut self) {
        let s = shake(self.shakes, self.clock, 0.05);
        let top = v2(X + s.x, TOP + 0.55 - 0.35 * (self.depth / HIGH).min(1.0));
        let long = (top.y - TOP + self.depth - 0.14).max(0.1);
        let bend = if self.is == Is::Bent { (self.since * 4.0).min(1.0) * 14.0 } else { 0.0 };
        self.grip.put(top + v2(0.0, s.y * 0.5 - 0.05));
        self.grip.aim(bend);
        self.rod.put(top);
        self.rod.aim(bend * 0.5);
        self.rod.paint(if self.is == Is::Bent { BENT } else { ROD });
        if core::mem::replace(&mut self.long, long) != long { resize(self.rod.r(), v2(0.09, long), HANGS); }
        self.tip.put(top + to(bend * 0.5 - 90.0) * long - v2(0.0, 0.04));
        self.tip.aim(180.0 + bend * 0.5);
    }
}
impl Mechanic for SnowProbe {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let middle = (SNOW.0 + SNOW.1) / 2.0;
        self.head = Head::new(k, MUSEUM, "task_snowprobe_scene.png", "HOLD TO PROBE, RELEASE ON THE GROUND");
        self.ground = depth(level_of(k));
        k.sprite_at(root, "task_snowprobe_snow.png", 100.0, v2(middle, FLOOR), 2, v2(0.5, 0.0));
        self.rock = Fill::new(k, root, "task_snowprobe_rock.png", v2(middle, FLOOR), 3, (0, 255), Color::WHITE);
        self.rock.range(0.0, (TOP - self.ground - FLOOR) / (TOP - FLOOR));
        k.sprite(root, "task_snowprobe_ground.png", v2(middle, TOP - self.ground), 4);
        k.sprite_at(root, "task_snowprobe_flag.png", 100.0, v2(SNOW.0 + 0.45, TOP), 3, v2(0.5, 0.05));
        self.rod = Thing::new(plate_of(k, root, v2(X, TOP), v2(0.09, 1.0), ROD, 6, HANGS));
        self.tip = Thing::new(sign(k, root, v2(X, TOP), Sign::Drop, 0.24, Color::rgb(0.55, 0.58, 0.64), 7));
        self.grip = held(k, root, "task_snowprobe_grip.png", v2(X, TOP), 8, v2(0.5, 0.05));
        self.puff = puffs(k, 10, Color::WHITE.alpha(0.8), 9, v2(X, TOP), [0.2, 0.25, 0.15, 0.0]);
        self.card = Card::new(k, "task_snowprobe_card.png", v2(2.1, -0.15), 5);
        self.place();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.since += i.dt;
        less(&mut self.shakes, i.dt * 4.0);
        self.puff.tick(i.dt);
        self.head.tick(k, i.dt, if self.done() { "DEPTH LOGGED" } else { "HOLD TO PROBE, RELEASE ON THE GROUND" });
        match self.is {
            Is::Sinks if i.down => {
                let before = self.depth;
                self.depth = (before + i.dt).min(self.ground);
                if before < 0.05 && self.depth >= 0.05 { burst(&mut self.puff, v2(X, TOP), 40.0, 0.08); }
                if self.depth >= self.ground { self.shakes = 1.0; THUD.play(0.65); self.go(Is::Touches); }
            }
            Is::Touches if !i.down => {
                self.go(Is::Done);
                self.card.punch(self.ground);
                self.card.of.grow(1.08);
                POP.play(0.55);
                self.head.fresh();
            }
            Is::Touches if self.since > WINDOW => { self.errors += 1; SPARK.play(0.5); self.head.note(k, "BENT! TRY AGAIN", 1.6); self.go(Is::Bent); }
            Is::Bent if self.since > 0.5 => { less(&mut self.depth, i.dt * 4.0); if self.depth <= 0.0 && !i.down { self.go(Is::Sinks); } }
            Is::Done => self.card.of.grow(lerp(self.card.of.size(), 1.0, (i.dt * 8.0).min(1.0))),
            _ => {}
        }
        self.place();
    }
    fn progress(&self) -> f32 { (self.depth / self.ground.max(0.1)).min(1.0) * 0.9 }
    fn done(&self) -> bool { self.is == Is::Done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) { (v2(X, TOP + 0.6), match self.is { Is::Sinks => self.clock > 0.4, Is::Touches => self.since < 0.12, _ => false }) }
}

const BOARD: Vector2 = v2(0.85, 0.15);
const FIELDS: [f32; 4] = [-0.055, 0.545, 1.145, 1.745];
const FIELD: f32 = 0.6;
const RAIL: f32 = -0.2;
const BOLT: f32 = -0.58;
const OPEN: f32 = 0.85;
const SHUT: f32 = 1.4;
fn nearest(x: f32) -> usize { (0..4).min_by(|a, b| (x - FIELDS[*a]).abs().total_cmp(&(x - FIELDS[*b]).abs())).unwrap_or(0) }
#[derive(Default, Clone, Copy, PartialEq)]
enum Hand { #[default] Empty, Pointer, Bolt }
#[derive(Default)]
pub struct RiskBoard { board: Thing, pointer: Thing, bolt: Thing, frame: Thing, card: Card, head: Head, hand: Hand, level: usize, at: usize, x: f32, bolted: f32, shakes: f32, clock: f32, since: f32, done: bool, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for RiskBoard {
    fn build(&mut self, k: &Kit) {
        self.head = Head::new(k, MUSEUM, "", "SET THE LEVEL FROM THE CARD");
        self.level = level_of(k);
        self.card = Card::new(k, "task_riskboard_card.png", v2(-2.25, -0.1), 2);
        self.card.punch(depth(self.level));
        let g = k.group(k.root.get(), "board", BOARD);
        let lies = |x: f32, y: f32| v2(x, y) - BOARD;
        let (steel, ink) = (Color::rgb(0.62, 0.64, 0.7), Color::rgb(0.15, 0.15, 0.18));
        shadow(k, g, v2(0.1, -0.12), 3.4, 2.8, 1, 0.3);
        k.sprite(g, "task_riskboard_board.png", Vector2::ZERO, 2);
        self.frame = Thing::new(pill(k, g, Vector2::ZERO, v2(0.64, 0.78), Color::WHITE, 3, 0.12));
        pill(k, g, lies((FIELDS[0] + FIELDS[3]) / 2.0, RAIL), v2(FIELDS[3] - FIELDS[0] + 0.5, 0.12), Color::rgb(0.42, 0.33, 0.24), 3, 0.06);
        for (x, c) in FIELDS.into_iter().zip(DANGER) {
            pill(k, g, lies(x, FIELD), v2(0.5, 0.62), c, 4, 0.08);
            plate_of(k, g, lies(x, RAIL - 0.13), v2(0.06, 0.14), INK, 3, Form::soft(0.03));
        }
        const KEEPER: f32 = 1.97;
        pill(k, g, lies((OPEN - 0.6 + KEEPER) / 2.0, BOLT), v2(KEEPER - OPEN + 0.6, 0.2), Color::rgb(0.3, 0.31, 0.35), 4, 0.1);
        for x in [0.45, 0.95] { pill(k, g, lies(x, BOLT), v2(0.14, 0.46), steel, 6, 0.06); }
        pill(k, g, lies(KEEPER, BOLT), v2(0.18, 0.5), steel, 6, 0.07);
        plate_of(k, g, lies(KEEPER, BOLT), v2(0.07, 0.24), ink, 7, Form::soft(0.03));
        self.at = (self.level + 1 + pick(3)) % 4;
        (self.x, self.bolted) = (FIELDS[self.at], OPEN);
        self.pointer = Thing::new(k.sprite(g, "task_riskboard_pointer.png", Vector2::ZERO, 5));
        self.bolt = Thing::new(k.sprite(g, "task_riskboard_bolt.png", Vector2::ZERO, 5));
        self.board = Thing::of(g);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        less(&mut self.shakes, i.dt * 3.0);
        self.head.tick(k, i.dt, if self.done { "BOARD SECURED" } else { "SET THE LEVEL FROM THE CARD" });
        if self.done { self.since += i.dt; } else {
            if i.pressed {
                let field = (i.at.y - FIELD).abs() < 0.45 && FIELDS.iter().any(|x| (i.at.x - x).abs() < 0.35);
                self.hand = if i.at.distance(v2(self.bolted + 0.4, BOLT)) < 0.55 { Hand::Bolt } else if field || kit::within(i.at, v2(self.x, RAIL), v2(0.5, 0.55)) { Hand::Pointer } else { Hand::Empty };
            }
            let let_go = if i.down { Hand::Empty } else { core::mem::take(&mut self.hand) };
            if self.hand == Hand::Pointer { self.x = lerp(self.x, i.at.x.clamp(FIELDS[0] - 0.2, FIELDS[3] + 0.2), (i.dt * 20.0).min(1.0)); self.at = nearest(self.x); } else { self.x = towards(self.x, FIELDS[self.at], i.dt * 6.0); }
            if let_go == Hand::Pointer { CLICK.play(0.4); }
            if let_go == Hand::Bolt && self.bolted >= SHUT - 0.15 {
                if self.at == self.level { (self.done, self.bolted) = (true, SHUT); POP.play(0.55); self.head.fresh(); }
                else { self.errors += 1; self.shakes = 1.0; SPARK.play(0.5); self.head.note(k, "WRONG LEVEL, CHECK THE CARD", 1.5); }
            }
            if self.hand == Hand::Bolt { self.bolted = (i.at.x - 0.4).clamp(OPEN, SHUT); } else if !self.done { self.bolted = towards(self.bolted, OPEN, i.dt * 5.0); }
        }
        self.pointer.put(v2(self.x, RAIL) - BOARD);
        self.bolt.put(v2(self.bolted, BOLT) - BOARD);
        self.board.put(BOARD + shake(self.shakes, self.clock, 0.08));
        self.frame.put(v2(FIELDS[self.at], FIELD) - BOARD);
        if self.done { self.frame.paint(Color::rgb(0.6, 1.0, 0.6)); self.frame.grow(1.0 + 0.12 * (self.since * 6.0).sin().abs() * (1.5 - self.since).clamp(0.0, 1.0)); }
    }
    fn progress(&self) -> f32 { part(self.bolted, OPEN, SHUT) * 0.5 + if self.at == self.level { 0.4 } else { 0.0 } }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        // taps the field: the foot of the pointer lies inside the bolt's reach on the two right fields, as in C#
        if self.script.is_empty() { let (b, c) = (v2(FIELDS[self.level], FIELD), v2(OPEN + 0.4, BOLT)); self.script.wait(b, 0.3).hold(b, 0.5).wait(b, 0.3).drag(c, v2(SHUT + 0.6, BOLT), 0.35).wait(c, 0.4); }
        self.script.next(dt)
    }
}
#[test]
fn both_stations_have_the_same_level() {
    // as the C# version counts, with an instance id below 0
    assert_eq!([level(0, 0, 0), level(-1234, 3, 1), level(-98210, 7, 9)], [cs(0, 0, 0), cs(-1234, 3, 1), cs(-98210, 7, 9)]);
    let mut seen = [0; 4];
    for r in 0..100 { for t in 0..10 { seen[level(-r * 1376, t, 2)] += 1; } }
    assert!(seen.iter().all(|n| *n > 150), "{seen:?}");
}
#[cfg(test)]
fn cs(round: i64, task: i64, who: i64) -> usize {
    let m = 1i64 << 32;
    let mut h = ((round * 73856093).rem_euclid(m)) ^ (task * 19349663 % m) ^ (who * 83492791 % m) ^ 0x5bd1e995;
    h ^= h >> 13;
    h = h * 0x85ebca6b % m;
    h ^= h >> 16;
    (h % 4) as usize
}
#[test]
fn fields() {
    for (i, x) in FIELDS.iter().enumerate() { assert_eq!(nearest(x + 0.29), i); }
    assert!(row(LOW) > row(1.0) && (row(HIGH) + 1.12).abs() < 1e-5);
}
