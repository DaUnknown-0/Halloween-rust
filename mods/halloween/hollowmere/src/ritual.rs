//! The pentagram in the Seance Parlour (C# HollowmereWorld.Ritual and the circle part of SummonAnim): the floor, its five candles and
//! the glowing lines between them. With the Summoning Circle switched off the old demon rises when all five burn; otherwise `summon`.
use crate::sound::*;
use crate::summon::{self, glow_of};
use crate::world::{alive_player, heard};
use crate::{net, options, rules::Being};
use atlas_base::prelude::*;
use atlas_base::uses::{self, Spot};
use hw_base::{demon, SEASON};
use std::rc::Rc;

pub const AT: Vector2 = v2(0.0, 9.8);
pub const SCALE: f32 = 0.85;
pub const STAR: Vector2 = v2(1.52 * SCALE, 1.216 * SCALE);
const KILL: Vector2 = v2(1.1 * SCALE, 0.88 * SCALE);
const SECS: f32 = 6.66;
const KILL_FROM: f32 = 2.0;
const REACH: f32 = 0.9;
pub const PPM: f32 = 160.0;
const FPS: f32 = 12.0;
const ARM_FADE: f32 = 0.45;
pub const SUB_CANDLE: u8 = 30;
const SUB_START: u8 = 31;
const SUB_VICTIM: u8 = 32;

struct Arm { r: Gc<SpriteRenderer>, lit_at: Cell<f32>, off_at: Cell<f32>, tint: Cell<Color> }
struct Candle { at: Vector2, r: Gc<SpriteRenderer>, glow: Held<SpriteRenderer>, spot: Spot, arm: Arm, lit: Cell<bool> }
pub struct Ritual {
    pub root: Gc<GameObject>,
    pub layer: i32,
    candles: Vec<Candle>,
    start: Cell<f32>, next_kill: Cell<f32>, meeting: Cell<bool>,
    demon: Held<SpriteRenderer>, floor: Held<SpriteRenderer>,
}
static S: MainCell<RefCell<Option<Rc<Ritual>>>> = MainCell::new(RefCell::new(None));
pub fn ritual() -> Option<Rc<Ritual>> { S.borrow().clone() }

/// The tip `k` of the star, 0 at the top, going 0, 2, 4, 1, 3 clockwise as C# counts them.
fn tip(k: usize, turn: f32) -> Vector2 {
    let a = core::f32::consts::FRAC_PI_2 + k as f32 * turn;
    v2(STAR.x * a.cos(), STAR.y * a.sin())
}
const SKIP_ONE: f32 = 4.0 * core::f32::consts::PI / 5.0;

pub use season::place::unit_layer;
/// Depth of something that stands on this line.
pub fn depth(y: f32) -> f32 { place::depth(y) - 0.0002 }
/// A sprite renderer under the ritual root, at a place of the map.
pub fn thing(root: GameObject, layer: i32, name: &str, s: Sprite, at: Vector3) -> SpriteRenderer {
    let go = place::child(root, name, layer);
    go.transform().set_localPosition(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    r
}

// ---------------------------------------------------------------------------------------------- pictures

/// A picture drawn here: `colour(x, y)` with pixels counted from the lower left.
pub fn painted(key: &str, w: i32, h: i32, pivot: Vector2, ppu: f32, colour: impl Fn(i32, i32) -> Color) -> Sprite {
    SEASON.made(key, || {
        let t = common::ui::paint_colors(w, h, |x, y| colour((x - 0.5) as i32, (h as f32 - y - 0.5) as i32));
        Some(atlas_base::art::cut(t, atlas_base::art::whole(t), pivot, ppu))
    })
}
pub const CLEAR: Color = Color::new(0.0, 0.0, 0.0, 0.0);
pub fn rgb8(r: u8, g: u8, b: u8, a: u8) -> Color { Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0) }

