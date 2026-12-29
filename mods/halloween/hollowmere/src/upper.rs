//! The six games of the upper floor (C# HollowmereUpperTasks and .Games): records into drawers, photos in the darkroom, the dress on the form,
//! the tape in the projector, toys into the chest, the bathtub. Each one solves the whole task.
use crate::sound::*;
use atlas_base::games::Input;
use atlas_base::map::Def;
use atlas_base::prelude::*;

const TASKS: [(TaskTypes, &str); 6] = [(TaskTypes::SortRecords, "records"), (TaskTypes::DevelopPhotos, "photos"), (TaskTypes::DressMannequin, "dress"), (TaskTypes::RewindTapes, "tapes"), (TaskTypes::PutAwayRifles, "toys"), (TaskTypes::StartFans, "bath")];
static GAMES: &[Game] = &[
    Game("records", "", |_| Box::<Records>::default()), Game("photos", "", |_| Box::<Photos>::default()), Game("dress", "", |_| Box::<Dress>::default()),
    Game("tapes", "", |_| Box::<Tapes>::default()), Game("toys", "", |_| Box::<Toys>::default()), Game("bath", "", |_| Box::<Bath>::default()),
];
pub fn start() { games::add(GAMES) }
pub fn apply(d: &mut Def) { for (t, k) in TASKS { crate::map::put(&mut d.games, t, k.to_string()); } }

// one game does all of it: the task list must not count steps
every_frame! { STEPS @16; while { crate::map::active() } {
    if !crate::options::upper() { return; }
    let Some(me) = now::me() else { return };
    for t in me.myTasks().iter().filter(|t| t.alive() && TASKS.iter().any(|k| k.0 == t.TaskType())) {
        let Some(n) = t.cast::<NormalPlayerTask>().some() else { continue };
        if !n.IsComplete() && n.taskStep() == 0 && n.MaxStep() > 1 { n.set_MaxStep(1); n.set_ShowTaskStep(false); }
    }
} }

// ---------------------------------------------------------------------------------------------- what the games share

fn roll(a: f32, b: f32) -> f32 { Random::Range(a, b) }
fn pick(n: usize) -> usize { Random::Range_Int32_Int32(0, n as i32) as usize }
fn smooth(k: f32) -> f32 { k * k * (3.0 - 2.0 * k) }
fn towards(from: f32, to: f32, by: f32) -> f32 { from + (to - from).clamp(-by, by) }
fn put(t: Transform, p: Vector2) { t.set_localPosition(p.xy0().with_z(t.localPosition().z)) }
fn layer(r: SpriteRenderer, order: i32) { kit::set_order(r.transform(), order); r.set_sortingOrder(order); }
fn tilt(t: Transform, degrees: f32) { t.set_localEulerAngles(v3(0.0, 0.0, degrees)) }
fn size(t: Transform, s: f32) { t.set_localScale(v3(s, s, s)) }
/// Places that do not touch each other, at most as hard as that works.
fn scatter(n: usize, x: (f32, f32), y: (f32, f32), apart: f32) -> Vec<Vector2> {
    let mut all: Vec<Vector2> = Vec::new();
    for guard in 0..4000 {
        if all.len() >= n { break; }
        let p = v2(roll(x.0, x.1), roll(y.0, y.1));
        if guard > 3000 || all.iter().all(|q| (p - *q).magnitude() >= apart) { all.push(p); }
    }
    all
}

#[derive(Default)]
struct Piece { r: Gc<SpriteRenderer>, home: Vector2, at: Vector2, grab: f32, tag: usize, tag2: usize, gone: bool, order: i32, base: i32, scale: f32, fly: Option<(Vector2, Vector2, f32, f32, u8)> }
impl Piece {
    fn new(r: SpriteRenderer, at: Vector2, order: i32, grab: f32) -> Piece {
        put(r.transform(), at);
        Piece { r: Gc::new(r), home: at, at, grab, order, base: order, scale: 1.0, ..Default::default() }
    }
    fn set(&mut self, p: Vector2) { self.at = p; put(self.r.transform(), p); }
    fn fly(&mut self, to: Vector2, seconds: f32, then: u8) { self.fly = Some((self.at, to, seconds.max(0.01), 0.0, then)); }
    /// The number it flew for, when it has arrived.
    fn tick(&mut self, dt: f32) -> Option<u8> {
        let (from, to, t, then) = self.fly.as_mut().map(|f| { f.3 += dt / f.2; (f.0, f.1, f.3, f.4) })?;
        self.set(Vector2::lerp(from, to, smooth(t.clamp(0.0, 1.0))));
        if t < 1.0 { return None; }
        self.fly = None;
        Some(then)
    }
    fn order(&mut self, o: i32) { self.order = o; layer(self.r.get(), o); }
}
/// The mouse that takes, carries and drops pieces.
#[derive(Default)]
struct Hand { held: Option<usize>, offset: Vector2 }
impl Hand {
    /// The piece let go of in this frame.
    fn tick(&mut self, l: &mut [Piece], i: Input, can: impl Fn(usize) -> bool) -> Option<usize> {
        if i.pressed && self.held.is_none() {
            let top = l.iter().enumerate().filter(|(n, p)| !p.gone && p.fly.is_none() && can(*n) && (p.at - i.at).magnitude() < p.grab).max_by_key(|(_, p)| p.order).map(|e| e.0);
            if let Some(n) = top {
                self.held = Some(n);
                self.offset = l[n].at - i.at;
                l[n].order(40);
                CLICK.play(0.35);
            }
        }
        let n = self.held?;
        if i.down { l[n].set(i.at + self.offset); return None; }
        self.held = None;
        let base = l[n].base;
        l[n].order(base);
        Some(n)
    }
}
/// Moves every piece that flies; the numbers of those that arrived.
fn flights(l: &mut [Piece], dt: f32) -> Vec<(usize, u8)> { l.iter_mut().enumerate().filter_map(|(n, p)| p.tick(dt).map(|w| (n, w))).collect() }
const NOTHING: u8 = 0;

