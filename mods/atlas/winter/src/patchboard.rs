//! The power of the generator: the plug into the jack of the room on the card, then in that room the lever up and hold it.
use crate::shapes::{sign, *};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

/// The rooms of the Skeld that get power, and their pictures.
static ROOMS: [(SystemTypes, &str); 8] = [
    (SystemTypes::Weapons, "Weapons"), (SystemTypes::Shields, "Shields"), (SystemTypes::LifeSupp, "LifeSupp"), (SystemTypes::Nav, "Nav"),
    (SystemTypes::Security, "Security"), (SystemTypes::Comms, "Comms"), (SystemTypes::UpperEngine, "UpperEngine"), (SystemTypes::LowerEngine, "LowerEngine"),
];
const CARD: Vector2 = v2(-2.68, 0.75);
const ANCHOR: Vector2 = v2(-2.9, -1.85);
const HOME: Vector2 = v2(-2.25, -0.8);
/// From the tip of the plug to its end.
const LONG: Vector2 = v2(0.8, 0.0);
const BROWN: Color = Color::rgb(0.25, 0.18, 0.12);
#[derive(Clone, Copy, PartialEq, Debug)]
struct Room { of: SystemTypes, picture: usize }
/// Every room once, also by its name, and where the right one is. `ship`: the rooms that get power on this map; a new one takes the picture of one that is gone.
fn rooms(ship: &[SystemTypes], target: Option<SystemTypes>, name: &dyn Fn(SystemTypes) -> String, pick: &mut dyn FnMut(usize) -> usize) -> (Vec<Room>, usize) {
    let mut l: Vec<Room> = ROOMS.iter().enumerate().map(|(picture, r)| Room { of: r.0, picture }).collect();
    let mut new = ship.iter().copied().filter(|s| !ROOMS.iter().any(|r| r.0 == *s));
    for r in &mut l { if !ship.is_empty() && !ship.contains(&r.of) { if let Some(n) = new.next() { r.of = n; } } }
    let target = target.unwrap_or_else(|| l[pick(8)].of);
    if !l.iter().any(|r| r.of == target) { let n = pick(8); l[n].of = target; }
    let mut names = vec![name(target)];
    l.retain(|r| r.of == target || { let n = name(r.of); let new = !names.contains(&n); if new { names.push(n); } new });
    shuffle(&mut l, pick);
    let n = l.iter().position(|r| r.of == target).unwrap_or(0);
    (l, n)
}
fn powered() -> Vec<SystemTypes> {
    let Some(ship) = ShipStatus::Instance().live() else { return Vec::new() };
    let mut l: Vec<SystemTypes> = [ship.ShortTasks(), ship.CommonTasks(), ship.LongTasks()].iter().flat_map(|l| l.iter()).filter(|t| t.alive()).filter_map(|t| t.cast::<DivertPowerTask>().some()).map(|t| t.TargetSystem()).collect();
    let mut seen = Vec::new();
    l.retain(|s| { let new = !seen.contains(s); if new { seen.push(*s); } new });
    l
}
fn name(s: SystemTypes) -> String { TranslationController::InstanceRaw().live().map_or(String::new(), |t| t.GetString(s).to_string()).to_uppercase() }
fn chosen(k: &Kit) -> (Vec<Room>, usize) { rooms(&powered(), (k.target != SystemTypes::Hallway).then_some(k.target), &name, &mut pick) }
fn icon(k: &Kit, r: Room, p: Vector2, order: i32, size: f32) {
    let own = format!("task_patchboard_icon_{}.png", ROOMS.iter().find(|x| x.0 == r.of).map_or("", |x| x.1));
    let file = if k.has(&own) { own } else { format!("task_patchboard_icon_{}.png", ROOMS[r.picture].1) };
    grow(k.sprite(k.root.get(), &file, p, order).transform(), size / 0.56);
}
/// The name of a room, as large as it fits.
fn label(k: &Kit, r: Room, p: Vector2, sizes: [f32; 2], room: Vector2, color: Color, order: i32, wraps: bool) {
    let t = k.text(k.root.get(), p, "", sizes[1], color, order);
    t.set_text(name(r.of));
    t.set_enableWordWrapping(wraps);
    t.set_enableAutoSizing(true);
    t.set_fontSizeMin(sizes[0]);
    t.set_fontSizeMax(sizes[1]);
    t.rectTransform().set_sizeDelta(room);
}