const FEET: Vector2 = v2(0.5, 0.0);
const MIDDLE: Vector2 = v2(0.5, 0.5);
/// A picture of the Ravenhollow egg, NULL while its package is not here.
fn egg(file: &str, pivot: Vector2) -> Sprite { SEASON.sprite_ppu(&format!("hw2026.graveyard_egg.{file}"), PPM, pivot) }
fn frames(prefix: &str, max: usize) -> Vec<Sprite> {
    (1..=max).map(|i| egg(&format!("{prefix}{i}.png"), FEET)).take_while(|s| s.alive()).collect()
}
fn candle_off() -> Sprite { egg("egg_candle_off.png", FEET).live().unwrap_or_else(|| painted_candle("candle_off", false, 0)) }
fn candle_on() -> Vec<Sprite> {
    let f = frames("egg_candle_on_", 4);
    if f.is_empty() { vec![painted_candle("candle_on_1", true, 0), painted_candle("candle_on_2", true, 1)] } else { f }
}
fn painted_candle(key: &str, lit: bool, phase: i32) -> Sprite {
    painted(key, 32, 64, FEET, PPM, move |x, y| {
        let body = (10..=21).contains(&x) && (2..=36).contains(&y);
        if body && (x == 10 || x == 21 || y == 2 || y == 36) { return rgb8(22, 18, 26, 255); }
        if body { return rgb8(232, 224, 200, 255); }
        if lit {
            let (fx, fy) = ((x as f32 - 15.5 - if phase == 1 { 1.0 } else { 0.0 }) / 4.5, (y as f32 - 46.0) / 9.0);
            if fx * fx + fy * fy <= 1.0 { return rgb8(255, 196, 64, 255); }
        }
        CLEAR
    })
}
fn painted_demon() -> Sprite {
    painted("demon", 160, 320, FEET, PPM, |x, y| {
        let (fx, fy) = ((x - 80) as f32 / 60.0, (y - 140) as f32 / 140.0);
        let horn = |at: i32| y > 250 && y < 310 && (x - at).abs() < 6;
        if y > 205 && y < 220 && ((x - 62).abs() < 8 || (x - 98).abs() < 8) { return rgb8(255, 70, 40, 255); }
        if fx * fx + fy * fy <= 1.0 || horn(40 + (y - 250) / 3) || horn(120 - (y - 250) / 3) { return rgb8(48, 10, 16, 235); }
        CLEAR
    })
}
pub fn floor_glow() -> Sprite {
    egg("egg_demon_floor_glow.png", MIDDLE).live().unwrap_or_else(|| painted("floor_glow", 256, 205, MIDDLE, PPM, |x, y| {
        let d = ((x - 128) as f32 / 128.0).hypot((y as f32 - 102.5) / 102.5);
        rgb8(220, 30, 20, ((1.0 - d).clamp(0.0, 1.0) * 150.0) as u8)
    }))
}
fn seg_dist(p: Vector2, a: Vector2, b: Vector2) -> f32 {
    let ab = b - a;
    let t = (((p - a).x * ab.x + (p - a).y * ab.y) / ab.sqr_magnitude().max(1e-4)).clamp(0.0, 1.0);
    (p - (a + ab * t)).magnitude()
}
fn pentagram() -> Sprite {
    let painted_one = || {
        let (rx, ry) = (STAR.x * 1.16, STAR.y * 1.16);
        let (w, h) = (((rx + 0.12) * 2.0 * PPM).ceil() as i32, ((ry + 0.12) * 2.0 * PPM).ceil() as i32);
        let c = v2(w as f32 / 2.0, h as f32 / 2.0);
        let tips: Vec<Vector2> = (0..5).map(|k| { let t = tip(k, core::f32::consts::TAU / 5.0); c + v2(t.x * PPM, t.y * PPM) }).collect();
        painted("pentagram", w, h, MIDDLE, PPM, move |x, y| {
            let p = v2(x as f32 + 0.5, y as f32 + 0.5);
            let mut d = (0..5).map(|k| seg_dist(p, tips[k], tips[(k + 2) % 5])).fold(f32::MAX, f32::min);
            let (ex, ey) = ((p.x - c.x) / PPM, (p.y - c.y) / PPM);
            let e1 = (ex * ex / (rx * rx) + ey * ey / (ry * ry)).sqrt();
            let e2 = (ex * ex / (STAR.x * STAR.x * 1.03) + ey * ey / (STAR.y * STAR.y * 1.03)).sqrt();
            let ring = rx.min(ry) * PPM;
            d = d.min((e1 - 1.0).abs() * ring).min((e2 - 1.0).abs() * ring * 0.9 + 0.6);
            let a = (0.045 * PPM + 1.0 - d).clamp(0.0, 1.0);
            if a <= 0.0 { return CLEAR; }
            // worn paint, in place of Mathf.PerlinNoise
            let n = (((x as f32 * 0.09).sin() * (y as f32 * 0.09).cos()) * 0.5 + 0.5).clamp(0.0, 1.0);
            rgb8(110, 14, 18, (a * (150.0 + 90.0 * n)) as u8)
        })
    };
    SEASON.sprite("hw2026.villa_extra.ritual_circle.png", 576.0 / PPM, MIDDLE).live().unwrap_or_else(painted_one)
}
/// The glowing line that belongs to candle `k`: one side of the star and the arc of the ring around it.
fn arm(k: usize) -> Sprite {
    if let Some(s) = SEASON.sprite(&format!("hw2026.villa_extra.ritual_arm_{k}.png"), 576.0 / PPM, MIDDLE).live() { return s; }
    const PPM_ARM: f32 = 80.0;
    let (rx, ry) = (STAR.x * 1.16, STAR.y * 1.16);
    let (w, h) = (((rx + 0.3) * 2.0 * PPM_ARM).ceil() as i32, ((ry + 0.3) * 2.0 * PPM_ARM).ceil() as i32);
    let (a0, a1) = (tip(k, SKIP_ONE), tip(k + 1, SKIP_ONE));
    let mid = core::f32::consts::FRAC_PI_2 + k as f32 * SKIP_ONE;
    painted(&format!("ritual_arm_{k}"), w, h, MIDDLE, PPM_ARM, move |x, y| {
        let p = v2((x as f32 + 0.5 - w as f32 / 2.0) / PPM_ARM, (y as f32 + 0.5 - h as f32 / 2.0) / PPM_ARM);
        let mut d = seg_dist(p, a0, a1);
        let mut ang = (p.y / ry).atan2(p.x / rx) - mid;
        ang -= (ang / core::f32::consts::TAU).round() * core::f32::consts::TAU;
        if ang.abs() <= core::f32::consts::PI / 5.0 { d = d.min(((p.x * p.x / (rx * rx) + p.y * p.y / (ry * ry)).sqrt() - 1.0).abs() * ry); }
        let (core, glow) = ((1.4 - d / 0.022).clamp(0.0, 1.0), (1.0 - d / 0.16).clamp(0.0, 1.0));
        Color::new(1.0, 1.0, 1.0, core.max(0.45 * glow * glow))
    })
}

