//! The Weeping Angels: the angel of the fountain and the movable ones in the gallery. Who looks away too long is sent back in time. The host
//! decides, every client shows the poses (C# HollowmereWorld.Angel and AngelBlend).
use crate::{angel_moves as moves, angel_time as back, dixi, net, options, res, summon};
use atlas_base::{blocks, place, props};
use atlas_base::prelude::*;
use il2::host;
use std::collections::HashMap;
use std::rc::Rc;
use tor::{Bait, RoleInfo, TORMapOptions, RPCProcedure};

pub const SUB_VICTIM: u8 = 10;
const WAKE_SECS: f32 = 5.0;
const SMALL_REACH: f32 = 1.0;
pub const REACH: f32 = 1.5;
const STARE_AT: f32 = 3.0;
const STEP_AT: f32 = 6.0;
const KILL_AT: f32 = 8.0;
const GAIN_AWAY: f32 = 1.6;
const GAIN_WATCHED: f32 = 0.4;
const CALM: f32 = 0.5;
pub const TICK: f32 = 0.2;
const VARIANTS: usize = 4;
const FOUNTAIN: Vector2 = Vector2 { x: 31.0 - 17.0, y: 14.0 - 31.05 };
const NAMES: [&str; 4] = ["Mourning angel", "Hooded angel", "Cherub", "Ruined angel"];
/// The poses from standing to the step: the drawn pictures in between come from the packages.
const CHAIN: [Option<&str>; 7] = [None, Some("rt1"), Some("rt2"), Some("turn"), Some("ts1"), Some("ts2"), Some("step")];
const BLEND_NEAR: f32 = 0.08;
const BLEND_FAR: f32 = 0.04;
const BLEND_W: i32 = 352;
const BLEND_H: i32 = 400;