// ---------------------------------------------------------------------------------------------- records into drawers

const DRAWERS: [Vector2; 3] = [v2(2.4, 1.3), v2(2.4, 0.0), v2(2.4, -1.3)];
#[derive(Default)]
struct Records { pieces: Vec<Piece>, hand: Hand, drawers: Vec<Gc<SpriteRenderer>>, out: [f32; 3], shake: [f32; 3], filed: usize, total: usize, since: Option<f32>, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Records {
    fn drawer_at(p: Vector2) -> Option<usize> { (0..3).find(|&i| (p.x - DRAWERS[i].x).abs() < 0.95 && (p.y - DRAWERS[i].y).abs() < 0.6) }
}
impl Mechanic for Records {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_up_records_bg.png", Vector2::ZERO, 0);
        for i in 0..3 { self.drawers.push(Gc::new(k.sprite(root, &format!("task_up_records_drawer_{i}.png"), DRAWERS[i], 3))); }
        let mut picks: Vec<(usize, usize)> = (0..3).map(|d| (d, pick(3))).collect();
        let mut rest: Vec<(usize, usize)> = (0..3).flat_map(|d| (0..3).map(move |i| (d, i))).filter(|c| !picks.contains(c)).collect();
        for _ in 0..2 { picks.push(rest.remove(pick(rest.len()))); }
        let spots = scatter(picks.len(), (-2.75, 0.45), (-1.65, 1.45), 1.05);
        for (n, ((d, i), at)) in picks.into_iter().zip(spots).enumerate() {
            let r = k.sprite(root, &format!("task_up_records_card_{d}_{i}.png"), at, 10 + n as i32);
            tilt(r.transform(), roll(-8.0, 8.0));
            let mut p = Piece::new(r, at, 10 + n as i32, 0.6);
            p.tag = d;
            self.pieces.push(p);
        }
        self.total = self.pieces.len();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        for (n, what) in flights(&mut self.pieces, i.dt) {
            if what == NOTHING { continue; }
            self.pieces[n].r.set_enabled(false);
            self.filed += 1;
            CLACK.play(0.5);
            if self.filed >= self.total { self.since = Some(0.0); }
        }
        if !self.done {
            if let Some(n) = self.hand.tick(&mut self.pieces, i, |_| true) {
                if let Some(d) = Self::drawer_at(self.pieces[n].at) {
                    let p = &mut self.pieces[n];
                    if d == p.tag {
                        p.gone = true;
                        self.out[d] = 1.0;
                        p.order(2);
                        p.fly(DRAWERS[d] + v2(-0.1, 0.05), 0.25, 1);
                    } else {
                        self.shake[d] = 0.4;
                        THUD.play(0.45);
                        p.fly(p.home, 0.3, NOTHING);
                    }
                }
            }
        }
        let hover = self.hand.held.and_then(|h| Self::drawer_at(self.pieces[h].at));
        for d in 0..3 {
            self.out[d] = towards(self.out[d], if hover == Some(d) { 0.6 } else { 0.0 }, i.dt * 3.0);
            self.shake[d] = (self.shake[d] - i.dt).max(0.0);
            let sx = if self.shake[d] > 0.0 { (engine::real_time() * 60.0).sin() * 0.05 } else { 0.0 };
            put(self.drawers[d].transform(), DRAWERS[d] + v2(-self.out[d] * 0.3 + sx, 0.0));
        }
        if let Some(t) = &mut self.since { *t += i.dt; self.done |= *t > 0.35; }
    }
    fn progress(&self) -> f32 { if self.total == 0 { 0.0 } else { self.filed as f32 / self.total as f32 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            if let Some(p) = self.pieces.iter().find(|p| !p.gone && p.fly.is_none()) { self.script.drag(p.at, DRAWERS[p.tag], 0.45).wait(DRAWERS[p.tag], 0.35); }
        }
        self.script.next(dt)
    }
}

// ---------------------------------------------------------------------------------------------- photos in the darkroom

