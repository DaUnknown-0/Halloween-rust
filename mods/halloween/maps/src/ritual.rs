//! The pentagram of the cemetery (C# GraveyardWorld.Ritual): five candles; when all burn, the host starts the ritual and the demon rises.
//! Who stands in the circle while it is there is taken. Messages of module `MANOR`: 20 candle [u8 which], 21 start (host), 22 victim
//! [u8 player] (host). The dead of the demon are kept by the base (`hw_base::demon`), which also keeps scene, report and role line quiet.
use crate::{sound, world};
use atlas_base::prelude::*;
use atlas_base::uses::{self, Spot};
use hw_base::{demon, MANOR, SEASON};
use std::rc::Rc;

pub const SUB_CANDLE: u8 = 20;
pub const SUB_START: u8 = 21;
pub const SUB_VICTIM: u8 = 22;
const CENTER: Vector2 = Vector2 { x: 9.5, y: 0.0 };
const STAR: (f32, f32) = (1.52, 1.216);
const KILL: (f32, f32) = (1.1, 0.88);
const SECONDS: f32 = 6.66;
const KILL_FROM: f32 = 2.0;
const REACH: f32 = 0.9;
const PPM: f32 = 160.0;
const FPS: f32 = 12.0;
const ART: &str = "hw2026.graveyard_egg.";

struct Candle { at: Vector2, r: Gc<SpriteRenderer>, glow: Gc<SpriteRenderer>, lit: Cell<bool>, spot: Spot }
struct Art { off: Gc<Sprite>, on: Vec<Gc<Sprite>>, rise: Vec<Gc<Sprite>>, idle: Vec<Gc<Sprite>>, sink: Vec<Gc<Sprite>>, floor: Gc<Sprite>, mid: f32 }
pub struct Ritual {
    root: Gc<GameObject>, candles: Vec<Candle>, art: Rc<Art>, demon: Held<SpriteRenderer>, floor: Held<SpriteRenderer>,
    start: Cell<f32>, next_check: Cell<f32>, in_meeting: Cell<bool>,
}

fn gcs(l: Vec<Sprite>) -> Vec<Gc<Sprite>> { l.into_iter().map(Gc::new).collect() }
fn frames(prefix: &str, most: usize) -> Vec<Sprite> {
    (1..=most).map_while(|i| { let f = format!("{ART}{prefix}{i}.png"); SEASON.has(&f).then(|| SEASON.sprite_ppu(&f, PPM, v2(0.5, 0.0))).and_then(|s| s.live()) }).collect()
}
fn art_of(file: &str, pivot: Vector2) -> Option<Sprite> {
    let f = format!("{ART}{file}");
    if !SEASON.has(&f) { return None; }
    SEASON.sprite_ppu(&f, PPM, pivot).live()
}
/// Where the middle of the pit is above its lower edge, in units.
fn pit_height() -> f32 {
    SEASON.read(&format!("{ART}egg_demon.txt")).and_then(|d| core::str::from_utf8(&d).ok().and_then(|s| s.trim().parse::<f32>().ok())).map_or(0.25, |px| px / PPM)
}
fn load_art() -> Art {
    let feet = v2(0.5, 0.0);
    let off = art_of("egg_candle_off.png", feet).unwrap_or_else(|| painted_candle(false, 0));
    let mut on = frames("egg_candle_on_", 4);
    if on.is_empty() { on = vec![painted_candle(true, 0), painted_candle(true, 1)]; }
    let rise = frames("egg_demon_rise_", 12);
    let mut idle = frames("egg_demon_idle_", 8);
    let sink = frames("egg_demon_sink_", 8);
    if idle.is_empty() && rise.is_empty() { idle = vec![painted_demon()]; }
    let floor = art_of("egg_demon_floor_glow.png", v2(0.5, 0.5)).unwrap_or_else(painted_glow);
    info!("[Halloween/Graveyard] pentagram art: candle {}, demon {}/{}/{} frames", if on.len() > 2 { "delivered" } else { "fallback" }, rise.len(), idle.len(), sink.len());
    Art { off: Gc::new(off), on: gcs(on), rise: gcs(rise), idle: gcs(idle), sink: gcs(sink), floor: Gc::new(floor), mid: pit_height() }
}