/// One picture of an angel with its other poses.
pub struct Pic { pub r: Gc<SpriteRenderer>, orig: Gc<Sprite>, vars: RefCell<Vec<(&'static str, Gc<Sprite>)>>, pub at: Cell<Vector2>, shown: Cell<Option<&'static str>> }
impl Pic {
    fn var(&self, v: &str) -> Option<Sprite> { self.vars.borrow().iter().find(|e| e.0 == v).map(|e| e.1.get()) }
    fn set_var(&self, v: &'static str, s: Sprite) {
        let mut l = self.vars.borrow_mut();
        l.retain(|e| e.0 != v);
        l.push((v, Gc::new(s)));
    }
    fn show(&self, v: Option<&'static str>) {
        if !self.r.alive() || self.shown.get() == v { return; }
        let s = v.and_then(|v| self.var(v)).unwrap_or_else(|| self.orig.get());
        if s.alive() && !self.r.sprite().same(s) { self.r.set_sprite(s); }
        self.shown.set(v);
    }
}
pub struct Slot {
    pub pics: Vec<Pic>,
    pub pos: Cell<Vector2>,
    pub home: Vector2,
    pub movable: bool,
    pub variant: Cell<u8>,
    pose: Cell<Option<&'static str>>,
    blend: Cell<bool>,
    chain_at: Cell<usize>,
    chain_next: Cell<f32>,
    chain_secs: Cell<f32>,
    level: Cell<f32>,
    awake: Cell<bool>,
    pub watched: Cell<bool>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sight { Hidden, Away, Watched }
pub struct Angels {
    pub slots: Vec<Slot>,
    pub aggro: RefCell<HashMap<(u8, usize), f32>>,
    next_tick: Cell<f32>,
    meeting: Cell<bool>,
}
struct State {
    angels: RefCell<Option<Rc<Angels>>>,
    victims: RefCell<Vec<u8>>,
    /// Where which angel stands, also after the manor is gone: the scene of a victim asks.
    variant_at: RefCell<Vec<(Vector2, u8)>>,
    first_kill: RefCell<Option<String>>,
    textures: RefCell<Vec<(String, Gc<Texture2D>)>>,
    sprites: RefCell<Vec<Gc<Sprite>>>,
}
static S: MainCell<State> = MainCell::new(State { angels: RefCell::new(None), victims: RefCell::new(Vec::new()), variant_at: RefCell::new(Vec::new()), first_kill: RefCell::new(None), textures: RefCell::new(Vec::new()), sprites: RefCell::new(Vec::new()) });
pub fn now_here() -> Option<Rc<Angels>> { S.angels.borrow().clone() }
pub fn victim(id: u8) -> bool { S.victims.borrow().contains(&id) }
pub fn any_victim() -> bool { !S.victims.borrow().is_empty() }
fn forget_victims() { S.victims.borrow_mut().clear(); }

pub fn start() {
    net::on(SUB_VICTIM, victim_told);
    moves::start();
    back::start();
    replay_register();
}

fn pics(d: &atlas_base::map::Def, kind: &str) -> Vec<Pic> {
    props::of_kind(kind).into_iter().filter_map(|(i, r, at)| {
        let p = d.props.get(i)?;
        let key = format!("Prop/{}/{:.3}/{:.3}", p.kind, p.at.x, p.at.y);
        let vars: Vec<_> = ["turn", "step"].into_iter().filter_map(|v| { let s = blocks::picture(d, &format!("{key}/{v}"), 1.0); s.alive().then(|| (v, Gc::new(s))) }).collect();
        if vars.is_empty() { warning!("[Halloween/Villa] no variant sprites for {key}"); }
        Some(Pic { r: Gc::new(r), orig: Gc::new(r.sprite()), vars: RefCell::new(vars), at: Cell::new(at), shown: Cell::new(None) })
    }).collect()
}
fn slot(pics: Vec<Pic>, pos: Vector2, movable: bool) -> Slot {
    Slot { pics, pos: Cell::new(pos), home: pos, movable, variant: Cell::new(1), pose: Cell::new(None), blend: Cell::new(false), chain_at: Cell::new(0), chain_next: Cell::new(0.0), chain_secs: Cell::new(BLEND_NEAR), level: Cell::new(0.0), awake: Cell::new(false), watched: Cell::new(false) }
}

pub fn build() {
    let d = place::map();
    forget_victims();
    let fountain = pics(&d, "brunnen_blut");
    let has_fountain = !fountain.is_empty();
    let mut slots = Vec::new();
    if has_fountain { slots.push(slot(fountain, FOUNTAIN, false)); }
    let grave = pics(&d, "weeping_angel");
    let mut order: Vec<Vector2> = grave.iter().map(|p| p.at.get()).collect();
    order.sort_by(|a, b| (a.x * 100.0).round().total_cmp(&(b.x * 100.0).round()).then((a.y * 100.0).round().total_cmp(&(b.y * 100.0).round())));
    let mut variant_at = Vec::new();
    if has_fountain { variant_at.push((FOUNTAIN, 1)); }
    for (i, at) in order.into_iter().enumerate() { variant_at.push((at, (i % VARIANTS) as u8 + 1)); }
    for p in grave { let at = p.at.get(); slots.push(slot(vec![p], at, true)); }
    for s in &slots {
        if let Some((_, v)) = variant_at.iter().find(|(at, _)| (*at - s.home).sqr_magnitude() < 0.01) { s.variant.set(*v); }
    }
    *S.variant_at.borrow_mut() = variant_at;
    for s in &slots { for p in &s.pics { p.show(None); } }
    fix_shared(&slots);
    blend_load(&slots);
    let n = slots.len();
    *S.angels.borrow_mut() = Some(Rc::new(Angels { slots, aggro: RefCell::new(HashMap::new()), next_tick: Cell::new(0.0), meeting: Cell::new(false) }));
    moves::reset();
    back::load();
    if n > 0 { info!("[Halloween/Villa] weeping angels: {n} (attack {})", if options::ANGEL_ATTACK.bool() { "on" } else { "off" }); }
}

/// Some pose pictures of the sheets are one and the same for two variants: then the angel of the same variant lends his.
fn fix_shared(slots: &[Slot]) {
    let grave: Vec<&Slot> = slots.iter().filter(|s| s.movable && s.pics.len() == 1 && s.pics[0].r.alive()).collect();
    let mut fixed = 0;
    for pose in ["turn", "step"] {
        let get = |s: &Slot| s.pics[0].var(pose);
        let same = |a: Option<Sprite>, b: Option<Sprite>| matches!((a, b), (Some(a), Some(b)) if a.texture().same(b.texture()) && a.textureRect() == b.textureRect());
        let bad: Vec<bool> = grave.iter().map(|s| grave.iter().any(|o| !core::ptr::eq(*o, *s) && o.variant.get() != s.variant.get() && same(get(o), get(s)))).collect();
        let mut swap = Vec::new();
        for (i, s) in grave.iter().enumerate().filter(|(i, _)| bad[*i]) {
            let donor = grave.iter().enumerate().find(|(k, o)| *k != i && o.variant.get() == s.variant.get() && get(o).is_some() && !bad[*k]);
            match donor { Some((_, o)) => swap.push((*s, get(o))), None => warning!("[Halloween/Villa] angel at {:.2}/{:.2}: shared '{pose}' image, no donor of variant a{}", s.home.x, s.home.y, s.variant.get()) }
        }
        for (s, sp) in swap { if let Some(sp) = sp { s.pics[0].set_var(pose, sp); fixed += 1; } }
    }
    if fixed > 0 { info!("[Halloween/Villa] weeping angels: {fixed} shared pose image(s) replaced by the same variant"); }
}

fn blend_texture(name: &str) -> Texture2D {
    if let Some(t) = S.textures.borrow().iter().find(|t| t.0 == name).map(|t| t.1.get()).filter(|t| t.alive()) { return t; }
    let t = res::texture(name);
    if t.alive() && (t.width() != BLEND_W || t.height() != BLEND_H) { UObject::Destroy(t); return Texture2D::NULL; }
    if t.alive() { S.textures.borrow_mut().push((name.to_string(), Gc::new(t))); }
    t
}
fn blend_pic(p: &Pic, variant: u8) -> bool {
    let (Some(like), Some(_)) = (p.var("turn"), p.var("step")) else { return false };
    if !p.orig.alive() { return false; }
    let size = p.orig.rect();
    let (x, y) = match (size.width.round() as i32, size.height.round() as i32) { (352, 681) => (0.0, 89.0), (400, 920) => (24.0, 316.0), _ => return false };
    let mut made = Vec::new();
    for key in CHAIN.into_iter().flatten().filter(|k| *k != "turn" && *k != "step") {
        let tex = blend_texture(&format!("villa_angel_a{variant}_{key}.png"));
        if !tex.alive() { return false; }
        let pivot = v2((like.pivot().x - x) / BLEND_W as f32, (like.pivot().y - y) / BLEND_H as f32);
        let sp = Sprite::Create_Texture2D_Rect_Vector2_Single_UInt32_SpriteMeshType(tex, Rect::new(0.0, 0.0, BLEND_W as f32, BLEND_H as f32), pivot, like.pixelsPerUnit(), 0, SpriteMeshType::FullRect);
        game::keep(sp);
        S.sprites.borrow_mut().push(Gc::new(sp));
        made.push((key, sp));
    }
    for (key, sp) in made { p.set_var(key, sp); }
    true
}
fn blend_load(slots: &[Slot]) {
    let mut ready = 0;
    for s in slots {
        s.chain_at.set(chain_index(None));
        s.chain_next.set(0.0);
        s.blend.set(!s.pics.is_empty() && s.pics.iter().all(|p| blend_pic(p, s.variant.get())));
        if s.blend.get() { ready += 1; }
    }
    if ready > 0 { info!("[Halloween/Villa] weeping angels: {ready} with drawn pose changes"); }
}
fn chain_index(pose: Option<&str>) -> usize { match pose { Some("step") => 6, Some("turn") => 3, _ => 0 } }
fn set_pose(s: &Slot, pose: Option<&'static str>) {
    s.pose.set(pose);
    let to = chain_index(pose);
    if !s.blend.get() {
        s.chain_at.set(to);
        for p in &s.pics { p.show(pose); }
        return;
    }
    s.chain_secs.set(if to.abs_diff(s.chain_at.get()) > 3 { BLEND_FAR } else { BLEND_NEAR });
    let now = engine::time();
    if s.chain_next.get() < now { s.chain_next.set(now); }
    blend_step(s, now);
}
fn blend_step(s: &Slot, now: f32) {
    let (to, at) = (chain_index(s.pose.get()), s.chain_at.get());
    while s.chain_at.get() != to && now >= s.chain_next.get() {
        let k = s.chain_at.get();
        s.chain_at.set(if to > k { k + 1 } else { k - 1 });
        s.chain_next.set(s.chain_next.get() + s.chain_secs.get());
    }
    if s.chain_at.get() == at { return; }
    for p in &s.pics { p.show(CHAIN[s.chain_at.get()]); }
}

pub fn gone() {
    moves::gone();
    back::gone();
    *S.angels.borrow_mut() = None;
    for sp in S.sprites.take() { if sp.alive() { UObject::Destroy(sp.get()); } }
    for (_, t) in S.textures.take() { if t.alive() { UObject::Destroy(t.get()); } }
}

pub fn tick() {
    if let Some(a) = now_here().filter(|a| !a.slots.is_empty()) {
        a.think();
        let now = engine::time();
        for s in a.slots.iter().filter(|s| s.blend.get()) { blend_step(s, now); }
        back::tick(&a);
        moves::frame(&a);
    } else {
        moves::blink_frame();
    }
}

impl Angels {
    fn think(&self) {
        let now = engine::time();
        if MeetingHud::Instance().alive() || ExileController::Instance().alive() {
            for s in &self.slots { if s.pose.get().is_some() { set_pose(s, None); } s.level.set(0.0); s.awake.set(false); }
            self.aggro.borrow_mut().clear();
            if !self.meeting.replace(true) { moves::meeting(self); }
            return;
        }
        self.meeting.set(false);
        if now < self.next_tick.get() || back::busy() { return; }
        self.next_tick.set(now + TICK);
        self.aggro_tick();
        let asleep = summon::angels_asleep();
        for (i, s) in self.slots.iter().enumerate() {
            let pose = if asleep || options::ANGEL_BEHAVIOUR.sel() != 0 {
                if asleep { None } else { self.slot_pose(s) }
            } else {
                let top = self.aggro.borrow().iter().filter(|(k, _)| k.1 == i).map(|(_, v)| *v).fold(0.0, f32::max);
                if s.watched.get() { None } else if top >= STEP_AT { Some("step") } else if top >= STARE_AT { Some("turn") } else { None }
            };
            if pose != s.pose.get() { set_pose(s, pose); }
        }
    }