// ---------------------------------------------------------------------------------------------- the circle of one round

pub fn build() {
    gone();
    demon::clear();
    let world = place::world();
    let layer = world.layer();
    let root = unit_layer(world, "Hollowmere_Ritual", layer);
    thing(root, layer, "RitualPentagram", pentagram(), v3(AT.x, AT.y, place::FLOOR_Z - 1.4));
    let off = candle_off();
    let candles = (0..5).map(|k| {
        let at = AT + tip(k, SKIP_ONE);
        let r = thing(root, layer, &format!("RitualCandle_{k}"), off, v3(at.x, at.y, depth(at.y)));
        let glow = egg("egg_candle_glow.png", MIDDLE);
        let held = Held::new(SpriteRenderer::NULL);
        if glow.alive() {
            let g = thing(r.gameObject(), layer, &format!("RitualCandleGlow_{k}"), glow, v3(0.0, 0.42, 0.0001));
            g.gameObject().SetActive(false);
            held.set(g);
        }
        let spot = uses::spot(at, REACH, "LIGHT", "task_villa_btn_candle.png", move || light(k));
        spot.on(false);
        let a = thing(root, layer, &format!("RitualArm_{k}"), arm(k), v3(AT.x, AT.y, place::FLOOR_Z - 1.45));
        a.gameObject().SetActive(false);
        Candle { at, r: Gc::new(r), glow: held, spot, arm: Arm { r: Gc::new(a), lit_at: Cell::new(-10.0), off_at: Cell::new(-10.0), tint: Cell::new(CLEAR) }, lit: Cell::new(false) }
    }).collect();
    let r = Ritual { root: Gc::new(root), layer, candles, start: Cell::new(-1.0), next_kill: Cell::new(0.0), meeting: Cell::new(false), demon: Held::new(SpriteRenderer::NULL), floor: Held::new(SpriteRenderer::NULL) };
    *S.borrow_mut() = Some(Rc::new(r));
    info!("[Halloween/Villa] pentagram art: candle {}, demon {}/{}/{} frames, circle {}", if frames("egg_candle_on_", 4).is_empty() { "painted" } else { "delivered" },
        frames("egg_demon_rise_", 12).len(), frames("egg_demon_idle_", 8).len(), frames("egg_demon_sink_", 8).len(), if SEASON.has("hw2026.villa_extra.ritual_circle.png") { "delivered" } else { "painted" });
}
pub fn gone() {
    let Some(r) = S.borrow_mut().take() else { return };
    for c in &r.candles { c.spot.remove(); }
    if r.root.alive() { UObject::Destroy(r.root.get()); }
}

