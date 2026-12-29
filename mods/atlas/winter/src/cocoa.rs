//! Three cups of cocoa as the slip says: under the tap, to the line, the right topping, onto the tray.
use crate::{parts::*, shapes::{sign, *}};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const CUPS: usize = 3;
const FLOWS: f32 = 0.55;
const LINE: f32 = 0.8;
const NEAR: f32 = 0.09;
const SLIP: Vector2 = v2(-2.4, 0.45);
const STACK: Vector2 = v2(-0.95, -1.3);
const UNDER: Vector2 = v2(0.3, -1.15);
const SPOUT: Vector2 = v2(0.3, 0.25);
const LEVER: Vector2 = v2(1.35, 0.75);
const TRAY: Vector2 = v2(2.2, -1.48);
const JARS: [Vector2; 3] = [v2(1.55, -0.12), v2(2.2, -0.12), v2(2.85, -0.12)];
/// Half the height of a cup, the middle of its inside, and the rows of the picture of the cocoa.
const HALF: f32 = 0.42;
const INSIDE: f32 = -0.085;
const ROWS: (i32, i32) = (12, 63);
const TOP: Vector2 = v2(INSIDE, -HALF + ROWS.1 as f32 / 100.0 + 0.04);
const COCOA: Color = Color::rgb(0.45, 0.26, 0.15);
fn level(part: f32) -> f32 { -HALF + (ROWS.0 as f32 + part * (ROWS.1 - ROWS.0) as f32) / 100.0 }
#[derive(Default, Clone, Copy, PartialEq)]
enum Step { #[default] Cup, Pour, Top, Serve }
#[derive(Default)]
pub struct Cocoa { want: [usize; CUPS], tops: Vec<Gc<Sprite>>, glows: Vec<Thing>, ticks: Vec<Thing>, tray: Vec<Thing>, full: Vec<Fill>, jars: Vec<Thing>, cup: Thing, topping: Thing, lever: Thing, fill: Fill, stream: Stream, steam: Puffs, head: Head, at: Vector2, level: f32, clock: f32, red: f32, rattle: f32, pulled: f32, wrong: usize, served: usize, step: Step, drag: Option<Vector2>, pours: bool, errors: u32, #[cfg(feature = "play")] hand: Vector2, #[cfg(feature = "play")] pause: f32, #[cfg(feature = "play")] flip: bool }
fn cocoa(k: &Kit, cup: GameObject, order: i32) -> Fill { Fill::new(k, cup, "task_orders_fill.png", v2(0.0, -HALF), order, ROWS, COCOA) }
impl Cocoa {
    fn new_cup(&mut self) { (self.at, self.level, self.step) = (STACK, 0.0, Step::Cup); self.topping.on(false); }
    fn next(&mut self, step: Step) { self.step = step; self.head.fresh(); }
    fn show_row(&mut self) { for (i, g) in self.glows.iter_mut().enumerate() { g.on(i == self.served); } }
}
impl Mechanic for Cocoa {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let mug = |at, order, size: f32| { let g = k.group(root, "mug", at); grow(g.transform(), size); k.sprite(g, "task_orders_cup.png", Vector2::ZERO, order); g };
        let board = |at, size: Vector2| { pill(k, root, at, size, WOOD, 2, size.y * 0.5); };
        self.head = Head::new(k, WALD, "task_orders_scene.png", "MOVE A CUP UNDER THE TAP");
        self.want = [pick(3), pick(3), pick(3)];
        self.tops = (0..3).map(|i| Gc::new(k.picture(&format!("task_orders_top{i}.png")))).collect();
        board(SLIP + v2(0.0, 1.2), v2(1.6, 0.16));
        k.sprite(root, "task_orders_slip.png", SLIP, 3);
        pill(k, root, SLIP + v2(0.0, 1.14), v2(0.4, 0.22), Color::rgb(0.74, 0.76, 0.8), 6, 0.07);
        for (i, n) in self.want.into_iter().enumerate() {
            let row = SLIP + v2(0.0, 0.62 - i as f32 * 0.66);
            self.glows.push(Thing::new(plate_of(k, root, row, v2(1.16, 0.6), Color::new(1.0, 0.86, 0.35, 0.5), 4, Form::soft(0.2))));
            mug(row - v2(0.3, 0.0), 5, 0.55);
            thing(k, &format!("task_orders_top{n}.png"), row + v2(0.28, 0.0), 5).grow(0.6);
            self.ticks.push(Thing::new(sign(k, root, row + v2(0.48, 0.18), Sign::Tick, 0.3, GREEN, 7)).hidden());
        }
        board(SPOUT - v2(0.0, 0.17), v2(1.7, 0.16));
        k.sprite(root, "task_orders_dispenser.png", SPOUT + v2(0.0, 0.65), 3);
        self.stream = Stream::new(k, COCOA, 0.1, 6, 5);
        pill(k, root, LEVER - v2(0.22, 0.0), v2(0.55, 0.11), Color::rgb(0.3, 0.3, 0.33), 3, 0.055);
        self.lever = thing(k, "task_orders_lever.png", LEVER, 4);
        board(JARS[1] - v2(0.0, 0.36), v2(2.05, 0.14));
        self.jars = JARS.iter().enumerate().map(|(i, p)| { let mut j = thing(k, &format!("task_orders_top{i}.png"), *p, 3); j.grow(0.95); j }).collect();
        k.sprite(root, "task_orders_tray.png", TRAY, 2);
        for (i, n) in self.want.into_iter().enumerate() {
            let g = mug(TRAY + v2(-0.55 + i as f32 * 0.55, 0.3), 4, 0.6);
            let mut f = cocoa(k, g, 5);
            f.range(0.0, LINE);
            self.full.push(f);
            grow(k.sprite(g, &format!("task_orders_top{n}.png"), TOP, 6).transform(), 0.6);
            self.tray.push(Thing::of(g).hidden());
        }
        mug(STACK + v2(0.06, 0.08), 4, 1.0);
        self.cup = thing(k, "task_orders_cup.png", STACK, 6);
        self.fill = cocoa(k, self.cup.o(), 7);
        pill(k, self.cup.o(), v2(INSIDE, level(LINE)), v2(0.57, 0.05), CREAM, 8, 0.025);
        self.topping = Thing::new(k.sprite(self.cup.o(), "task_orders_top0.png", TOP, 9)).hidden();
        self.topping.grow(0.6);
        self.steam = puffs(k, 8, Color::new(1.0, 1.0, 1.0, 0.3), 10, STACK, [0.15, 0.6, 0.3, 0.0]);
        self.at = STACK;
        self.show_row();
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        less(&mut self.red, i.dt * 2.5);
        less(&mut self.rattle, i.dt * 2.5);
        self.steam.tick(i.dt);
        self.head.tick(k, i.dt, if self.done() { "COCOA IS SERVED" } else { match self.step { Step::Cup => "MOVE A CUP UNDER THE TAP", Step::Pour => "HOLD THE LEVER TO THE LINE", Step::Top => "ADD WHAT THE ORDER SAYS", Step::Serve => "PUT IT ON THE TRAY" } });
        if self.done() { self.cup.on(false); self.stream.on(false); return; }
        if !i.down {
            self.pours = false;
            if self.drag.take().is_some() {
                if self.step == Step::Cup && self.at.distance(UNDER) < 0.6 { self.at = UNDER; self.next(Step::Pour); }
                else if self.step == Step::Serve && kit::within(self.at, TRAY, v2(1.1, 0.6)) {
                    self.tray[self.served].on(true);
                    self.ticks[self.served].on(true);
                    self.served += 1;
                    self.new_cup();
                    self.next(Step::Cup);
                    self.show_row();
                    if self.done() { return; }
                }
            }
        }
        if i.pressed {
            match self.step {
                Step::Cup | Step::Serve if i.at.distance(self.at) < 0.5 => self.drag = Some(self.at - i.at),
                Step::Pour if i.at.distance(LEVER) < 0.45 => self.pours = true,
                Step::Top => match JARS.iter().position(|p| kit::within(i.at, *p, v2(0.32, 0.38))) {
                    Some(n) if n == self.want[self.served] => { self.topping.r().set_sprite(self.tops[n].get()); self.topping.on(true); self.next(Step::Serve); }
                    Some(n) => { (self.wrong, self.rattle) = (n, 1.0); self.errors += 1; self.head.note(k, "NOT ON THE ORDER", 1.1); }
                    None => {}
                },
                _ => {}
            }
        }
        let home = if self.step == Step::Cup { STACK } else { UNDER };
        self.at = match self.drag { Some(off) => i.at + off, None => self.at.move_towards(home, i.dt * 8.0) };
        let pours = self.step == Step::Pour && self.pours;
        self.pulled = towards(self.pulled, if pours { 1.0 } else { 0.0 }, i.dt * 8.0);
        self.lever.put(LEVER - v2(0.0, 0.35 * self.pulled));
        self.stream.on(pours);
        if pours {
            self.stream.fall(SPOUT, v2(SPOUT.x + 0.02, UNDER.y + level(self.level)), 0.03, 0.012, self.clock);
            self.level += FLOWS * i.dt;
            if self.level > LINE + NEAR {
                (self.red, self.pours) = (1.0, false);
                self.errors += 1;
                self.new_cup();
                self.head.note(k, "OVERFLOW! NEW CUP", 1.3);
            }
        } else if self.step == Step::Pour && (self.level - LINE).abs() <= NEAR { self.next(Step::Top); }
        self.fill.range(0.0, self.level);
        self.cup.put(self.at + shake(self.red, self.clock, 0.05));
        (self.steam.from, self.steam.rate) = (self.at + v2(0.0, 0.45), if matches!(self.step, Step::Top | Step::Serve) { 3.0 } else { 0.0 });
        for (n, j) in self.jars.iter_mut().enumerate() { j.put(JARS[n] + if n == self.wrong { shake(self.rattle, self.clock, 0.08) } else { Vector2::ZERO }); }
    }
    fn progress(&self) -> f32 { (self.served as f32 + self.step as i32 as f32 / 4.0) / CUPS as f32 }
    fn done(&self) -> bool { self.served >= CUPS }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.pause += dt;
        if self.pause < 0.25 { return (self.hand, false); }
        self.flip = !self.flip;
        let down = match self.step {
            Step::Cup | Step::Serve => match self.drag {
                None => { self.hand = self.at; self.flip }
                Some(off) => { let goal = if self.step == Step::Cup { UNDER } else { TRAY }; self.hand = self.hand.move_towards(goal - off, dt * 9.0); self.at.distance(goal) > 0.05 }
            },
            Step::Pour => { self.hand = LEVER; if self.pours { self.level < LINE - 0.02 } else { self.flip } }
            Step::Top => { self.hand = JARS[self.want[self.served]]; self.flip }
        };
        if !down && !self.flip { self.pause = 0.0; }
        (self.hand, down)
    }
}
#[test]
fn the_line_is_inside_the_cup() {
    assert!(level(LINE + NEAR) < TOP.y && level(0.0) > -HALF);
    assert!((JARS[1].x - JARS[0].x) > 0.64, "no two jars at once");
}