    /// Awaken and Stages: the pose comes from how long it has been seen.
    fn slot_pose(&self, s: &Slot) -> Option<&'static str> {
        let level = s.level.get();
        if options::ANGEL_BEHAVIOUR.sel() == 1 {
            return if !s.awake.get() { None } else if level >= 2.0 { Some("step") } else if level >= 1.0 { Some("turn") } else { None };
        }
        if level >= 2.0 - 1e-3 { Some("step") } else if level >= 1.0 { Some("turn") } else { None }
    }

    fn aggro_tick(&self) {
        moves::ready(self);
        let players: Vec<PlayerControl> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead() && !d.Disconnected())).collect();
        if summon::angels_asleep() { self.aggro.borrow_mut().clear(); return; }
        for s in &self.slots { s.watched.set(false); }
        let mut sights: Vec<Vec<Sight>> = players.iter().map(|p| self.slots.iter().map(|s| sight_of(*p, s.pos.get())).collect()).collect();
        moves::blink_tick(&players, &sights);
        for (n, p) in players.iter().enumerate() {
            for (i, s) in self.slots.iter().enumerate() {
                if sights[n][i] == Sight::Watched && moves::blinking(p.PlayerId()) { sights[n][i] = Sight::Away; }
                if sights[n][i] == Sight::Watched { s.watched.set(true); }
            }
        }
        if options::ANGEL_BEHAVIOUR.sel() != 0 { self.slot_mode(&players, &sights); } else { self.gaze(&players, &sights); }
        let alive: Vec<usize> = (0..players.len()).filter(|n| now::data(players[*n]).is_some_and(|d| !d.IsDead())).collect();
        let still: Vec<PlayerControl> = alive.iter().map(|n| players[*n]).collect();
        let seen: Vec<Vec<Sight>> = alive.iter().map(|n| sights[*n].clone()).collect();
        moves::host(self, &still, &seen);
    }

    fn gaze(&self, players: &[PlayerControl], sights: &[Vec<Sight>]) {
        let mut present: Vec<u8> = Vec::new();
        for (n, p) in players.iter().enumerate() {
            let pid = p.PlayerId();
            present.push(pid);
            for (i, s) in self.slots.iter().enumerate() {
                let sight = sights[n][i];
                let old = self.aggro.borrow().get(&(pid, i)).copied().unwrap_or(0.0);
                let value = if s.watched.get() { 0.0 } else {
                    match sight { Sight::Away => (old + GAIN_AWAY * TICK).min(KILL_AT), Sight::Watched => (old + GAIN_WATCHED * TICK).min(KILL_AT), Sight::Hidden => (old - CALM * TICK).max(0.0) }
                };
                if value <= 0.0 { self.aggro.borrow_mut().remove(&(pid, i)); } else { self.aggro.borrow_mut().insert((pid, i), value); }
                if !now::am_host() || !options::ANGEL_ATTACK.bool() || s.watched.get() { continue; }
                if moves::rampage() && s.movable {
                    if !moves::rampage_can_kill(*p, s.pos.get()) { continue; }
                } else {
                    if sight != Sight::Away || value < KILL_AT { continue; }
                    if (p.GetTruePosition() - s.pos.get()).magnitude() > REACH { continue; }
                }
                kill(*p);
                present.pop();
                break;
            }
        }
        self.aggro.borrow_mut().retain(|k, _| present.contains(&k.0));
    }

    fn slot_mode(&self, players: &[PlayerControl], sights: &[Vec<Sight>]) {
        let mode = options::ANGEL_BEHAVIOUR.sel();
        for (i, s) in self.slots.iter().enumerate() {
            let seen = sights.iter().any(|l| l[i] != Sight::Hidden);
            let level = s.level.get();
            if mode == 1 {
                if !s.awake.get() {
                    s.level.set(if seen && !s.watched.get() { level + TICK } else { (level - TICK * 0.5).max(0.0) });
                    if s.level.get() >= WAKE_SECS { s.awake.set(true); s.level.set(0.0); }
                } else { s.level.set(level + TICK); }
            } else if s.watched.get() { s.level.set((level - TICK / 2.0).max(0.0)); }
            else if seen { s.level.set((level + TICK / 2.0).min(2.0)); }
            if !now::am_host() || !options::ANGEL_ATTACK.bool() { continue; }
            let rampage = moves::rampage() && s.movable;
            if if rampage { s.watched.get() } else { self.slot_pose(s) != Some("step") } { continue; }
            for (n, p) in players.iter().enumerate() {
                if now::data(*p).is_none_or(|d| d.IsDead()) || p.inVent() || p.onLadder() { continue; }
                if rampage {
                    if !moves::rampage_can_kill(*p, s.pos.get()) { continue; }
                } else {
                    if sights[n][i] == Sight::Watched { continue; }
                    if (p.GetTruePosition() - s.pos.get()).magnitude() > SMALL_REACH { continue; }
                }
                kill(*p);
                break;
            }
        }
    }
}