impl Ritual {
    pub fn lit(&self, k: usize) -> bool { self.candles.get(k).is_some_and(|c| c.lit.get()) }
    pub fn all_lit(&self) -> bool { self.candles.iter().all(|c| c.lit.get()) }
    pub fn demon_up(&self) -> bool { self.start.get() >= 0.0 }
    pub fn set_lit(&self, k: usize, lit: bool) {
        let Some(c) = self.candles.get(k).filter(|c| c.lit.get() != lit) else { return };
        c.lit.set(lit);
        let now = engine::time();
        if lit { c.arm.lit_at.set(now); if c.arm.r.alive() { c.arm.r.gameObject().SetActive(true); } } else { c.arm.off_at.set(now); }
        if c.r.alive() { c.r.set_sprite(if lit { candle_on()[0] } else { candle_off() }); }
        if c.glow.get().alive() { c.glow.get().gameObject().SetActive(lit); }
        if lit { let vol = heard(c.at, 9.0); if vol > 0.02 { CLICK.play(0.7 * vol); } }
    }
    pub fn all_out(&self) { for k in 0..5 { self.set_lit(k, false); } }

    fn start_demon(&self) {
        if self.demon_up() || !self.root.alive() { return; }
        self.start.set(engine::time());
        self.next_kill.set(0.0);
        let root = self.root.get();
        if !self.floor.get().alive() {
            let f = thing(root, self.layer, "RitualFloorGlow", floor_glow(), v3(AT.x, AT.y, place::FLOOR_Z - 1.5));
            f.transform().set_localScale(v3(SCALE, SCALE, 1.0));
            self.floor.set(f);
        }
        if !self.demon.get().alive() {
            let feet = AT + v2(0.0, -0.25 * SCALE);
            self.demon.set(thing(root, self.layer, "RitualDemon", Sprite::NULL, v3(feet.x, feet.y, depth(feet.y))));
        }
        self.floor.get().gameObject().SetActive(true);
        self.demon.get().gameObject().SetActive(true);
        SEASON.cue("knell").play(0.9);
        WHOOSH.play(0.8);
        info!("[Halloween/Villa] pentagram: all candles lit, the demon rises for {SECS:.2} s");
    }
    fn animate_demon(&self, t: f32) {
        let r = self.demon.get();
        if !r.alive() { return; }
        let (rise, mut idle, sink) = (frames("egg_demon_rise_", 12), frames("egg_demon_idle_", 8), frames("egg_demon_sink_", 8));
        if idle.is_empty() && rise.is_empty() { idle.push(painted_demon()); }
        let f = (t * FPS) as usize;
        let s = if f < rise.len() { rise[f] }
            else if t <= SECS { if idle.is_empty() { rise.last().copied().unwrap_or(Sprite::NULL) } else { idle[(f - rise.len()) % idle.len()] } }
            else if !sink.is_empty() { sink[(((t - SECS) * FPS) as usize).min(sink.len() - 1)] }
            else { Sprite::NULL };
        r.set_sprite(s);
        let floor = self.floor.get();
        if floor.alive() {
            let pulse = 0.75 + 0.25 * (t * 7.0).sin();
            let fade = if t <= SECS { (t / 0.4).clamp(0.0, 1.0) } else { (1.0 - (t - SECS) / 0.6).clamp(0.0, 1.0) };
            floor.set_color(Color::new(1.0, 1.0, 1.0, pulse * fade));
        }
        if t > SECS + sink.len() as f32 / FPS { self.end_demon(true); }
    }
    fn end_demon(&self, candles_out: bool) {
        if !self.demon_up() { return; }
        self.start.set(-1.0);
        for r in [self.demon.get(), self.floor.get()] { if r.alive() { r.gameObject().SetActive(false); } }
        if candles_out { self.all_out(); WHOOSH.play(0.4); }
    }