/// `w` x `h` pixels, painted from the bottom left.
fn painted(key: &str, w: i32, h: i32, pivot: Vector2, px: impl Fn(i32, i32) -> Color) -> Sprite {
    SEASON.made(key, || {
        let t = common::ui::paint_colors(w, h, |x, y| px(x.floor() as i32, (h as f32 - y).floor() as i32));
        Some(Sprite::Create_Texture2D_Rect_Vector2_Single(t, Rect::new(0.0, 0.0, w as f32, h as f32), pivot, PPM))
    })
}
fn rgb(r: u8, g: u8, b: u8, a: u8) -> Color { Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0) }
fn painted_candle(lit: bool, phase: i32) -> Sprite {
    painted(&format!("gy_candle_{lit}_{phase}"), 32, 64, v2(0.5, 0.0), move |x, y| {
        let body = (10..=21).contains(&x) && (2..=36).contains(&y);
        if body && (x == 10 || x == 21 || y == 2 || y == 36) { return rgb(22, 18, 26, 255); }
        if body { return rgb(232, 224, 200, 255); }
        if lit {
            let (fx, fy) = ((x as f32 - 15.5 - if phase == 1 { 1.0 } else { 0.0 }) / 4.5, (y as f32 - 46.0) / 9.0);
            if fx * fx + fy * fy <= 1.0 { return rgb(255, 196, 64, 255); }
        }
        Color::CLEAR
    })
}
fn painted_demon() -> Sprite {
    painted("gy_demon", 160, 320, v2(0.5, 0.0), |x, y| {
        let (fx, fy) = ((x as f32 - 80.0) / 60.0, (y as f32 - 140.0) / 140.0);
        let body = fx * fx + fy * fy <= 1.0;
        let horn = y > 250 && y < 310 && ((x - (40 + (y - 250) / 3)).abs() < 6 || (x - (120 - (y - 250) / 3)).abs() < 6);
        if y > 205 && y < 220 && ((x - 62).abs() < 8 || (x - 98).abs() < 8) { return rgb(255, 70, 40, 255); }
        if body || horn { rgb(48, 10, 16, 235) } else { Color::CLEAR }
    })
}
fn painted_glow() -> Sprite {
    painted("gy_glow", 256, 205, v2(0.5, 0.5), |x, y| {
        let (fx, fy) = ((x as f32 - 128.0) / 128.0, (y as f32 - 102.5) / 102.5);
        rgb(220, 30, 20, ((1.0 - (fx * fx + fy * fy).sqrt()).clamp(0.0, 1.0) * 150.0) as u8)
    })
}

/// The depth of something that stands on this line, a hair before a player there.
fn depth(y: f32) -> f32 { place::depth(y) - 0.0002 }
fn inside_circle(p: Vector2) -> bool {
    let (dx, dy) = ((p.x - CENTER.x) / KILL.0, (p.y - CENTER.y) / KILL.1);
    dx * dx + dy * dy <= 1.0
}
fn candle_place(k: usize) -> Vector2 {
    let a = core::f32::consts::FRAC_PI_2 + k as f32 * core::f32::consts::TAU * 2.0 / 5.0;
    CENTER + v2(STAR.0 * a.cos(), STAR.1 * a.sin())
}

impl Ritual {
    pub fn build() -> Ritual {
        demon::clear();
        let art = Rc::new(load_art());
        let root = place::child(place::world(), "Ravenhollow_Ritual", 0);
        place::unscale(root.transform(), place::world().transform());
        root.transform().set_position(Vector3::ZERO);
        let glow_art = art_of("egg_candle_glow.png", v2(0.5, 0.5));
        let candles = (0..5).map(|k| {
            let at = candle_place(k);
            let go = place::child(root, &format!("RitualCandle_{k}"), 0);
            go.transform().set_localPosition(v3(at.x, at.y, depth(at.y)));
            let r = go.add::<SpriteRenderer>();
            r.set_sprite(art.off.get());
            let glow = glow_art.map_or(SpriteRenderer::NULL, |s| {
                let g = place::child(go, &format!("RitualCandleGlow_{k}"), 0);
                g.transform().set_localPosition(v3(0.0, 0.42, 0.0001));
                let gr = g.add::<SpriteRenderer>();
                gr.set_sprite(s);
                g.SetActive(false);
                gr
            });
            let spot = uses::spot(at, REACH, "LIGHT", "task_gy_icon_candle.png", move || world::with_ritual(|r| r.light(k)));
            Candle { at, r: Gc::new(r), glow: Gc::new(glow), lit: Cell::new(false), spot }
        }).collect();
        Ritual { root: Gc::new(root), candles, art, demon: Held::new(SpriteRenderer::NULL), floor: Held::new(SpriteRenderer::NULL), start: Cell::new(-1.0), next_check: Cell::new(0.0), in_meeting: Cell::new(false) }
    }
    pub fn destroy(&self) {
        for c in &self.candles { c.spot.remove(); }
        if self.root.alive() { UObject::Destroy(self.root.get()); }
    }
    fn running(&self) -> bool { self.start.get() >= 0.0 }