fn sight_of(p: PlayerControl, at: Vector2) -> Sight {
    if now::data(p).is_none_or(|d| d.IsDead() || d.Disconnected()) || p.inVent() || p.onLadder() || !in_sight(p, at) { return Sight::Hidden; }
    if looks_away(p, at) { Sight::Away } else { Sight::Watched }
}
/// Turned the back: the body faces the other way.
fn looks_away(p: PlayerControl, angel: Vector2) -> bool {
    let Some(left) = p.cosmetics().live().and_then(|c| c.currentBodySprite().some()).and_then(|b| b.BodySprite().live()).map(|s| s.flipX()) else { return false };
    let dx = angel.x - p.GetTruePosition().x;
    dx.abs() >= 0.3 && if left { dx > 0.0 } else { dx < 0.0 }
}
fn crew_sight_radius() -> f32 {
    let Some(ship) = ShipStatus::Instance().live() else { return 6.0 };
    let lights = atlas_base::sabotage::system::<SwitchSystem>(SystemTypes::Electrical).map_or(1.0, |s| s.Value() as f32 / 255.0);
    let mult = GameOptionsManager::Instance().currentNormalGameOptions().CrewLightMod();
    let (min, max) = (ship.MinLightRadius(), ship.MaxLightRadius());
    (min + (max - min) * lights.clamp(0.0, 1.0)) * mult
}
pub fn point_in_sight(me: Vector2, at: Vector2, half_w: f32, half_h: f32, radius: f32) -> bool {
    let d = at - me;
    d.x.abs() <= half_w && d.y.abs() <= half_h && d.magnitude() <= radius && place::in_view(me, at)
}
/// On the screen of the player and in his light: the feet or the head.
fn in_sight(p: PlayerControl, feet: Vector2) -> bool {
    const HALF_H: f32 = 3.0 * 1.05;
    const HALF_W: f32 = HALF_H * (16.0 / 9.0);
    let me = p.GetTruePosition();
    let radius = crew_sight_radius() + 0.6;
    point_in_sight(me, feet, HALF_W, HALF_H, radius) || point_in_sight(me, feet + v2(0.0, 1.6), HALF_W, HALF_H, radius)
}

