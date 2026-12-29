//! The life of the manor: the secret passages, the midnight clock, candles in the dark rooms, suits of armour that look after you, the
//! stairs to the upper floor, and what the portraits see (C# HollowmereWorld and HollowmereWorld.Stairs). What is where is data (`tables`),
//! so that a second manor can hand in its own.
use crate::sound::*;
use crate::tables::{self, Secret, Stair};
use crate::{net, options};
use atlas_base::map::Def;
use atlas_base::uses::Spot;
use atlas_base::{blocks, props, sabotage, uses};
use atlas_base::prelude::*;
use std::rc::Rc;

const PASS: f32 = 1.2;
const SNAP_AT: f32 = 0.5;
const REACH: f32 = 1.0;
const WARN: f32 = 5.0;
const CANDLE_RADIUS: f32 = 3.5;
pub const SUB_SECRET: u8 = 2;
pub const SUB_CLOCK: u8 = 3;
pub const SUB_CANDLE: u8 = 4;

// ---------------------------------------------------------------------------------------------- furniture with other pictures

/// A piece of furniture that has other pictures, `Prop/<kind>/<x>/<y>/<name>` in the sheets of the map.
pub struct Swap { pub r: Gc<SpriteRenderer>, orig: Gc<Sprite>, vars: Vec<(&'static str, Gc<Sprite>)>, pub at: Vector2, shown: Cell<Option<&'static str>> }
impl Swap {
    pub fn alive(&self) -> bool { self.r.alive() }
    /// None: as it stood.
    pub fn show(&self, var: Option<&'static str>) {
        if !self.r.alive() || self.shown.get() == var { return; }
        let s = var.and_then(|v| self.vars.iter().find(|e| e.0 == v)).map_or_else(|| self.orig.get(), |e| e.1.get());
        if s.alive() && !self.r.sprite().same(s) { self.r.set_sprite(s); }
        self.shown.set(var);
    }
    pub fn shown(&self) -> Option<&'static str> { self.shown.get() }
}
pub fn collect(d: &Def, kind: &str, vars: &[&'static str]) -> Vec<Swap> {
    props::of_kind(kind).into_iter().filter_map(|(i, r, at)| {
        let p = d.props.get(i)?;
        let key = format!("Prop/{}/{:.3}/{:.3}", p.kind, p.at.x, p.at.y);
        let vars: Vec<_> = vars.iter().filter_map(|v| { let s = blocks::picture(d, &format!("{key}/{v}"), 1.0); s.alive().then(|| (*v, Gc::new(s))) }).collect();
        if vars.is_empty() { warning!("[Halloween/Villa] no variant sprites for {key}"); }
        Some(Swap { r: Gc::new(r), orig: Gc::new(r.sprite()), vars, at, shown: Cell::new(None) })
    }).collect()
}

// ---------------------------------------------------------------------------------------------- the world of one round

struct Moved { t: Gc<Transform>, scale: Vector3, at: Vector3, width: f32 }
struct Passage { secret: &'static Secret, props: Vec<Moved>, anim: Cell<f32>, spot: Spot, back: Option<Spot> }
struct Candle { prop: Swap, spot: Spot, until: Cell<f32> }
struct Suit { prop: Swap, want: Cell<Option<(Option<&'static str>, f32)>> }
#[derive(Default)]
struct Clock { next: Cell<f32>, open_at: Cell<f32>, flicker: Cell<f32>, pendulum: Cell<f32>, shake: Cell<f32>, warned: Cell<bool>, strikes: Cell<u32>, shut: RefCell<Vec<Gc<PlainDoor>>> }
pub struct World {
    passages: Vec<Passage>, clock_props: Vec<Swap>, portraits: Vec<Swap>, suits: Vec<Suit>, lamps: Vec<Swap>, candles: Vec<Candle>, dark_areas: Vec<Vec<Vector2>>, stairs: &'static [Stair],
    clock: Clock, sounds: RefCell<Vec<(f32, &'static Cue, f32)>>, dark: Cell<f32>, cand: Cell<f32>, blow_wait: Cell<f32>, secret_wait: Cell<f32>,
    /// Since when, to where, moved already.
    pass: Cell<Option<(f32, Vector2, bool)>>, veil: Held<SpriteRenderer>, next_suit: Cell<f32>, stair_prev: Cell<Option<Vector2>>, stair_wait: Cell<f32>,
}
struct State { world: RefCell<Option<Rc<World>>>, last_body: Cell<Option<Vector2>> }
static S: MainCell<State> = MainCell::new(State { world: RefCell::new(None), last_body: Cell::new(None) });
pub fn world() -> Option<Rc<World>> { S.world.borrow().clone() }

static FEATURE: place::Feature = place::Feature::new("hollowmere", |d| d.key == crate::map::KEY, built, gone).sees(sight);
pub fn start() {
    place::add(&FEATURE);
    net::on(SUB_SECRET, secret_used);
    net::on(SUB_CLOCK, clock_told);
    net::on(SUB_CANDLE, candle_told);
}

fn built() {
    let d = place::map();
    let (large, upper) = crate::map::variant();
    S.last_body.set(None);
    crate::curios::build();
    let secrets: &'static [Secret] = if large { tables::SECRETS_LARGE } else { tables::SECRETS_SMALL };
    let passages = secrets.iter().enumerate().map(|(i, s)| {
        let mut moved = Vec::new();
        let mut take = |kind: &str, near: Vector2| for (_, r, at) in props::of_kind(kind) {
            if (at - near).magnitude() > 2.5 { continue; }
            let t = r.transform();
            let width = r.sprite().live().map_or(1.0, |s| s.bounds().extents.x * 2.0);
            moved.push(Moved { t: Gc::new(t), scale: t.localScale(), at: t.position(), width });
        };
        take(s.prop, s.entry);
        match s.key { "dumbwaiter" => take(s.prop, s.exit), "tunnel" => take("tunnelausgang", s.exit), _ => () }
        let spot = uses::spot(s.entry, REACH, "ENTER", "task_villa_btn_secret.png", move || enter(i, 0));
        let back = s.both.then(|| uses::spot(s.exit, REACH, "ENTER", "task_villa_btn_secret.png", move || enter(i, 1)));
        Passage { secret: s, props: moved, anim: Cell::new(-10.0), spot, back }
    }).collect();
    let mut portraits = collect(&d, "portrait", &["l", "r"]);
    for k in ["portrait_dame", "portrait_offizier", "portrait_katze", "portrait_maedchen"] { portraits.extend(collect(&d, k, &["l", "r"])); }
    let candles: Vec<Candle> = collect(&d, "kandelaber", &["off"]).into_iter().enumerate().map(|(i, prop)| {
        let spot = uses::spot(prop.at, REACH + 0.2, "LIGHT", "task_villa_btn_candle.png", move || candle_pressed(i));
        prop.show(Some("off"));
        Candle { prop, spot, until: Cell::new(0.0) }
    }).collect();
    let dark: Vec<&str> = (if large { tables::DARK_LARGE } else { tables::DARK_SMALL }).iter().chain(if upper { tables::DARK_UPPER } else { &[] }).copied().collect();
    let dark_areas: Vec<Vec<Vector2>> = d.rooms.iter().filter(|r| dark.contains(&r.key.as_str()) && r.area.len() >= 3).map(|r| r.area.clone()).collect();
    let w = World {
        passages, clock_props: collect(&d, "standuhr", &["p1", "p2"]), portraits, lamps: collect(&d, "scheinwerfer", &["off"]),
        suits: collect(&d, "ruestung", &["l", "r"]).into_iter().map(|prop| Suit { prop, want: Cell::new(None) }).collect(),
        candles, dark_areas, stairs: if upper { tables::STAIRS } else { &[] },
        clock: Clock::default(), sounds: RefCell::new(Vec::new()), dark: Cell::new(0.0), cand: Cell::new(0.0),
        blow_wait: Cell::new(0.0), secret_wait: Cell::new(0.0), pass: Cell::new(None), veil: Held::new(SpriteRenderer::NULL), next_suit: Cell::new(0.0), stair_prev: Cell::new(None), stair_wait: Cell::new(0.0),
    };
    w.clock.next.set(-1.0);
    w.clock.shake.set(-10.0);
    info!("[Halloween/Villa] world ready: {} secret passage(s), props {}, clock {:.0} s ({} prop, {} portraits, {} spots), {} candle(s), dark areas {} (vision {:.0}%), {} armour, {} stair(s)",
        w.passages.len(), w.passages.iter().map(|p| p.props.len().to_string()).collect::<Vec<_>>().join("/"), options::clock_seconds(), w.clock_props.len(), w.portraits.len(), w.lamps.len(), w.candles.len(), w.dark_areas.len(),
        options::dark_factor() * 100.0, w.suits.len(), w.stairs.len());
    *S.world.borrow_mut() = Some(Rc::new(w));
    crate::modules_built(&d);
}
fn gone() {
    crate::modules_gone();
    let Some(w) = S.world.take() else { return };
    w.end_pass(true);
    for s in &w.passages { s.spot.remove(); if let Some(b) = &s.back { b.remove(); } }
    for c in &w.candles { c.spot.remove(); }
    if w.veil.get().alive() { UObject::Destroy(w.veil.get().gameObject()); }
}

every_frame! { TICK; while { FEATURE.live() } {
    let Some(w) = world() else { return };
    let (dt, now) = (engine::delta_time(), engine::time());
    w.animate(now);
    w.armour(now);
    w.clock_tick(dt, now);
    w.candle_tick(dt, now);
    w.stairs_tick(now);
    crate::modules_tick();
    w.pass_tick(now);
    w.offers(now);
} }

/// Is this inside the outline?
pub fn inside(p: Vector2, poly: &[Vector2]) -> bool {
    let mut c = false;
    let mut j = poly.len().wrapping_sub(1);
    for i in 0..poly.len() {
        if (poly[i].y > p.y) != (poly[j].y > p.y) && p.x < (poly[j].x - poly[i].x) * (p.y - poly[i].y) / (poly[j].y - poly[i].y) + poly[i].x { c = !c; }
        j = i;
    }
    c
}
/// Value noise in place of `Mathf.PerlinNoise`: the lamps flicker with it.
fn flicker_on(t: f32) -> bool {
    let at = t * 9.0;
    let (i, f) = (at.floor() as u32, at.fract());
    let value = |n: u32| (n.wrapping_mul(2_654_435_761) >> 8 & 0xFFFF) as f32 / 65535.0;
    let ease = f * f * (3.0 - 2.0 * f);
    value(i) + (value(i + 1) - value(i)) * ease > 0.45
}
pub fn impostor(p: PlayerControl) -> bool { p.alive() && p.Data().live().and_then(|d| d.Role().live()).is_some_and(|r| r.IsImpostor()) }
pub fn alive_player(p: PlayerControl) -> bool { p.alive() && p.Data().live().is_some_and(|d| !d.IsDead()) }
/// Volume of something at a place, by the distance to the player.
pub fn heard(at: Vector2, range: f32) -> f32 { frame::me().map_or(0.0, |m| (1.0 - (m.at - at).magnitude() / range).clamp(0.0, 1.0)) }
pub fn snap_to(me: PlayerControl, at: Vector2) { me.NetTransform().RpcSnapTo(at - (me.GetTruePosition() - me.transform().position().xy())); }

fn sight(_: Vector2) -> f32 {
    let Some(w) = world() else { return 1.0 };
    let now = engine::time();
    let cand = w.cand.get();
    let mut f = 1.0 + (options::dark_factor() - 1.0) * w.dark.get() * (1.0 - cand);
    if cand > 0.0 && frame::lights_out() {
        if let (Some(me), Some(ship), Some(sw)) = (now::me(), ShipStatus::Instance().live(), sabotage::system::<SwitchSystem>(SystemTypes::Electrical)) {
            if !tor::Helpers::hasImpVision(me.Data()) {
                let lit = ship.MinLightRadius() + (ship.MaxLightRadius() - ship.MinLightRadius()) * (sw.Value() as f32 / 255.0);
                let boost = (ship.MaxLightRadius() / lit.max(0.05)).clamp(1.0, 5.0);
                f *= 1.0 + (boost - 1.0) * cand;
            }
        }
    }
    if now < w.clock.flicker.get() && !flicker_on(now) { f *= 0.45; }
    f
}

impl World {
    /// The lamps of the house flicker for a while.
    pub fn flicker(&self, secs: f32) { self.clock.flicker.set(engine::time() + secs); }
    /// Where the candles of the dark rooms stand.
    pub fn candle_places(&self) -> Vec<Vector2> { self.candles.iter().map(|c| c.prop.at).collect() }

    // ------------------------------------------------------------------------------------------ secret passages

    fn animate(&self, now: f32) {
        const DUR: f32 = 0.9;
        for p in &self.passages {
            let t = now - p.anim.get();
            if t > DUR + 0.1 { continue; }
            let (k, done) = ((t / DUR).clamp(0.0, 1.0), t >= DUR);
            for m in &p.props {
                if !m.t.alive() { continue; }
                let (mut scale, mut at) = (m.scale, m.at);
                if !done {
                    match p.secret.key {
                        "bookcase" => { let sx = (k * core::f32::consts::PI).cos().abs().max(0.08); scale.x *= sx; at.x += m.width * (1.0 - sx) / 2.0; }
                        "tapestry" => { scale.y *= 1.0 + (k * core::f32::consts::PI).sin() * 0.14; at.x += (k * core::f32::consts::PI * 3.0).sin() * 0.03; }
                        _ => at.y += (k * core::f32::consts::PI * 4.0).sin().abs() * 0.06 * (1.0 - k),
                    }
                }
                m.t.set_localScale(scale);
                m.t.set_position(at);
            }
        }
    }
    fn play_passage(&self, i: usize) {
        let Some(p) = self.passages.get(i) else { return };
        p.anim.set(engine::time());
        let s = p.secret;
        let vol = frame::me().map_or(0.0, |m| (1.0 - (m.at - s.entry).magnitude().min((m.at - s.exit).magnitude()) / 12.0).clamp(0.0, 1.0));
        if vol <= 0.02 { return; }
        match s.key { "bookcase" => &CREAK, "tapestry" => &WHOOSH, "dumbwaiter" => &CLACK, _ => &GRIND }.play(0.9 * vol);
    }
    fn end_pass(&self, gone: bool) {
        if self.pass.take().is_none() { return; }
        self.cover(0.0);
        if gone { return; }
        if let Some(me) = now::me().filter(|m| m.Data().alive()) { me.set_moveable(true); }
        self.secret_wait.set(engine::time() + options::SECRET_COOLDOWN.num());
    }
    fn pass_tick(&self, now: f32) {
        let Some((since, to, moved)) = self.pass.get() else { return };
        let t = now - since;
        let Some(me) = frame::me().filter(|m| !m.dead && !frame::meeting()) else { return self.end_pass(false) };
        self.cover(if t < 0.4 { t / 0.4 } else if t < 0.8 { 1.0 } else { ((PASS - t) / 0.4).clamp(0.0, 1.0) });
        if !moved && t >= SNAP_AT {
            self.pass.set(Some((since, to, true)));
            snap_to(me.who, to);
        }
        if t >= PASS { self.end_pass(false); }
    }
    /// The black over the screen while one is on the way.
    fn cover(&self, a: f32) {
        if !self.veil.get().alive() {
            let Some(f) = now::hud().and_then(|h| h.FullScreen().live()).filter(|_| a > 0.0) else { return };
            let v = instantiate(f, f.transform().parent());
            v.set_name(Str::new("Hollowmere_Passage"));
            v.set_enabled(true);
            self.veil.set(v);
        }
        let (v, on) = (self.veil.get(), a > 0.001);
        if v.gameObject().activeSelf() != on { v.gameObject().SetActive(on); }
        if on { v.set_color(Color::new(0.0, 0.0, 0.0, a)); }
    }

    // ------------------------------------------------------------------------------------------ candles

    fn set_candle(&self, i: usize, on: bool, send: bool) {
        let Some(c) = self.candles.get(i) else { return };
        let burn = options::CANDLE_BURN.num();
        c.until.set(if on { engine::time() + burn } else { 0.0 });
        c.prop.show(if on { None } else { Some("off") });
        let vol = heard(c.prop.at, 9.0);
        if vol > 0.02 { if on { CLICK.play(0.7 * vol) } else { WHOOSH.play(0.5 * vol) } }
        if send { net::tell(SUB_CANDLE, |w| { w.Write_Byte(i as u8); w.Write_Byte(on as u8) }); }
        info!("[Halloween/Villa] candle {i} {}", if on { "lit" } else { "out" });
    }
    fn candle_tick(&self, dt: f32, now: f32) {
        for c in &self.candles { if c.until.get() > 0.0 && now >= c.until.get() { c.until.set(0.0); c.prop.show(Some("off")); } }
        let (mut dark, mut lit) = (0.0, 0.0);
        if let Some(m) = frame::me().filter(|m| !m.dead && options::dark_factor() < 1.0) {
            if self.dark_areas.iter().any(|a| inside(m.at, a)) { dark = 1.0; }
            if self.candles.iter().any(|c| now < c.until.get() && (m.at - c.prop.at).magnitude() < CANDLE_RADIUS && place::in_view(m.at, c.prop.at + v2(0.0, 0.3))) { lit = 1.0; }
        }
        let step = |from: f32, to: f32| from + (to - from).clamp(-2.0 * dt, 2.0 * dt);
        self.dark.set(step(self.dark.get(), dark));
        self.cand.set(step(self.cand.get(), lit));
    }

    // ------------------------------------------------------------------------------------------ what the use button offers

    fn offers(&self, now: f32) {
        let secrets = options::SECRETS.bool();
        let wait = now < self.secret_wait.get();
        let idle = self.pass.get().is_none();
        for p in &self.passages {
            let text = || if wait { format!("WAIT {}", (self.secret_wait.get() - now).ceil() as i32) } else { "ENTER".into() };
            for spot in [Some(&p.spot), p.back.as_ref()].into_iter().flatten() {
                spot.on(secrets && idle);
                spot.ready(!wait);
                if secrets && spot.within() { spot.label(&text()); }
            }
        }
        let dark = options::dark_factor() < 1.0;
        let blow = options::blow_seconds();
        let imp = now::me().is_some_and(impostor);
        for c in &self.candles {
            let lit = now < c.until.get();
            c.spot.on(dark && idle && (!lit || imp && blow >= 0.0));
            if !lit {
                c.spot.ready(true);
                c.spot.icon("task_villa_btn_candle.png");
                c.spot.label("LIGHT");
            } else if imp {
                let wait = now < self.blow_wait.get();
                c.spot.ready(!wait);
                c.spot.icon("task_villa_btn_blow.png");
                if wait { c.spot.label(&format!("WAIT {}", (self.blow_wait.get() - now).ceil() as i32)); } else { c.spot.label("BLOW OUT"); }
            }
        }
    }

    // ------------------------------------------------------------------------------------------ suits of armour

    /// The helmet turns after whoever is near, a moment late.
    fn armour(&self, now: f32) {
        if self.suits.is_empty() || now < self.next_suit.get() { return; }
        self.next_suit.set(now + 0.2);
        let all = frame::all();
        for s in &self.suits {
            if !s.prop.alive() { continue; }
            let near = all.iter().filter(|p| !p.dead && p.who.Visible()).map(|p| p.at - s.prop.at).filter(|d| d.sqr_magnitude() < 3.5 * 3.5).min_by(|a, b| a.sqr_magnitude().total_cmp(&b.sqr_magnitude()));
            let want = near.filter(|d| d.x.abs() >= 0.45).map(|d| if d.x < 0.0 { "l" } else { "r" });
            if want == s.prop.shown() { s.want.set(None); continue; }
            match s.want.get() {
                Some((w, since)) if w == want => if now - since >= 0.7 { s.prop.show(want); s.want.set(None); },
                _ => s.want.set(Some((want, now))),
            }
        }
    }

    // ------------------------------------------------------------------------------------------ the midnight clock

    fn clock_tick(&self, dt: f32, now: f32) {
        let c = &self.clock;
        let due: Vec<(&'static Cue, f32)> = { let mut l = self.sounds.borrow_mut(); let mut d = Vec::new(); l.retain(|e| if now >= e.0 { d.push((e.1, e.2)); false } else { true }); d };
        for (cue, vol) in due { cue.play(vol); }
        if !self.clock_props.is_empty() {
            let pendulum = (now < c.pendulum.get()).then(|| if (now * 4.0) as i32 % 2 == 0 { "p1" } else { "p2" });
            for p in &self.clock_props { p.show(pendulum); }
        }
        if !self.lamps.is_empty() {
            let off = (frame::lights_out() || now < c.flicker.get() && !flicker_on(now)).then_some("off");
            for p in &self.lamps { p.show(off); }
        }
        let shake = now - c.shake.get();
        if shake < 1.0 {
            let angle = if shake < 0.9 { (shake * 22.0).sin() * 4.0 * (1.0 - shake / 0.9) } else { 0.0 };
            for p in &self.portraits { if p.alive() { p.r.transform().set_localRotation(Quaternion::euler_z(angle)); } }
        }
        if !now::am_host() { return; }
        let every = options::clock_seconds();
        if !c.shut.borrow().is_empty() && now >= c.open_at.get() { self.open_doors(); }
        if every <= 0.0 { return; }
        if c.next.get() < 0.0 { c.next.set(now + every); }
        let paused = frame::meeting() || !ShipStatus::Instance().alive() || sabotage::system::<ReactorSystemType>(SystemTypes::Reactor).is_some_and(|s| s.IsActive()) || sabotage::system::<LifeSuppSystemType>(SystemTypes::LifeSupp).is_some_and(|s| s.IsActive());
        if paused { c.next.set(c.next.get() + dt); return; }
        if !c.warned.get() && now >= c.next.get() - WARN {
            c.warned.set(true);
            net::tell(SUB_CLOCK, |w| w.Write_Byte(0));
            self.strike(0);
        }
        if now >= c.next.get() {
            c.warned.set(false);
            c.next.set(now + every);
            net::tell(SUB_CLOCK, |w| w.Write_Byte(1));
            self.strike(1);
            self.shut_doors();
        }
    }
    fn strike(&self, phase: u8) {
        let (c, now) = (&self.clock, engine::time());
        let mut sounds = self.sounds.borrow_mut();
        if phase == 0 {
            c.pendulum.set(now + WARN + 0.5);
            for k in 0..5 { sounds.push((now + k as f32, &CLOCK, 0.55)); }
            info!("[Halloween/Villa] clock: warning");
            return;
        }
        c.strikes.set(c.strikes.get() + 1);
        c.flicker.set(now + 3.0);
        c.pendulum.set(now + 3.0);
        sounds.push((now, &BOOM, 0.45));
        for k in 0..3 { sounds.push((now + k as f32 * 1.15, &CHIME, 0.9)); }
        drop(sounds);
        let mut looks = String::from("-");
        match S.last_body.get().filter(|_| options::PORTRAIT_HINT.bool() && !self.portraits.is_empty()) {
            Some(body) => {
                looks.clear();
                for p in &self.portraits {
                    let dir = if body.x < p.at.x - 0.3 { Some("l") } else if body.x > p.at.x + 0.3 { Some("r") } else { None };
                    p.show(dir);
                    looks.push_str(dir.unwrap_or("o"));
                }
                c.shake.set(now);
            }
            None => for p in &self.portraits { p.show(None); },
        }
        info!("[Halloween/Villa] clock: strike #{}, portraits {looks}", c.strikes.get());
    }
    fn shut_doors(&self) {
        let secs = options::CLOCK_DOORS.num();
        if secs <= 0.0 { return; }
        let Some(ship) = ShipStatus::Instance().live() else { return };
        let mut shut = Vec::new();
        for d in ship.AllDoors().iter().filter(|d| d.alive()) {
            let Some(door) = d.cast::<PlainDoor>().some() else { continue };
            if !door.Open() { continue; }
            set_door(door, false, secs);
            shut.push(Gc::new(door));
        }
        doors_dirty();
        self.clock.open_at.set(engine::time() + secs);
        info!("[Halloween/Villa] clock: {} door(s) shut for {secs:.0} s", shut.len());
        *self.clock.shut.borrow_mut() = shut;
    }
    fn open_doors(&self) {
        let shut = self.clock.shut.take();
        let mut n = 0;
        for d in &shut { if d.alive() && !d.Open() { set_door(d.get(), true, 0.0); n += 1; } }
        doors_dirty();
        info!("[Halloween/Villa] clock: {n} door(s) reopened");
    }

    // ------------------------------------------------------------------------------------------ stairs

    /// Walking over the edge of a flight takes one to the other floor.
    fn stairs_tick(&self, now: f32) {
        if self.stairs.is_empty() { return; }
        let Some(me) = frame::me() else { return };
        let p = me.who;
        if frame::meeting() || self.pass.get().is_some() || p.inVent() || p.walkingToVent() || Minigame::Instance().alive() { self.stair_prev.set(None); return; }
        let pos = me.at;
        let prev = self.stair_prev.replace(Some(pos));
        let Some(prev) = prev else { return };
        if now < self.stair_wait.get() { return; }
        let across = |x: f32, a: (f32, f32), b: (f32, f32)| b.0 + (b.1 - b.0) * ((x - a.0) / (a.1 - a.0)).clamp(0.0, 1.0);
        for s in self.stairs {
            let (dest, dir) = if pos.x >= s.x.0 - 0.1 && pos.x <= s.x.1 + 0.1 && prev.y < s.down_trigger && pos.y >= s.down_trigger && pos.y < s.down_trigger + 1.5 {
                (v2(across(pos.x, s.x, s.top), s.up_arrive), "up")
            } else if pos.x >= s.top.0 - 0.1 && pos.x <= s.top.1 + 0.1 && prev.y > s.up_trigger && pos.y <= s.up_trigger && pos.y > s.up_trigger - 1.5 {
                (v2(across(pos.x, s.top, s.x), s.down_arrive), "down")
            } else { continue };
            snap_to(p, dest);
            if let Some(cam) = now::hud().and_then(|h| h.PlayerCam().live()) { cam.SnapToTarget(); }
            self.stair_prev.set(Some(dest));
            self.stair_wait.set(now + 0.35);
            CREAK.play(0.35);
            info!("[Halloween/Villa] stairs {} {dir}: now at {:.2}/{:.2}", s.key, dest.x, dest.y);
            return;
        }
    }
}

fn set_door(door: PlainDoor, open: bool, closed: f32) {
    match (door.cast::<AutoOpenDoor>().some(), sabotage::system::<AutoDoorsSystemType>(SystemTypes::Doors)) {
        (Some(auto), Some(system)) => {
            let cooldown = auto.CooldownTimer();
            system.SetDoor(auto, open);
            if !open { auto.set_CooldownTimer(cooldown); auto.set_ClosedTimer(auto.ClosedTimer().max(closed + 1.0)); }
        }
        _ => door.SetDoorway(open),
    }
}
fn doors_dirty() { if let Some(s) = sabotage::system::<DoorsSystemType>(SystemTypes::Doors) { s.set_IsDirty(true); } }

// ---------------------------------------------------------------------------------------------- what the buttons and messages do

fn enter(i: usize, dir: u8) {
    let Some(w) = world() else { return };
    if w.pass.get().is_some() || engine::time() < w.secret_wait.get() { return; }
    let (Some(p), Some(me)) = (w.passages.get(i), now::me().filter(|m| alive_player(*m))) else { return };
    let to = if dir == 0 { p.secret.exit } else { p.secret.entry };
    me.set_moveable(false);
    w.pass.set(Some((engine::time(), to, false)));
    net::tell(SUB_SECRET, |m| { m.Write_Byte(me.PlayerId()); m.Write_Byte(i as u8); m.Write_Byte(dir) });
    w.play_passage(i);
    info!("[Halloween/Villa] secret {}: {}", p.secret.key, if dir == 0 { "entry -> exit" } else { "exit -> entry" });
}
fn candle_pressed(i: usize) {
    let Some(w) = world() else { return };
    let (Some(c), Some(me)) = (w.candles.get(i), now::me().filter(|m| alive_player(*m))) else { return };
    let now = engine::time();
    if now >= c.until.get() { w.set_candle(i, true, true); }
    else if impostor(me) && options::blow_seconds() >= 0.0 && now >= w.blow_wait.get() {
        w.set_candle(i, false, true);
        w.blow_wait.set(now + options::blow_seconds());
    }
}
fn secret_used(_: u8, r: MessageReader, _: PlayerControl) {
    let (player, i, _dir) = (r.ReadByte(), r.ReadByte() as usize, r.ReadByte());
    let Some(w) = world() else { return };
    let Some(p) = w.passages.get(i) else { return };
    w.play_passage(i);
    info!("[Halloween/Villa] secret {} used by player {player}", p.secret.key);
}
fn clock_told(_: u8, r: MessageReader, from: PlayerControl) {
    let phase = r.ReadByte();
    let Some(w) = world() else { return };
    if net::require_host(from, "Hollowmere.Clock") { w.strike(phase); }
}
fn candle_told(_: u8, r: MessageReader, from: PlayerControl) {
    let (i, on) = (r.ReadByte() as usize, r.ReadBoolean());
    let Some(w) = world() else { return };
    if !on && !impostor(from) { warning!("[Halloween/Villa] candle blow-out from non-impostor ignored"); return; }
    w.set_candle(i, on, false);
}

patch! { MEETING = PlayerControl::M_StartMeeting, (this: PlayerControl, target: NetworkedPlayerInfo); while { FEATURE.live() } prefix {
    if let Some(t) = target.live() {
        let id = t.PlayerId();
        let body = UObject::find_all::<DeadBody>(false).iter().find(|b| b.alive() && b.ParentId() == id).map(|b| b.TruePosition());
        if let Some(b) = body { S.last_body.set(Some(b)); info!("[Halloween/Villa] last body at {:.1}/{:.1}", b.x, b.y); }
    }
    Run
} }