    pub fn tick(&self, _dt: f32) {
        if !self.root.alive() { return; }
        let now = engine::time();
        let meeting = atlas_base::frame::meeting();
        if meeting && !self.in_meeting.get() {
            for k in 0..5 { self.set_lit(k, false); }
            self.end(false);
        }
        self.in_meeting.set(meeting);
        let fi = (now * FPS) as usize;
        for (k, c) in self.candles.iter().enumerate() {
            if !c.lit.get() { continue; }
            if c.r.alive() && !self.art.on.is_empty() { c.r.set_sprite(self.art.on[(fi + k * 3) % self.art.on.len()].get()); }
            if c.glow.alive() { c.glow.set_color(Color::new(1.0, 1.0, 1.0, 0.8 + 0.2 * (now * 9.0 + k as f32 * 1.7).sin())); }
        }
        let me_alive = common::now::me().is_some_and(|m| common::net::alive(m));
        for c in &self.candles { c.spot.on(!c.lit.get() && !self.running() && !meeting && me_alive); }
        if !self.running() { return; }
        let t = now - self.start.get();
        self.animate(t);
        if common::now::am_host() && t >= KILL_FROM && t <= SECONDS && now >= self.next_check.get() {
            self.next_check.set(now + 0.1);
            host_kill_inside();
        }
        if t > SECONDS + self.art.sink.len() as f32 / FPS { self.end(true); }
    }

    fn light(&self, k: usize) {
        if self.candles.get(k).is_none_or(|c| c.lit.get()) || self.running() { return; }
        self.set_lit(k, true);
        MANOR.send(SUB_CANDLE, |w| w.Write_Byte(k as u8));
        self.host_check();
    }
    fn set_lit(&self, k: usize, on: bool) {
        let Some(c) = self.candles.get(k).filter(|c| c.lit.get() != on) else { return };
        c.lit.set(on);
        if c.r.alive() { c.r.set_sprite(match self.art.on.first() { Some(s) if on => s.get(), _ => self.art.off.get() }); }
        if c.glow.alive() { c.glow.gameObject().SetActive(on); }
        if on {
            let vol = common::now::me().map_or(0.0, |m| (1.0 - (m.GetTruePosition() - c.at).magnitude() / 9.0).clamp(0.0, 1.0));
            if vol > 0.02 { sound::CLICK.play(0.7 * vol); }
        }
    }
    fn host_check(&self) {
        if !common::now::am_host() || self.running() || self.in_meeting.get() || self.candles.iter().any(|c| !c.lit.get()) { return; }
        MANOR.send(SUB_START, |_| ());
        self.begin();
    }
    fn begin(&self) {
        if self.running() || !self.root.alive() { return; }
        self.start.set(engine::time());
        self.next_check.set(0.0);
        let root = self.root.get();
        if !self.floor.get().alive() {
            let g = place::child(root, "RitualFloorGlow", 0);
            g.transform().set_localPosition(v3(CENTER.x, CENTER.y, place::FLOOR_Z - 1.5));
            let r = g.add::<SpriteRenderer>();
            r.set_sprite(self.art.floor.get());
            self.floor.set(r);
        }
        if !self.demon.get().alive() {
            let d = place::child(root, "RitualDemon", 0);
            let feet = CENTER + v2(0.0, -self.art.mid);
            d.transform().set_localPosition(v3(feet.x, feet.y, depth(feet.y)));
            self.demon.set(d.add::<SpriteRenderer>());
        }
        self.floor.get().gameObject().SetActive(true);
        self.demon.get().gameObject().SetActive(true);
        self.animate(0.0);
        sound::knell(0.9);
        sound::WHOOSH.play(0.8);
        info!("[Halloween/Graveyard] pentagram: all candles lit, the demon rises for {SECONDS:.2} s");
    }
    fn animate(&self, t: f32) {
        let demon = self.demon.get();
        if !demon.alive() { return; }
        let a = &self.art;
        let f = (t * FPS) as usize;
        let s = if f < a.rise.len() { Some(&a.rise[f]) }
            else if t <= SECONDS { if a.idle.is_empty() { a.rise.last() } else { Some(&a.idle[(f - a.rise.len()) % a.idle.len()]) } }
            else { a.sink.get((((t - SECONDS) * FPS) as usize).min(a.sink.len().saturating_sub(1))) };
        if let Some(s) = s { if s.alive() { demon.set_sprite(s.get()); } }
        let floor = self.floor.get();
        if floor.alive() {
            let pulse = 0.75 + 0.25 * (t * 7.0).sin();
            let fade = if t <= SECONDS { (t / 0.4).clamp(0.0, 1.0) } else { (1.0 - (t - SECONDS) / 0.6).clamp(0.0, 1.0) };
            floor.set_color(Color::new(1.0, 1.0, 1.0, pulse * fade));
        }
    }
    fn end(&self, candles_out: bool) {
        if !self.running() { return; }
        self.start.set(-1.0);
        for r in [self.demon.get(), self.floor.get()] { if r.alive() { r.gameObject().SetActive(false); } }
        if candles_out {
            for k in 0..5 { self.set_lit(k, false); }
            sound::WHOOSH.play(0.4);
        }
        info!("[Halloween/Graveyard] pentagram: over");
    }
}