fn kill(p: PlayerControl) {
    if dixi::protects(p) { return; }
    let id = p.PlayerId();
    net::tell(SUB_VICTIM, |w| w.Write_Byte(id));
    mark(id);
    match guard(|| summon::die(p)) {
        Ok(()) => info!("[Halloween/Villa] weeping angel sent {} back in time", common::people::name(p)),
        Err(e) => warning!("[Halloween/Villa] angel kill failed: {e}"),
    }
}
/// The victim is noted, and on his own screen the scene of this angel runs.
fn mark(id: u8) {
    { let mut v = S.victims.borrow_mut(); if !v.contains(&id) { v.push(id); } }
    let Some(me) = now::me().filter(|m| m.PlayerId() == id) else { return };
    let color = now::data(me).and_then(|d| d.DefaultOutfit().some()).map_or(0, |o| o.ColorId());
    let scene = scene_for(me.GetTruePosition());
    if !hw_base::ports::play_scene(&scene, color) { info!("[Halloween/Villa] angel kill scene {scene} not delivered yet - no overlay"); }
}
/// The scene of the nearest angel.
fn scene_for(victim: Vector2) -> String {
    let now: Vec<(Vector2, u8)> = match now_here().filter(|a| !a.slots.is_empty()) {
        Some(a) => a.slots.iter().map(|s| (s.pos.get(), s.variant.get())).collect(),
        None => S.variant_at.borrow().clone(),
    };
    let v = now.iter().min_by(|a, b| (a.0 - victim).sqr_magnitude().total_cmp(&(b.0 - victim).sqr_magnitude())).map_or(1, |e| e.1);
    format!("angel_a{v}")
}
fn victim_told(_: u8, r: MessageReader, from: PlayerControl) {
    let id = r.ReadByte();
    if net::require_host(from, "Hollowmere.Angel") { mark(id); }
}