#[derive(Default)]
pub struct Board { jacks: Vec<(Vector2, Gc<SpriteRenderer>, Gc<SpriteRenderer>, Blush)>, right: usize, plug: Gc<Transform>, cable: Curve, at: Vector2, drag: bool, falls: Option<(f32, Vector2)>, errors: u32, says: Say, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Board {
    fn plug(&mut self, p: Vector2) {
        self.at = p;
        put(self.plug.get(), p);
        let end = p - LONG;
        let sag = 0.25 + 0.1 * (end.x - ANCHOR.x).abs() / 5.0;
        self.cable.draw(6, |s| Vector2::lerp(ANCHOR, end, s) - v2(0.0, sag * 4.0 * s * (1.0 - s)));
    }
}
impl Mechanic for Board {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let (l, right) = chosen(k);
        self.right = right;
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_patchboard_board.png", v2(0.45, -0.08), 1);
        self.jacks = l.iter().enumerate().map(|(i, r)| {
            let p = v2(-1.35 + (i % 4) as f32 * 1.25, if i < 4 { 0.55 } else { -1.03 });
            icon(k, *r, p + v2(0.0, 0.55), 3, 0.52);
            let jack = k.sprite(root, "task_patchboard_jack.png", p, 3);
            let lamp = disc(k, root, p + v2(0.38, 0.55), 0.13, Color::rgb(0.3, 0.25, 0.2), 4);
            label(k, *r, p - v2(0.0, 0.42), [0.8, 1.25], v2(1.18, 0.3), Color::rgb(1.0, 0.93, 0.8), 8, false);
            (p, Gc::new(jack), Gc::new(lamp), Blush::new(jack, Color::WHITE, Color::rgb(1.0, 0.4, 0.35), 2.0))
        }).collect();
        let r = l[right];
        grow(k.sprite(root, "task_patchboard_card.png", CARD, 3).transform(), 0.92);
        icon(k, r, CARD + v2(0.0, 0.2), 4, 0.56);
        label(k, r, CARD - v2(0.0, 0.36), [0.6, 1.05], v2(0.78, 0.36), BROWN, 4, true);
        disc(k, root, ANCHOR, 0.32, Color::rgb(0.12, 0.1, 0.1), 4);
        self.cable = Curve::new(k.line(root, Color::rgb(0.12, 0.1, 0.1), 0.09, 6, 16), 16);
        let plug = k.group(root, "plug", HOME);
        kit::set_order(plug.transform(), 7);
        k.sprite(plug, "task_patchboard_plug.png", LONG * -0.5, 7);
        self.plug = Gc::new(plug.transform());
        self.plug(HOME);
        let t = k.text(root, v2(0.0, 2.05), "", 2.2, Color::WHITE, 30);
        t.set_text(format!("{}  {}", k.t("PATCH THE GENERATOR TO"), name(r.of)));
        self.says = Say::new(t);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        for j in &mut self.jacks { j.3.tick(i.dt); }
        if let Some((t, from)) = self.falls {
            let s = smooth((t + i.dt) / 0.35);
            self.falls = (s < 1.0).then_some((t + i.dt, from));
            return self.plug(Vector2::lerp(from, HOME, s) - v2(0.0, (s * core::f32::consts::PI).sin() * 0.3));
        }
        if self.done { return; }
        self.drag |= i.pressed && i.at.distance(self.at - LONG * 0.5) < 0.6;
        if !self.drag { return; }
        self.plug(i.at + LONG * 0.5);
        if i.down { return; }
        self.drag = false;
        let hit = self.jacks.iter().rposition(|j| self.at.distance(j.0) < 0.45);
        if hit == Some(self.right) {
            let (p, jack, lamp, _) = &self.jacks[self.right];
            lamp.set_color(Color::rgb(0.45, 1.0, 0.5));
            jack.set_color(Color::rgb(0.75, 1.0, 0.75));
            let p = *p;
            self.plug(p);
            self.done = true;
            POP.play(0.6);
            return self.says.told(k, "POWER ROUTED");
        }
        if let Some(n) = hit { self.jacks[n].3.hit(); self.errors += 1; SPARK.play(0.5); }
        self.falls = Some((0.0, self.at));
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else if self.drag { 0.3 } else { 0.0 } }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        let j = self.jacks[self.right].0;
        if self.script.is_empty() { self.script.drag(HOME - LONG * 0.5, j - LONG * 0.5, 0.55).wait(j, 0.5); }
        self.script.next(dt)
    }
}

