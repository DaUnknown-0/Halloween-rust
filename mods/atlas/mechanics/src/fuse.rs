//! Bringing the power back: a dead fuse goes out and the new one in, or a plug goes to the right room; then a big switch, where the power arrives.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const SPARE: Vector2 = v2(2.7, -0.2);
#[derive(Default)]
pub struct Fuse { slots: Vec<Gc<SpriteRenderer>>, spots: Vec<Vector2>, dead: usize, new: Gc<Transform>, old: Option<(Gc<Transform>, f32)>, shake: Option<(usize, f32)>, clock: f32, removed: bool, drag: bool, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for Fuse {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let middle = v2(-0.8, 0.0);
        k.sprite(root, "task_steel_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_fusebox.png", middle, 1);
        self.dead = pick(12);
        self.spots = (0..12).map(|i| middle + v2((90 + i % 4 * 126 - 280) as f32, (200 - (90 + i / 4 * 110)) as f32) / 100.0).collect();
        self.slots = self.spots.iter().enumerate().map(|(i, p)| Gc::new(k.sprite(root, if i == self.dead { "task_fuse_dead.png" } else { "task_fuse_ok.png" }, *p, 2))).collect();
        self.new = Gc::new(k.sprite(root, "task_fuse_new.png", SPARE, 5).transform());
        k.text(root, v2(2.7, 1.2), "SPARE", 2.2, Color::WHITE, 3);
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.clock += i.dt;
        if let Some((n, left)) = self.shake {
            let left = (left - i.dt * 3.0).max(0.0);
            put(self.slots[n].transform(), self.spots[n] + v2((self.clock * 60.0).sin() * 0.04 * left, 0.0));
            self.shake = (left > 0.0).then_some((n, left));
        }
        if let Some((t, age)) = &mut self.old {
            *age += i.dt;
            t.set_localPosition(t.localPosition() + v3(1.8, 3.0 - 9.0 * *age, 0.0) * i.dt);
            aim(t.get(), *age * 400.0);
            if *age > 1.0 { UObject::Destroy(t.gameObject()); self.old = None; }
        }
        if self.done { return; }
        if i.pressed {
            if let Some(n) = self.spots.iter().position(|p| kit::within(i.at, *p, v2(0.34, 0.48))) {
                if n != self.dead {
                    if let Some((o, _)) = self.shake.replace((n, 1.0)).filter(|o| o.0 != n) { put(self.slots[o].transform(), self.spots[o]); }
                } else if !self.removed { self.removed = true; self.old = Some((Gc::new(self.slots[n].transform()), 0.0)); }
            }
            self.drag |= self.removed && i.at.distance(at(self.new.get())) < 0.5;
        }
        if !self.drag { return; }
        put(self.new.get(), i.at);
        if i.down { return; }
        self.drag = false;
        if i.at.distance(self.spots[self.dead]) >= 0.5 { return put(self.new.get(), SPARE); }
        self.new.set_localPosition(self.spots[self.dead].xy0().with_z(-0.02));
        for (_, s) in self.slots.iter().enumerate().filter(|s| s.0 != self.dead) { s.set_color(Color::rgb(1.0, 1.0, 0.8)); }
        self.done = true;
    }
    fn progress(&self) -> f32 { if self.removed { 0.5 } else { 0.0 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        let p = self.spots[self.dead];
        if self.script.is_empty() { if self.removed { self.script.drag(SPARE, p, 0.45); } else { self.script.tap(p).wait(p, 0.2); } }
        self.script.next(dt)
    }
}

const PIVOT: Vector2 = v2(-1.6, -0.2);
const LAMPS: usize = 5;
/// The switch counts as thrown when it is this near to the top.
const UP: f32 = 20.0;
pub struct Switch { forest: bool, lever: Gc<Transform>, lamps: Vec<Gc<SpriteRenderer>>, angle: f32, thrown: Option<f32>, lit: usize, grab: bool, #[cfg(feature = "play")] script: kit::Script }
impl Switch { pub fn new(forest: bool) -> Self { Switch { forest, lever: Gc::default(), lamps: Vec::new(), angle: 180.0, thrown: None, lit: 0, grab: false, #[cfg(feature = "play")] script: Default::default() } } }
impl Mechanic for Switch {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, if self.forest { "task_wald_panel.png" } else { "task_steel_panel.png" }, Vector2::ZERO, 0);
        k.sprite(root, "task_switch_plate.png", PIVOT, 1);
        self.lever = Gc::new(k.sprite_at(root, "task_switch_lever.png", 100.0, PIVOT, 2, v2(0.5, 10.0 / 150.0)).transform());
        aim(self.lever.get(), self.angle);
        self.lamps = (0..LAMPS).map(|i| Gc::new(k.sprite(root, "task_lamp_off.png", v2(0.4 + i as f32 * 0.72, -0.2), 2))).collect();
        if k.target != SystemTypes::Hallway { k.text(root, v2(1.85, 1.3), &room(k.target).to_uppercase(), 3.0, Color::WHITE, 3); }
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if let Some(t) = &mut self.thrown {
            *t += i.dt;
            let n = ((*t / 0.14) as usize).min(LAMPS);
            for l in &self.lamps[self.lit..n] { l.set_sprite(k.picture("task_lamp_on.png")); }
            self.lit = n;
            return;
        }
        self.grab |= i.pressed && i.at.distance(PIVOT + to(self.angle + 90.0) * 1.3) < 0.6;
        self.grab &= i.down;
        let before = self.angle;
        if self.grab { self.angle = kit::turn(0.0, angle(i.at - PIVOT) - 90.0); } else if self.angle.abs() > UP { self.angle = towards(self.angle, if self.angle >= 0.0 { 180.0 } else { -180.0 }, 400.0 * i.dt); }
        if self.angle.abs() <= UP { (self.angle, self.thrown) = (0.0, Some(0.0)); }
        if self.angle != before { aim(self.lever.get(), self.angle); }
    }
    fn progress(&self) -> f32 { if self.thrown.is_some() { 0.5 } else { 0.0 } }
    fn done(&self) -> bool { self.lit == LAMPS }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { self.script.drag(PIVOT - v2(0.0, 1.3), PIVOT + v2(0.3, 1.3), 0.5).wait(PIVOT, 1.2); }
        self.script.next(dt)
    }
}

fn room(s: SystemTypes) -> String { TranslationController::InstanceRaw().live().map_or(String::new(), |t| t.GetString(s).to_string()) }
static ROOMS: [SystemTypes; 8] = [SystemTypes::Weapons, SystemTypes::Shields, SystemTypes::LifeSupp, SystemTypes::Nav, SystemTypes::Security, SystemTypes::Comms, SystemTypes::UpperEngine, SystemTypes::LowerEngine];
const ANCHOR: Vector2 = v2(-3.0, -2.2);
const PLUG: Vector2 = v2(-2.4, -0.9);
/// The middle of the plug, seen from its tip.
const GRIP: Vector2 = v2(0.3, 0.0);
#[derive(Default)]
pub struct Route { plug: Gc<Transform>, cable: Gc<LineRenderer>, sockets: Vec<(Vector2, Red)>, right: usize, drag: bool, done: bool, errors: u32, #[cfg(feature = "play")] script: kit::Script }
/// Up to six rooms in a random order; also where the right one is. Two parts of the ship can have the same name on a map: only one of them is there.
fn rooms(target: Option<SystemTypes>, name: &dyn Fn(SystemTypes) -> String, pick: &mut dyn FnMut(usize) -> usize) -> (Vec<SystemTypes>, usize) {
    let target = target.unwrap_or_else(|| ROOMS[pick(ROOMS.len())]);
    let mut l: Vec<SystemTypes> = ROOMS.iter().copied().filter(|r| *r != target).collect();
    shuffle(&mut l, pick);
    let mut names = vec![name(target)];
    l.retain(|r| { let n = name(*r); let new = !names.contains(&n); if new { names.push(n); } new });
    l.truncate(5);
    l.push(target);
    shuffle(&mut l, pick);
    let n = l.iter().position(|r| *r == target).unwrap_or(0);
    (l, n)
}
impl Route { fn plug(&self, p: Vector2) { put(self.plug.get(), p); kit::point(self.cable.get(), 1, p, 5); } }
impl Mechanic for Route {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_steel_panel.png", Vector2::ZERO, 0);
        let (l, right) = rooms((k.target != SystemTypes::Hallway).then_some(k.target), &room, &mut pick);
        self.right = right;
        self.sockets = l.iter().enumerate().map(|(i, r)| {
            let p = v2(-0.3 + (i % 3) as f32 * 1.45, 0.55 - (i / 3) as f32 * 1.6);
            k.text(root, p + v2(0.0, -0.62), &room(*r), 1.7, Color::WHITE, 3);
            (p, Red::new(k.sprite(root, "task_socket.png", p, 2), Color::rgb(1.0, 0.4, 0.4)))
        }).collect();
        k.text(root, v2(0.4, 1.85), &format!("ROUTE POWER TO  {}", room(l[right]).to_uppercase()), 2.4, Color::rgb(1.0, 0.85, 0.4), 3);
        self.plug = Gc::new(k.sprite_at(root, "task_plug.png", 100.0, PLUG, 6, v2(0.1, 0.5)).transform());
        self.cable = Gc::new(k.line(root, Color::rgb(0.12, 0.12, 0.14), 0.14, 5, 2));
        kit::point(self.cable.get(), 0, ANCHOR, 5);
        self.plug(PLUG);
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        for s in &mut self.sockets { s.1.tick(i.dt); }
        if self.done { return; }
        self.drag |= i.pressed && i.at.distance(at(self.plug.get()) + GRIP) < 0.55;
        if !self.drag { return; }
        self.plug(i.at - GRIP);
        if i.down { return; }
        self.drag = false;
        match self.sockets.iter().rposition(|s| i.at.distance(s.0) < 0.5) {
            Some(n) if n == self.right => { let (p, s) = &self.sockets[n]; s.paint(Color::rgb(0.7, 1.0, 0.7)); self.plug(*p - v2(0.62, 0.0)); self.done = true; }
            n => { if let Some(n) = n { self.sockets[n].1.hit(); self.errors += 1; } self.plug(PLUG); }
        }
    }
    fn progress(&self) -> f32 { 0.0 }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { self.script.drag(PLUG + GRIP, self.sockets[self.right].0, 0.5); }
        self.script.next(dt)
    }
}
#[test]
fn every_room_once() {
    let mut d = dice(5);
    for n in 0..50 {
        let target = (n % 3 > 0).then_some(if n % 3 == 1 { SystemTypes::Shields } else { SystemTypes::Admin });
        let (l, right) = rooms(target, &|s| s.0.to_string(), &mut d);
        assert_eq!(l.len(), 6);
        if let Some(t) = target { assert_eq!(l[right], t); }
        assert!((0..6).all(|i| !l[i + 1..].contains(&l[i])));
        // both engines are the boathouse
        let name = |s: SystemTypes| if s == SystemTypes::UpperEngine || s == SystemTypes::LowerEngine { "Boathouse".to_string() } else { s.0.to_string() };
        let (l, right) = rooms(Some(SystemTypes::LowerEngine), &name, &mut d);
        assert!(l[right] == SystemTypes::LowerEngine && l.len() == 6 && !l.contains(&SystemTypes::UpperEngine));
    }
}