// ---------------------------------------------------------------------------------------------- for the test plans

pub fn test_state() -> String {
    let Some(a) = now_here() else { return "no angels".into() };
    let me = now::me().map(|p| p.GetTruePosition());
    let l: Vec<String> = a.slots.iter().enumerate().map(|(i, s)| {
        let top = a.aggro.borrow().iter().filter(|(k, _)| k.1 == i).map(|(_, v)| *v).fold(0.0, f32::max);
        let at = s.pos.get();
        format!("{i}:a{} {:.1}/{:.1} {} {top:.1}{}", s.variant.get(), at.x, at.y, s.pose.get().unwrap_or("-"), if s.watched.get() { " w" } else { "" })
    }).collect();
    format!("me {} phase {} [{}] replay {}", me.map_or("?".into(), |m| format!("{:.1}/{:.1}", m.x, m.y)), moves::phase(), l.join(", "), replay_layout().map_or("-".into(), |t| t.replace('\n', " ; ")))
}
/// The nearest other living player is sent back in time.
pub fn test_kill() -> String {
    let Some(me) = now::me() else { return "no player".into() };
    let near = now::players().into_iter().filter(|p| !p.same(me) && now::data(*p).is_some_and(|d| !d.IsDead()))
        .min_by(|a, b| (a.GetTruePosition() - me.GetTruePosition()).sqr_magnitude().total_cmp(&(b.GetTruePosition() - me.GetTruePosition()).sqr_magnitude()));
    let Some(target) = near else { return "nobody left".into() };
    kill(target);
    format!("{} sent back", common::people::name(target))
}
/// Reports the body of the first victim.
pub fn test_report() -> String {
    let Some(me) = now::me() else { return "no player".into() };
    let Some(id) = S.victims.borrow().first().copied() else { return "no victim".into() };
    let Some(data) = GameData::Instance().live().and_then(|g| g.GetPlayerById(id).live()) else { return "no data".into() };
    me.CmdReportDeadBody(data);
    "reported".into()
}