const TRAYS: [Vector2; 3] = [v2(-2.15, -1.2), v2(0.0, -1.2), v2(2.15, -1.2)];
const STACK: Vector2 = v2(-2.6, 0.8);
const PEGS: [Vector2; 2] = [v2(-0.9, 1.95), v2(1.5, 1.95)];
const SOAK: f32 = 1.3;
const HUNG: u8 = 1;
#[derive(Default)]
struct Photos {
    pieces: Vec<Piece>, hand: Hand, image: Gc<SpriteRenderer>, back: Gc<SpriteRenderer>, bar: Gc<SpriteRenderer>, hint: Gc<SpriteRenderer>, hung: usize, need: usize, tray: Option<usize>, soak: f32, hint_t: f32,
    since: Option<f32>, done: bool, swing: Vec<(Gc<SpriteRenderer>, f32)>, #[cfg(feature = "play")] script: kit::Script,
}
impl Photos {
    fn fresh(&mut self, k: &Kit) {
        let r = k.sprite(k.root.get(), "task_up_photos_paper.png", STACK, 12);
        self.pieces.push(Piece::new(r, STACK, 12, 0.65));
        let img = k.sprite(r.gameObject(), &format!("task_up_photos_img_{}.png", self.hung % 2), Vector2::ZERO, 13);
        img.transform().set_localPosition(v3(0.0, 0.0, -0.005));
        img.set_color(Color::new(1.0, 1.0, 1.0, 0.0));
        self.image = Gc::new(img);
        (self.need, self.tray, self.soak) = (0, None, 0.0);
    }
    fn gauge(&self, at: Option<Vector2>) {
        self.back.set_enabled(at.is_some());
        self.bar.set_enabled(at.is_some());
        if let Some(at) = at { put(self.back.transform(), at); put(self.bar.transform(), at + v2(-0.58, 0.0)); }
    }
    fn soaking(&self) -> bool { self.tray.is_some() && self.soak < 1.0 }
}
impl Mechanic for Photos {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_up_photos_bg.png", Vector2::ZERO, 0);
        self.back = Gc::new(k.sprite(root, "task_up_bar_bg.png", Vector2::ZERO, 20));
        self.bar = Gc::new(k.sprite_at(root, "task_up_bar_fill.png", 100.0, Vector2::ZERO, 21, v2(0.0, 0.5)));
        self.gauge(None);
        self.fresh(k);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let mut pinned = false;
        for (_, what) in flights(&mut self.pieces, i.dt) { pinned |= what == HUNG; }
        if pinned {
            let slot = PEGS[self.hung.min(1)];
            k.sprite(k.root.get(), "task_up_photos_peg.png", slot + v2(0.0, 0.02), 15);
            if let Some(p) = self.pieces.last() { self.swing.push((p.r.clone(), 0.0)); }
            self.hung += 1;
            CLICK.play(0.5);
            if self.hung >= 2 { self.since = Some(0.0); } else { self.fresh(k); }
        }
        let current = self.pieces.len() - 1;
        if !self.done {
            let locked = self.soaking();
            if let Some(n) = self.hand.tick(&mut self.pieces, i, |n| n == current && !locked) {
                let p = self.pieces[n].at;
                if self.need < 3 {
                    match (0..3).find(|&t| (p.x - TRAYS[t].x).abs() <= 0.95 && (p.y - TRAYS[t].y).abs() <= 0.65) {
                        Some(t) if t == self.need => {
                            let spot = TRAYS[t] + v2(0.0, 0.05);
                            self.pieces[n].fly(spot, 0.15, NOTHING);
                            self.pieces[n].home = spot;
                            (self.tray, self.soak) = (Some(t), 0.0);
                            self.gauge(Some(TRAYS[t] + v2(0.0, -0.78)));
                            SPLASH.play(0.35);
                        }
                        Some(_) => { THUD.play(0.45); let h = self.pieces[n].home; self.pieces[n].fly(h, 0.3, NOTHING); }
                        None => { let h = self.pieces[n].home; self.pieces[n].fly(h, 0.3, NOTHING); }
                    }
                } else {
                    let slot = PEGS[self.hung.min(1)] + v2(0.0, -0.55);
                    let piece = &mut self.pieces[n];
                    if (p - slot).magnitude() < 0.85 || p.y > 0.35 { piece.gone = true; piece.fly(slot, 0.15, HUNG); } else { let h = piece.home; piece.fly(h, 0.3, NOTHING); }
                }
            }
        }
        let idle = self.hand.held.is_none() && self.pieces.last().is_some_and(|p| p.fly.is_none());
        if let Some(t) = self.tray.filter(|_| self.soak < 1.0 && idle) {
            self.soak = (self.soak + i.dt / SOAK).min(1.0);
            self.bar.transform().set_localScale(v3(self.soak, 1.0, 1.0));
            if t == 0 { self.image.set_color(Color::new(1.0, 1.0, 1.0, smooth(self.soak))); }
            if t == 1 { self.image.set_color(Color::new(1.0, 1.0 - 0.15 * (self.soak * core::f32::consts::PI).sin(), 1.0, 1.0)); }
            if self.soak >= 1.0 { self.need = t + 1; DING.play(0.35); self.bar.set_color(Color::rgb(0.55, 1.0, 0.6)); }
        }
        if self.hand.held == Some(current) && self.tray.is_some() { self.tray = None; self.gauge(None); self.bar.set_color(Color::WHITE); }
        if let Some(p) = self.pieces.last() { self.image.set_sortingOrder(p.order + 1); }
        for (r, t) in &mut self.swing {
            *t += i.dt;
            tilt(r.transform(), (*t * 5.0).sin() * 8.0 * (-*t * 1.6).exp());
        }
        let wanted = self.need >= 3 && self.hung < 2 && self.pieces.last().is_some_and(|p| !p.gone);
        if wanted && !self.hint.alive() { self.hint = Gc::new(k.sprite(k.root.get(), "task_up_photos_peg.png", PEGS[self.hung] + v2(0.0, 0.02), 14)); }
        if self.hint.alive() {
            self.hint.set_enabled(wanted);
            if wanted {
                put(self.hint.transform(), PEGS[self.hung] + v2(0.0, 0.02));
                self.hint_t += i.dt;
                self.hint.set_color(Color::new(1.0, 1.0, 1.0, 0.35 + 0.35 * (self.hint_t * 6.0).sin()));
            }
        }
        if let Some(t) = &mut self.since { *t += i.dt; self.done |= *t > 0.5; }
    }
    fn progress(&self) -> f32 { (self.hung * 4 + self.need) as f32 / 8.0 }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() && !self.soaking() {
            if let Some(p) = self.pieces.last().filter(|p| !p.gone && p.fly.is_none()) {
                let to = if self.need < 3 { TRAYS[self.need] } else { PEGS[self.hung.min(1)] + v2(0.0, -0.55) };
                self.script.drag(p.at, to, 0.45).wait(to, 0.35);
            }
        }
        self.script.next(dt)
    }
}