    fn arms(&self, now: f32) {
        let running = summon::running();
        let since = now - summon::ignited();
        for (k, c) in self.candles.iter().enumerate() {
            let a = &c.arm;
            if !a.r.alive() { continue; }
            if !c.lit.get() {
                if a.off_at.get() < 0.0 { continue; }
                let left = 1.0 - (now - a.off_at.get()) / ARM_FADE;
                if left > 0.0 { let o = a.tint.get(); a.r.set_color(o.alpha(o.a * left)); }
                else { a.off_at.set(-10.0); a.r.gameObject().SetActive(false); }
                continue;
            }
            let u = now - a.lit_at.get();
            let mut colour = Color::rgb(1.0, 0.62, 0.25);
            let mut al = (u / 0.35).clamp(0.0, 1.0) * (0.55 + 0.45 * (1.0 - u / 0.9).clamp(0.0, 1.0) + 0.06 * (now * 3.1 + k as f32).sin());
            if let Some(being) = running {
                colour = Color::lerp(Color::WHITE, glow_of(being), (since / 0.5).clamp(0.0, 1.0));
                al = 0.75 + 0.25 * (1.0 - since / 0.8).clamp(0.0, 1.0) + 0.08 * (now * 6.0 + k as f32 * 1.3).sin();
            }
            let tint = colour.alpha(al.clamp(0.0, 1.0));
            a.tint.set(tint);
            a.r.set_color(tint);
        }
    }
    fn flames(&self, now: f32) {
        if !self.candles.iter().any(|c| c.lit.get()) { return; }
        let on = candle_on();
        let fi = (now * FPS) as usize;
        let running = summon::running();
        for (k, c) in self.candles.iter().enumerate().filter(|c| c.1.lit.get()) {
            let (glow, wild) = match running {
                Some(being) => candle_wild(being, now, k),
                None => (Color::new(1.0, 1.0, 1.0, 0.8 + 0.2 * (now * 9.0 + k as f32 * 1.7).sin()), 0),
            };
            if c.r.alive() { c.r.set_sprite(on[(fi * (1 + wild) + k * 3) % on.len()]); }
            if c.glow.get().alive() { c.glow.get().set_color(glow); }
        }
    }
    fn offer(&self) {
        let free = !self.demon_up() && summon::running().is_none() && !self.meeting.get();
        for c in &self.candles { c.spot.on(free && !c.lit.get()); }
    }
}
/// The flames while a being is there: its colour, gusts when it comes and when it strikes.
fn candle_wild(being: Being, now: f32, k: usize) -> (Color, usize) {
    let gust = |t: f32, dur: f32| if t < 0.0 || t > dur { 0.0 } else { (t / 0.1).clamp(0.0, 1.0) * (1.0 - t / dur) * (0.75 + 0.25 * (t * 40.0).sin()) };
    let g = gust(now - summon::ignited() - k as f32 * 0.05, 1.3).max(gust(now - summon::struck() - 0.15 - k as f32 * 0.04, 0.8));
    let c = Color::lerp(Color::WHITE, glow_of(being), 0.55);
    let al = 0.78 + 0.12 * (now * 13.0 + k as f32 * 1.7).sin() + 0.10 * (now * 29.0 + k as f32 * 2.9).sin();
    (c.alpha((al * (1.0 - 0.9 * g)).clamp(0.0, 1.0)), if g > 0.05 { 2 } else { 1 })
}