// ---------------------------------------------------------------------------------------------- the replay of Forgotten Fixes

fn replay_layout() -> Option<String> {
    let a = now_here().filter(|a| !a.slots.is_empty())?;
    let mut text = format!("Weeping Angels: aggression|{}|{}", STARE_AT / KILL_AT, STEP_AT / KILL_AT);
    let at = S.variant_at.borrow();
    for s in &a.slots {
        let pos = s.pos.get();
        let v = at.iter().find(|e| (e.0 - pos).sqr_magnitude() < 0.01).map_or(1, |e| e.1) as usize;
        text += &format!("\n{}|{}|{}", NAMES[(v - 1) % NAMES.len()], pos.x, pos.y);
    }
    Some(text)
}
fn replay_values(id: u8) -> Option<Vec<f32>> {
    let a = now_here().filter(|a| !a.slots.is_empty())?;
    let aggro = a.aggro.borrow();
    let l: Vec<f32> = (0..a.slots.len()).map(|i| aggro.get(&(id, i)).map_or(0.0, |v| v.max(0.0) / KILL_AT)).collect();
    l.iter().any(|v| *v > 0.0).then_some(l)
}
fn replay_register() {
    if host::api().is_none() { return; }
    if let Err(e) = guard(|| season::ff::replay_markers(replay_layout, replay_values)) { warning!("[Halloween/Villa] replay markers not registered: {e}"); }
}

// ---------------------------------------------------------------------------------------------- what the game makes of such a death

// A victim of the angels kills himself as far as the game knows: no first kill of the round, no Bait, no overlay.
patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags); while { any_victim() }
    prefix @FIRST {
        if target.alive() && victim(target.PlayerId()) { *S.first_kill.borrow_mut() = Some(tor::text(TORMapOptions::firstKillName())); }
        Run
    }
    postfix @LAST {
        if !target.alive() || !this.alive() || this.PlayerId() != target.PlayerId() || !victim(target.PlayerId()) { return; }
        if S.first_kill.take().is_some_and(|n| n.is_empty()) { TORMapOptions::set_firstKillName(""); }
        let waits = Bait::active();
        for (d, _) in waits.to_vec() { if d.player().live().is_some_and(|p| p.PlayerId() == target.PlayerId()) { waits.remove(&d); } }
    }
}
patch! { OVERLAY = KillOverlay::M_ShowKillAnimation, (this: KillOverlay, killer: NetworkedPlayerInfo, victim_data: NetworkedPlayerInfo); while { any_victim() }
    prefix @FIRST {
        if let (Some(k), Some(v)) = (killer.live(), victim_data.live()) { if k.PlayerId() == v.PlayerId() && victim(v.PlayerId()) { return Skip; } }
        Run
    }
}
patch_tor! { RESET = RPCProcedure::M_resetVariables, (); postfix { forget_victims(); back::forget(); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { forget_victims(); } }
patch_tor! { ROLES = RoleInfo::M_GetRolesString, (p: PlayerControl, colors: bool, modifiers: bool, no_ghost_info: bool) -> (text: Str);
    postfix {
        if !any_victim() || !p.alive() || text.is_null() || !victim(p.PlayerId()) || !now::data(p).is_some_and(|d| d.IsDead()) { return; }
        let t = text.to_string();
        if let Some(i) = t.find(" - killed by ") { text = Str::new(&format!("{} - <color=#9FB4C7>sent back in time</color>", &t[..i])); }
    }
}