// ---------------------------------------------------------------------------------------------- the dress on the form

const SLOT: [&str; 3] = ["gown", "sash", "veil"];
const WORN: [Vector2; 3] = [v2(0.3, -0.55), v2(0.3, -0.33), v2(0.3, 0.65)];
const WORN_ORDER: [i32; 3] = [5, 6, 7];
const RACK_Y: [f32; 3] = [-1.45, -0.15, 1.15];
const RACK_SCALE: [f32; 3] = [0.42, 0.55, 0.5];
const CARD: [Vector2; 3] = [v2(2.65, -0.55), v2(2.65, 0.45), v2(2.65, 1.25)];
const CARD_SCALE: [f32; 3] = [0.3, 0.45, 0.3];
#[derive(Default)]
struct Dress { pieces: Vec<Piece>, hand: Hand, target: [usize; 3], placed: [bool; 3], count: usize, since: Option<f32>, done: bool, grow: Vec<(usize, f32, f32, f32)>, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for Dress {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_up_dress_bg.png", Vector2::ZERO, 0);
        for s in 0..3 {
            self.target[s] = pick(2);
            size(k.sprite(root, &format!("task_up_dress_{}_{}.png", SLOT[s], self.target[s]), CARD[s], 3).transform(), CARD_SCALE[s]);
            let swap = pick(2);
            for c in 0..2 {
                let at = v2(if c ^ swap == 0 { -2.75 } else { -1.8 }, RACK_Y[s]);
                let order = 10 + (s * 2 + c) as i32;
                let r = k.sprite(root, &format!("task_up_dress_{}_{c}.png", SLOT[s]), at, order);
                size(r.transform(), RACK_SCALE[s]);
                let mut p = Piece::new(r, at, order, 0.5);
                (p.tag, p.tag2, p.scale) = (s, c, RACK_SCALE[s]);
                self.pieces.push(p);
            }
        }
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        for (_, what) in flights(&mut self.pieces, i.dt) {
            if what == NOTHING { continue; }
            self.count += 1;
            if self.count >= 3 { self.since = Some(0.0); }
        }
        if !self.done {
            if let Some(n) = self.hand.tick(&mut self.pieces, i, |_| true) {
                let p = &mut self.pieces[n];
                let (s, on) = (p.tag, (p.at.x - 0.3).abs() < 1.15 && p.at.y > -2.3 && p.at.y < 2.2);
                if on && !self.placed[s] && p.tag2 == self.target[s] {
                    self.placed[s] = true;
                    p.gone = true;
                    p.base = WORN_ORDER[s];
                    p.order(WORN_ORDER[s]);
                    p.fly(WORN[s], 0.2, 1);
                    self.grow.push((n, RACK_SCALE[s], 1.0, 0.0));
                    POP.play(0.5);
                } else {
                    if on { THUD.play(0.45); }
                    let h = p.home;
                    p.fly(h, 0.3, NOTHING);
                }
            }
        }
        for (n, a, b, at) in &mut self.grow {
            *at = (*at + i.dt / 0.25).min(1.0);
            let p = &mut self.pieces[*n];
            p.scale = *a + (*b - *a) * smooth(*at);
            size(p.r.transform(), p.scale);
        }
        let held = self.hand.held;
        for (n, p) in self.pieces.iter_mut().enumerate().filter(|(_, p)| !p.gone) {
            let wanted = if held == Some(n) && (p.at.x - 0.3).abs() < 1.3 { 1.0 } else { RACK_SCALE[p.tag] };
            let next = towards(p.scale, wanted, i.dt * 4.0);
            if next != p.scale { p.scale = next; size(p.r.transform(), next); }
        }
        if let Some(t) = &mut self.since { *t += i.dt; self.done |= *t > 0.6; }
    }
    fn progress(&self) -> f32 { self.count as f32 / 3.0 }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            if let Some(s) = (0..3).find(|&s| !self.placed[s]) {
                if let Some(p) = self.pieces.iter().find(|p| !p.gone && p.fly.is_none() && p.tag == s && p.tag2 == self.target[s]) { self.script.drag(p.at, WORN[s], 0.45).wait(WORN[s], 0.35); }
            }
        }
        self.script.next(dt)
    }
}