const X: f32 = 1.2;
const DOWN: f32 = -1.35;
const UP: f32 = 1.0;
const CHARGE: f32 = 1.4;
const LAMP: Vector2 = v2(-1.55, -1.05);
#[derive(Default)]
pub struct Lever { y: f32, charge: f32, shown: Vector2, grab: bool, clock: f32, handle: Gc<Transform>, rod: Gc<LineRenderer>, lamp: Paint, light: Paint, says: Say, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Lever {
    fn show(&mut self, shake: f32) {
        let p = v2(X + shake, self.y);
        if core::mem::replace(&mut self.shown, p) != p { put(self.handle.get(), p); kit::point(self.rod.get(), 1, v2(X, self.y), 4); }
        let (red, yellow, green) = (Color::rgb(0.85, 0.18, 0.12), Color::rgb(1.0, 0.85, 0.2), Color::rgb(0.35, 1.0, 0.4));
        let c = if self.charge < 0.5 { Color::lerp(red, yellow, self.charge * 2.0) } else { Color::lerp(yellow, green, self.charge * 2.0 - 1.0) };
        self.lamp.set(c);
        self.light.set(c.alpha(0.15 + 0.35 * self.charge));
    }
}
impl Mechanic for Lever {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let (l, right) = chosen(k);
        let (r, big, plate) = (l[right], v2(-1.55, 0.55), Color::rgb(0.3, 0.26, 0.22));
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        grow(k.sprite(root, "task_patchboard_card.png", big, 2).transform(), 1.45);
        icon(k, r, big + v2(0.0, 0.2), 3, 0.95);
        label(k, r, big - v2(0.0, 0.62), [0.8, 1.5], v2(1.4, 0.32), BROWN, 4, false);
        self.light = Paint::new(disc(k, root, LAMP, 0.9, Color::WHITE, 3));
        self.lamp = Paint::new(disc(k, root, LAMP, 0.45, Color::WHITE, 4));
        let middle = v2(X, (DOWN + UP) / 2.0);
        k.sprite(root, "task_patchboard_plate.png", middle, 2);
        pill(k, root, middle, v2(0.16, UP - DOWN + 0.22), SLOT, 3, 0.08);
        pill(k, root, v2(X + 0.86, UP), v2(0.4, 0.3), plate, 3, 0.1);
        sign(k, root, v2(X + 0.86, UP), Sign::Dot, 0.2, Color::rgb(0.4, 0.9, 0.45), 4);
        self.rod = Gc::new(k.line(root, Color::rgb(0.7, 0.7, 0.72), 0.08, 4, 2));
        kit::point(self.rod.get(), 0, v2(X, DOWN - 0.02), 4);
        self.handle = Gc::new(k.sprite(root, "task_patchboard_lever.png", v2(X, DOWN), 6).transform());
        self.says = head(k, "PULL THE LEVER UP AND HOLD IT");
        self.y = DOWN;
        self.show(0.0);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.done { return; }
        self.clock += i.dt;
        self.grab |= i.pressed && kit::within(i.at, self.shown, v2(0.65, 0.4));
        self.grab &= i.down;
        let goal = if self.grab { i.at.y.clamp(DOWN, UP) } else { DOWN };
        self.y = towards(self.y, goal, i.dt * match () { _ if !self.grab => 3.5, _ if goal > self.y => 5.0, _ => 9.0 });
        let top = self.y >= UP - 0.12;
        self.charge = if top { (self.charge + i.dt / CHARGE).min(1.0) } else { (self.charge - i.dt / 0.8).max(0.0) };
        self.show(if top && self.grab { (self.clock * 47.0).sin() * 0.02 } else { 0.0 });
        self.says.told(k, if top { "HOLD IT..." } else { "PULL THE LEVER UP AND HOLD IT" });
        if self.charge >= 1.0 { self.done = true; POP.play(0.6); self.says.told(k, "POWER ON"); }
    }
    fn progress(&self) -> f32 { if self.done { 1.0 } else { self.charge * 0.95 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        let (a, b) = (v2(X, DOWN), v2(X, UP + 0.3));
        if self.script.is_empty() { self.script.wait(a, 0.06).part(a, a, 0.06, true).part(a, b, 0.5, true).part(b, b, CHARGE + 0.6, true).wait(b, 0.2); }
        self.script.next(dt)
    }
}

#[test]
fn every_room_has_one_jack() {
    let mut luck = Luck::new(5);
    let own = |s: SystemTypes| s.0.to_string();
    for n in 0..60 {
        let target = [None, Some(SystemTypes::Nav), Some(SystemTypes::Admin)][n % 3];
        let (l, right) = rooms(&[], target, &own, &mut |n| luck.below(n));
        assert_eq!(l.len(), 8);
        assert!(target.is_none_or(|t| l[right].of == t));
        assert!((0..8).all(|i| !l[i + 1..].iter().any(|r| r.of == l[i].of || r.picture == l[i].picture)));
    }
    // the console of the shields stands in the storage on this map
    let ship: Vec<SystemTypes> = ROOMS.iter().map(|r| if r.0 == SystemTypes::Shields { SystemTypes::Storage } else { r.0 }).collect();
    let (l, right) = rooms(&ship, Some(SystemTypes::Storage), &own, &mut |n| luck.below(n));
    assert_eq!((l.len(), l[right]), (8, Room { of: SystemTypes::Storage, picture: 1 }));
    // both engines have the same name: the one that is asked for stays
    let engines = |s: SystemTypes| if s == SystemTypes::UpperEngine || s == SystemTypes::LowerEngine { "Boathouse".to_string() } else { own(s) };
    let (l, right) = rooms(&[], Some(SystemTypes::LowerEngine), &engines, &mut |n| luck.below(n));
    assert_eq!((l.len(), l[right].of), (7, SystemTypes::LowerEngine));
}