fn host_kill_inside() {
    let victims: Vec<PlayerControl> = atlas_base::frame::all().iter().filter(|p| !p.in_vent && common::net::alive(p.who) && inside_circle(p.who.GetTruePosition())).map(|p| p.who).collect();
    for p in victims {
        let id = p.PlayerId();
        MANOR.send(SUB_VICTIM, |w| w.Write_Byte(id));
        demon::took(id);
        let kill = || if common::now::free_play() { p.MurderPlayer(p, MurderResultFlags::Succeeded); } else { tor::Helpers::MurderPlayer_PlayerControl_PlayerControl_Boolean(p, p, false); };
        match guard(kill) {
            Ok(()) => info!("[Halloween/Graveyard] pentagram: the demon took {}", common::people::name(p)),
            Err(e) => warning!("[Halloween/Graveyard] demon kill failed: {e}"),
        }
    }
}

fn on_candle(_: u8, r: MessageReader, from: PlayerControl) {
    let k = r.ReadByte() as usize;
    world::with_ritual(|x| {
        let Some(c) = x.candles.get(k) else { return };
        if !common::net::alive(from) || !season::kill_gate::near(from, c.at, REACH) { return; }
        x.set_lit(k, true);
        x.host_check();
    });
}
fn on_start(_: u8, _: MessageReader, from: PlayerControl) {
    world::with_ritual(|x| {
        if !common::net::require_host(from, "Ravenhollow.Ritual") { return; }
        for k in 0..5 { x.set_lit(k, true); }
        x.begin();
    });
}
fn on_victim(_: u8, r: MessageReader, from: PlayerControl) {
    let id = r.ReadByte();
    if common::net::require_host(from, "Ravenhollow.Victim") { demon::took(id); }
}
pub fn start() {
    MANOR.on(SUB_CANDLE, on_candle);
    MANOR.on(SUB_START, on_start);
    MANOR.on(SUB_VICTIM, on_victim);
}

il2::on_test! {
    // gyritual [light <which>|all|end]: as if the candle was lit here; without a word the state
    "gyritual" => |a| {
        let mut out = String::from("not on Ravenhollow");
        world::with_ritual(|r| {
            match a.first() {
                Some(&"light") => r.light(a.get(1).and_then(|k| k.parse().ok()).unwrap_or(0)),
                Some(&"all") => (0..5).for_each(|k| r.light(k)),
                Some(&"end") => r.end(true),
                _ => (),
            }
            let lit: Vec<u8> = r.candles.iter().map(|c| c.lit.get() as u8).collect();
            let at: Vec<String> = r.candles.iter().map(|c| format!("{:.2},{:.2}", c.at.x, c.at.y)).collect();
            out = format!("lit {lit:?} running {} t {:.2} at {}", r.running(), if r.running() { engine::time() - r.start.get() } else { 0.0 }, at.join(" "));
        });
        out
    };
}