// ---------------------------------------------------------------------------------------------- the tape in the projector

const CRANK: Vector2 = v2(2.45, -0.35);
const SCREEN: Vector2 = v2(-0.9, 0.85);
const BUTTON: Vector2 = v2(0.75, -1.35);
const REELS: [Vector2; 2] = [v2(-2.05, -1.35), v2(-0.85, -1.35)];
const LAMPS: [Vector2; 3] = [v2(1.95, 1.95), v2(2.45, 1.95), v2(2.95, 1.95)];
const TURNS: f32 = 1440.0;
const HITS: usize = 3;
#[derive(Default)]
struct Tapes {
    crank: Gc<SpriteRenderer>, noise: Gc<SpriteRenderer>, room: Gc<SpriteRenderer>, ghost: Gc<SpriteRenderer>, button: Gc<SpriteRenderer>, flash: Gc<SpriteRenderer>, back: Gc<SpriteRenderer>, bar: Gc<SpriteRenderer>,
    reels: Vec<Gc<SpriteRenderer>>, lamps: Vec<Gc<SpriteRenderer>>, degrees: f32, last: f32, clock: f32, next_ghost: f32, ghost_until: f32, flash_t: f32, pressed_t: f32, shown_down: bool, grabbing: bool, second: bool, marked: bool, hits: usize,
    since: Option<f32>, done: bool, #[cfg(feature = "play")] turning: f32, #[cfg(feature = "play")] tapping: f32,
}
impl Mechanic for Tapes {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let one = |f: &str, p: Vector2, o: i32| Gc::new(k.sprite(root, f, p, o));
        k.sprite(root, "task_up_tapes_bg.png", Vector2::ZERO, 0);
        self.room = one("task_up_tapes_room.png", SCREEN, 2);
        self.ghost = one("task_up_tapes_ghost_0.png", SCREEN, 3);
        self.ghost.set_enabled(false);
        self.noise = one("task_up_tapes_static.png", SCREEN, 4);
        self.flash = one("task_up_tapes_flash.png", SCREEN, 5);
        self.flash.set_color(Color::new(1.0, 1.0, 1.0, 0.0));
        k.sprite(root, "task_up_tapes_glass.png", SCREEN, 6);
        for p in REELS { self.reels.push(one("task_up_tapes_reel.png", p, 3)); }
        self.button = one("task_up_tapes_btn.png", BUTTON, 3);
        for p in LAMPS { self.lamps.push(one("task_up_tapes_lamp_off.png", p, 3)); }
        self.crank = one("task_up_tapes_crank.png", CRANK, 5);
        self.back = one("task_up_bar_bg.png", SCREEN + v2(0.0, -1.3), 7);
        self.bar = Gc::new(k.sprite_at(root, "task_up_bar_fill.png", 100.0, SCREEN + v2(-0.58, -1.3), 8, v2(0.0, 0.5)));
        self.bar.transform().set_localScale(v3(0.0, 1.0, 1.0));
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        if !self.second {
            let d = i.at - CRANK;
            let angle = d.y.atan2(d.x).to_degrees();
            if i.pressed && d.magnitude() > 0.3 && d.magnitude() < 1.3 { self.grabbing = true; self.last = angle; }
            if !i.down { self.grabbing = false; }
            if self.grabbing && !self.done {
                let delta = kit::turn(self.last, angle);
                self.last = angle;
                if delta > 0.0 && delta < 60.0 {
                    self.degrees += delta;
                    tilt(self.crank.transform(), self.degrees);
                    let at = (self.degrees / TURNS).clamp(0.0, 1.0);
                    for (n, (speed, from, to)) in [(2.2, 0.7, 1.25), (1.6, 1.25, 0.7)].into_iter().enumerate() {
                        tilt(self.reels[n].transform(), self.degrees * speed);
                        size(self.reels[n].transform(), from + (to - from) * at);
                    }
                    self.bar.transform().set_localScale(v3(at, 1.0, 1.0));
                }
            }
            put(self.noise.transform(), SCREEN + v2((self.clock * 37.0).sin() * 0.03, (self.clock * 23.0).sin() * 0.03));
            self.noise.set_color(Color::new(1.0, 1.0, 1.0, if self.grabbing { 1.0 } else { 0.85 }));
            if self.degrees >= TURNS {
                self.second = true;
                self.grabbing = false;
                self.noise.set_enabled(false);
                self.back.set_enabled(false);
                self.bar.set_enabled(false);
                self.next_ghost = self.clock + 0.9;
                DING.play(0.4);
            }
            return;
        }
        let dim = if atlas_base::calm::on() { 0.2 } else { 1.0 };
        if !self.done && self.clock >= self.next_ghost && !self.ghost.enabled() {
            self.ghost.set_sprite(k.picture(&format!("task_up_tapes_ghost_{}.png", pick(3))));
            self.ghost.set_enabled(true);
            self.marked = false;
            self.ghost_until = self.clock + 1.15;
            WHOOSH.play(0.25);
        }
        if self.ghost.enabled() && self.clock >= self.ghost_until {
            self.ghost.set_enabled(false);
            self.next_ghost = self.clock + 1.0 + roll(0.0, 1.2);
        }
        self.room.set_color(Color::new(1.0, 1.0, 1.0, 0.92 + 0.08 * (self.clock * 31.0).sin()));
        if i.pressed && !self.done && (i.at.x - BUTTON.x).abs() < 0.5 && (i.at.y - BUTTON.y).abs() < 0.38 {
            self.pressed_t = 0.15;
            if self.ghost.enabled() && !self.marked {
                self.marked = true;
                self.lamps[self.hits.min(2)].set_sprite(k.picture("task_up_tapes_lamp_on.png"));
                self.hits += 1;
                self.flash_t = 0.35;
                self.flash.set_color(Color::new(1.0, 1.0, 1.0, 0.7 * dim));
                CHIME.play(0.45);
                if self.hits >= HITS { self.since = Some(0.0); }
            } else {
                self.flash_t = 0.3;
                self.flash.set_color(Color::new(1.0, 0.2, 0.2, 0.5 * dim));
                THUD.play(0.4);
            }
        }
        self.pressed_t = (self.pressed_t - i.dt).max(0.0);
        let down = self.pressed_t > 0.0;
        if down != self.shown_down { self.shown_down = down; self.button.set_sprite(k.picture(if down { "task_up_tapes_btn_down.png" } else { "task_up_tapes_btn.png" })); }
        if self.flash_t > 0.0 {
            self.flash_t -= i.dt;
            let mut c = self.flash.color();
            c.a = (self.flash_t / 0.35).max(0.0) * 0.7 * dim;
            self.flash.set_color(c);
        }
        if let Some(t) = &mut self.since { *t += i.dt; self.done |= *t > 0.6; }
    }
    fn progress(&self) -> f32 { if self.second { 0.5 + 0.5 * self.hits as f32 / HITS as f32 } else { 0.5 * (self.degrees / TURNS).clamp(0.0, 1.0) } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.turning += dt;
        if !self.second {
            let a = self.turning * 1.3 * core::f32::consts::TAU;
            return (CRANK + v2(a.cos(), a.sin()) * 0.72, self.turning > 0.1);
        }
        self.tapping = (self.tapping - dt).max(0.0);
        if self.ghost.enabled() && !self.marked && self.clock - (self.ghost_until - 1.15) > 0.25 && self.tapping <= 0.0 { self.tapping = 0.12; }
        (BUTTON, self.tapping > 0.04)
    }
}