pub fn tick() {
    let Some(r) = ritual().filter(|r| r.root.alive()) else { return };
    let now = engine::time();
    let meeting = frame::meeting();
    if meeting && !r.meeting.get() {
        r.all_out();
        r.end_demon(false);
        summon::forget_order();
    }
    r.meeting.set(meeting);
    summon::tick();
    r.arms(now);
    r.flames(now);
    r.offer();
    if summon::running().is_some() || !r.demon_up() { return; }
    let t = now - r.start.get();
    r.animate_demon(t);
    if now::am_host() && r.demon_up() && (KILL_FROM..=SECS).contains(&t) && now >= r.next_kill.get() {
        r.next_kill.set(now + 0.1);
        demon_kills();
    }
}

fn demon_kills() {
    for p in now::players() {
        if now::data(p).is_none_or(|d| d.IsDead() || d.Disconnected()) { continue; }
        let at = p.GetTruePosition() - AT;
        if p.inVent() || (at.x / KILL.x).powi(2) + (at.y / KILL.y).powi(2) > 1.0 { continue; }
        let id = p.PlayerId();
        net::tell(SUB_VICTIM, |w| w.Write_Byte(id));
        demon::took(id);
        let name = common::people::name(p);
        match guard(|| summon::die(p)) { Ok(()) => info!("[Halloween/Villa] pentagram: the demon took {name}"), Err(e) => warning!("[Halloween/Villa] demon kill failed: {e}") }
    }
}

/// The local player lights candle `k`.
fn light(k: usize) {
    let (Some(r), Some(me)) = (ritual(), now::me().filter(|m| alive_player(*m))) else { return };
    if r.lit(k) || r.demon_up() || summon::running().is_some() { return; }
    r.set_lit(k, true);
    if now::am_host() { summon::candle_lit(k, me.PlayerId()); }
    net::tell(SUB_CANDLE, |w| w.Write_Byte(k as u8));
    check(&r);
}
/// Host: do all five burn?
fn check(r: &Ritual) {
    if !now::am_host() || r.demon_up() || r.meeting.get() || summon::running().is_some() || !r.all_lit() { return; }
    if options::SUMMONING.sel() != 2 { return summon::host_start(); }
    net::tell(SUB_START, |_| ());
    r.start_demon();
}

fn candle_told(_: u8, m: MessageReader, from: PlayerControl) {
    let k = m.ReadByte() as usize;
    let Some(r) = ritual().filter(|_| k < 5) else { return };
    if !alive_player(from) || !season::kill_gate::near(from, r.candles[k].at, REACH) || summon::running().is_some() { return; }
    r.set_lit(k, true);
    if now::am_host() { summon::candle_lit(k, from.PlayerId()); }
    check(&r);
}
fn start_told(_: u8, _: MessageReader, from: PlayerControl) {
    let Some(r) = ritual() else { return };
    if !net::require_host(from, "Hollowmere.Ritual") { return; }
    for k in 0..5 { r.set_lit(k, true); }
    r.start_demon();
}
fn victim_told(_: u8, m: MessageReader, from: PlayerControl) {
    let id = m.ReadByte();
    if net::require_host(from, "Hollowmere.RitualVictim") { demon::took(id); }
}
pub fn start() {
    net::on(SUB_CANDLE, candle_told);
    net::on(SUB_START, start_told);
    net::on(SUB_VICTIM, victim_told);
}

#[cfg(debug_assertions)]
pub fn test_light(k: usize) -> String {
    let Some(r) = ritual() else { return "no ritual".into() };
    light(k);
    format!("lit {:?} demon {}", (0..5).map(|k| r.lit(k)).collect::<Vec<_>>(), r.demon_up())
}