// ---------------------------------------------------------------------------------------------- toys into the chest

const TOYS: [&str; 5] = ["blocks", "ball", "train", "doll", "jack"];
const DOLL: usize = 3;
const CHEST: Vector2 = v2(2.25, -1.15);
const IN: u8 = 1;
#[derive(Default)]
struct Toys {
    pieces: Vec<Piece>, hand: Hand, lid: Gc<SpriteRenderer>, shut: Gc<SpriteRenderer>, stored: usize, popped: bool, closing: bool, closed_t: f32, pop_t: Option<f32>, jump: Option<(Vector2, Vector2, f32)>,
    done: bool, #[cfg(feature = "play")] script: kit::Script,
}
impl Toys {
    fn in_chest(p: Vector2) -> bool { (p.x - CHEST.x).abs() < 1.2 && (p.y - CHEST.y).abs() < 0.75 }
}
impl Mechanic for Toys {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_up_toys_bg.png", Vector2::ZERO, 0);
        self.lid = Gc::new(k.sprite(root, "task_up_toys_lid.png", CHEST + v2(0.0, 0.95), 2));
        k.sprite(root, "task_up_toys_chestfront.png", CHEST + v2(0.0, -0.35), 30);
        self.shut = Gc::new(k.sprite(root, "task_up_toys_lid_closed.png", CHEST + v2(0.0, 0.1), 31));
        self.shut.set_enabled(false);
        let spots = scatter(TOYS.len(), (-2.8, 0.6), (-1.7, 1.5), 1.05);
        for (n, (toy, at)) in TOYS.iter().zip(spots).enumerate() {
            let r = k.sprite(root, &format!("task_up_toy_{toy}.png"), at, 10 + n as i32);
            let mut p = Piece::new(r, at, 10 + n as i32, 0.6);
            p.tag = n;
            self.pieces.push(p);
        }
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        for (_, what) in flights(&mut self.pieces, i.dt) {
            if what != IN { continue; }
            self.stored += 1;
            THUD.play(0.4);
            if !self.popped && self.pieces.get(DOLL).is_some_and(|d| d.gone) && self.stored >= 4 { self.pop_t = Some(0.0); }
            else if self.stored >= 5 && self.popped { self.closing = true; self.closed_t = 0.0; }
        }
        if !self.done {
            let (closing, popping) = (self.closing, self.pop_t.is_some());
            if let Some(n) = self.hand.tick(&mut self.pieces, i, |n| !closing && !(n == DOLL && popping)) {
                if Self::in_chest(self.pieces[n].at) {
                    self.pieces[n].gone = true;
                    self.pieces[n].order(20 + self.stored as i32);
                    let spot = CHEST + v2(roll(-0.7, 0.7), roll(0.0, 0.3));
                    self.pieces[n].fly(spot, 0.18, IN);
                }
            }
        }
        if let Some(t) = &mut self.pop_t {
            *t += i.dt;
            let t = *t;
            if t > 0.55 && self.jump.is_none() {
                self.popped = true;
                self.stored = self.stored.saturating_sub(1);
                let to = v2(-1.6 + roll(0.0, 1.8), -1.2 + roll(0.0, 2.2));
                self.jump = Some((self.pieces[DOLL].at, to, 0.0001));
                self.pieces[DOLL].order(35);
                CREAK.play(0.6);
            }
            if t < 0.55 { tilt(self.pieces[DOLL].r.transform(), (t * 50.0).sin() * 12.0); }
        }
        if let Some((from, to, mut at)) = self.jump {
            at = (at + i.dt / 0.7).min(1.0);
            let doll = &mut self.pieces[DOLL];
            doll.set(Vector2::lerp(from, to, at) + v2(0.0, (at * core::f32::consts::PI).sin() * 1.4));
            tilt(doll.r.transform(), at * 360.0);
            self.jump = Some((from, to, at));
            if at >= 1.0 {
                tilt(doll.r.transform(), 0.0);
                doll.home = to;
                let base = doll.base;
                doll.order(base);
                doll.gone = false;
                (self.pop_t, self.jump) = (None, None);
            }
        }
        if self.closing {
            self.closed_t += i.dt;
            self.lid.transform().set_localScale(v3(1.0, (1.0 - self.closed_t / 0.25).max(0.0), 1.0));
            if self.closed_t > 0.25 && !self.shut.enabled() { self.shut.set_enabled(true); self.lid.set_enabled(false); SLAM.play(0.45); }
            self.done |= self.closed_t > 0.75;
        }
    }
    fn progress(&self) -> f32 { self.stored.min(5) as f32 / 5.0 * if self.popped { 1.0 } else { 0.9 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() && !self.closing {
            let popping = self.pop_t.is_some();
            if let Some(p) = self.pieces.iter().enumerate().find(|(n, p)| !p.gone && p.fly.is_none() && !(*n == DOLL && popping)).map(|e| e.1) { self.script.drag(p.at, CHEST, 0.45).wait(CHEST, 0.35); }
        }
        self.script.next(dt)
    }
}

// ---------------------------------------------------------------------------------------------- the bathtub

const ANCHOR: Vector2 = v2(2.55, 0.55);
const RING_REST: Vector2 = v2(2.55, -0.45);
const PULL_Y: f32 = -1.75;
const PULL_MIN: f32 = -2.05;
const DRAIN: Vector2 = v2(1.25, -0.75);
const STAINS: [Vector2; 6] = [v2(-2.0, -0.45), v2(-1.0, -0.95), v2(0.0, -0.35), v2(0.85, -0.9), v2(-1.55, 0.1), v2(0.6, 0.05)];
struct Stain { r: Gc<SpriteRenderer>, spark: Gc<SpriteRenderer>, dirt: f32, spark_t: f32, at: Vector2 }
#[derive(Default)]
struct Bath {
    water: Gc<SpriteRenderer>, swirl: Gc<SpriteRenderer>, ring: Gc<SpriteRenderer>, chain: Gc<SpriteRenderer>, plug: Gc<SpriteRenderer>, sponge: Gc<SpriteRenderer>, stains: Vec<Stain>, ring_at: Vector2, last: Option<Vector2>,
    grab: bool, pulled: bool, drained: bool, drain: f32, since: Option<f32>, done: bool, #[cfg(feature = "play")] t: f32,
}
impl Bath {
    fn chain_up(&self) {
        put(self.ring.transform(), self.ring_at);
        let len = (ANCHOR.y - self.ring_at.y).max(0.1);
        self.chain.transform().set_localScale(v3(1.0, len / 1.3, 1.0));
        put(self.chain.transform(), v2(self.ring_at.x, ANCHOR.y));
    }
}
impl Mechanic for Bath {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let one = |f: &str, p: Vector2, o: i32| Gc::new(k.sprite(root, f, p, o));
        k.sprite(root, "task_up_bath_bg.png", Vector2::ZERO, 0);
        let mut spots = STAINS.to_vec();
        for n in 0..4 {
            let at = spots.remove(pick(spots.len()));
            let r = one(&format!("task_up_bath_stain_{}.png", n % 3), at, 2);
            tilt(r.transform(), roll(-20.0, 20.0));
            let spark = one("task_up_sparkle.png", at, 9);
            spark.set_enabled(false);
            self.stains.push(Stain { r, spark, dirt: 1.0, spark_t: 0.0, at });
        }
        self.water = one("task_up_bath_water.png", v2(-0.3, -0.4), 4);
        self.swirl = one("task_up_bath_swirl.png", DRAIN, 5);
        self.swirl.set_color(Color::new(1.0, 1.0, 1.0, 0.0));
        self.plug = one("task_up_bath_plug.png", DRAIN, 6);
        self.plug.set_enabled(false);
        k.sprite(root, "task_up_bath_rim.png", Vector2::ZERO, 7);
        self.chain = Gc::new(k.sprite_at(root, "task_up_bath_chain.png", 100.0, ANCHOR, 8, v2(0.5, 1.0)));
        self.ring = one("task_up_bath_ring.png", RING_REST, 9);
        self.sponge = one("task_up_bath_sponge.png", v2(2.6, -1.9), 25);
        self.sponge.set_enabled(false);
        self.ring_at = RING_REST;
        self.chain_up();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if !self.pulled {
            if i.pressed && (i.at - self.ring_at).magnitude() < 0.5 { self.grab = true; }
            if !i.down { self.grab = false; }
            self.ring_at = if self.grab { v2(RING_REST.x, i.at.y.clamp(PULL_MIN, RING_REST.y)) } else { v2(RING_REST.x, towards(self.ring_at.y, RING_REST.y, i.dt * 4.0)) };
            if self.ring_at.y <= PULL_Y {
                self.pulled = true;
                self.grab = false;
                self.plug.set_enabled(true);
                put(self.plug.transform(), v2(2.3, 0.42));
                POP.play(0.6);
                RUSH.play(0.4);
            }
            self.chain_up();
            return;
        }
        if !self.drained {
            self.drain = (self.drain + i.dt / 2.4).min(1.0);
            let k = 1.0 - self.drain;
            self.water.transform().set_localScale(v3(0.15 + 0.85 * k, 0.1 + 0.9 * k, 1.0));
            put(self.water.transform(), v2(DRAIN.x + (-0.3 - DRAIN.x) * k, DRAIN.y + (-0.4 - DRAIN.y) * k));
            self.water.set_color(Color::new(1.0, 1.0, 1.0, (k * 1.4).clamp(0.0, 1.0)));
            self.swirl.set_color(Color::new(1.0, 1.0, 1.0, (self.drain * core::f32::consts::PI).sin() * 0.9));
            tilt(self.swirl.transform(), -self.drain * 900.0);
            self.ring_at = v2(RING_REST.x, towards(self.ring_at.y, RING_REST.y, i.dt * 2.0));
            self.chain_up();
            if self.drain >= 1.0 { self.drained = true; self.water.set_enabled(false); self.swirl.set_enabled(false); self.sponge.set_enabled(true); }
            return;
        }
        put(self.sponge.transform(), i.at + v2(0.05, -0.05));
        tilt(self.sponge.transform(), if i.down { (engine::real_time() * 25.0).sin() * 10.0 } else { 0.0 });
        let moved = self.last.filter(|_| i.down).map_or(0.0, |l| (i.at - l).magnitude());
        self.last = Some(i.at);
        let mut clean = true;
        for s in &mut self.stains {
            if s.dirt > 0.0 && i.down && (i.at - s.at).magnitude() < 0.65 {
                s.dirt = (s.dirt - moved * 0.6).max(0.0);
                s.r.set_color(Color::new(1.0, 1.0, 1.0, s.dirt));
                if s.dirt <= 0.02 { s.dirt = 0.0; s.r.set_enabled(false); s.spark.set_enabled(true); s.spark_t = 0.01; CHIME.play(0.35); }
            }
            if s.spark_t > 0.0 {
                s.spark_t += i.dt;
                size(s.spark.transform(), 0.6 + s.spark_t * 1.2);
                s.spark.set_color(Color::new(1.0, 1.0, 1.0, (1.0 - s.spark_t / 0.7).max(0.0)));
                if s.spark_t > 0.7 { s.spark.set_enabled(false); s.spark_t = 0.0; }
            }
            clean &= s.dirt <= 0.0;
        }
        if clean && self.since.is_none() { self.since = Some(0.0); }
        if let Some(t) = &mut self.since { *t += i.dt; self.done |= *t > 0.6; }
    }
    fn progress(&self) -> f32 {
        let clean: f32 = self.stains.iter().map(|s| 1.0 - s.dirt).sum();
        (if self.pulled { 0.15 } else { 0.0 }) + 0.25 * self.drain + if self.stains.is_empty() { 0.0 } else { 0.6 * clean / self.stains.len() as f32 }
    }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.t += dt;
        if !self.pulled {
            if self.t < 0.3 { return (self.ring_at, false); }
            let k = ((self.t - 0.3) / 0.6).clamp(0.0, 1.0);
            return (v2(RING_REST.x, RING_REST.y + (PULL_MIN + 0.1 - RING_REST.y) * k), true);
        }
        if !self.drained { return (v2(2.6, -1.9), false); }
        let dirty = self.stains.iter().find(|s| s.dirt > 0.0);
        match dirty { Some(s) => (s.at + v2((self.t * 14.0).sin() * 0.4, (self.t * 9.0).sin() * 0.2), true), None => (Vector2::ZERO, false) }
    }
}
