//! What lives on Ravenhollow besides the pentagram (C# GraveyardWorld): banks of fog, the death knell while the reactor burns, the miasma
//! while the air is bad, lamps that go out with the lights, a raven or an owl now and then. Everything is local and hangs only on what the
//! game shares anyway.
use crate::{map, ritual, sound};
use atlas_base::map::Def;
use atlas_base::prelude::*;
use atlas_base::{blocks, props, sabotage};
use std::rc::Rc;

const KNELL_EVERY: f32 = 2.8;
const BANKS: usize = 22;
const FOG_PAD: f32 = 8.0;

struct Bank { r: Gc<SpriteRenderer>, pos: Cell<Vector2>, vel: Vector2, alpha: f32, phase: f32 }
struct Lamp { r: Gc<SpriteRenderer>, orig: Gc<Sprite>, off: Gc<Sprite> }
struct World {
    banks: Vec<Bank>, lamps: Vec<Lamp>, lamps_off: Cell<bool>, miasma: Cell<f32>, pulse: Cell<f32>, next_knell: Cell<f32>, next_ambient: Cell<f32>,
    ritual: ritual::Ritual,
}
static S: MainCell<RefCell<Option<Rc<World>>>> = MainCell::new(RefCell::new(None));
fn world() -> Option<Rc<World>> { S.borrow().clone() }
pub fn with_ritual(f: impl FnOnce(&ritual::Ritual)) { if let Some(w) = world() { f(&w.ritual) } }

static FEATURE: place::Feature = place::Feature::new("ravenhollow", |d| d.key == map::KEY, built, gone).sees(sight);
pub fn start() { place::add(&FEATURE); }

fn fog_alpha() -> f32 { [0.34, 0.52, 0.0][(hw_base::options::ravenhollow::FOG.sel().max(0) as usize).min(2)] }
fn miasma_factor() -> f32 { [0.75, 0.6, 0.9, 1.0][(hw_base::options::ravenhollow::MIASMA.sel().max(0) as usize).min(3)] }
fn knell_dims() -> bool { hw_base::options::ravenhollow::KNELL.bool() }

fn built() {
    let d = place::map();
    let banks = make_fog(&d);
    let mut lamps = Vec::new();
    for kind in ["laternenpfahl", "kandelaber"] { collect(&d, kind, &mut lamps); }
    let ritual = ritual::Ritual::build();
    info!("[Halloween/Graveyard] world ready: fog banks {} (alpha {:.2}), lamps {}, miasma vision {:.0}%, knell dims {}", banks.len(), fog_alpha(), lamps.len(), miasma_factor() * 100.0, knell_dims());
    let w = World { banks, lamps, lamps_off: Cell::new(false), miasma: Cell::new(0.0), pulse: Cell::new(0.0), next_knell: Cell::new(0.0), next_ambient: Cell::new(engine::time() + Random::Range(8.0, 20.0)), ritual };
    w.fog_tick(0.0);
    *S.borrow_mut() = Some(Rc::new(w));
}
fn gone() {
    let Some(w) = S.borrow_mut().take() else { return };
    w.ritual.destroy();
    for b in &w.banks { if b.r.alive() { UObject::Destroy(b.r.gameObject()); } }
}

fn collect(d: &Def, kind: &str, into: &mut Vec<Lamp>) {
    for (i, r, _) in props::of_kind(kind) {
        let Some(p) = d.props.get(i) else { continue };
        let key = format!("Prop/{}/{:.3}/{:.3}/off", p.kind, p.at.x, p.at.y);
        let off = blocks::picture(d, &key, 1.0);
        if !off.alive() { warning!("[Halloween/Graveyard] no 'off' sprite for {key}"); }
        into.push(Lamp { r: Gc::new(r), orig: Gc::new(r.sprite()), off: Gc::new(off) });
    }
}

// ---------------------------------------------------------------------------------------------- fog

static FOG: MainCell<Held<Sprite>> = MainCell::new(Held::new(Sprite::NULL));
fn fog_sprite() -> Sprite {
    if let Some(s) = FOG.get().live() { return s; }
    const N: i32 = 128;
    let t = common::ui::paint_colors(N, N, |x, y| {
        let (col, row) = (x.floor(), (N as f32 - y).floor());
        let (u, v) = ((col + 0.5) / N as f32 * 2.0 - 1.0, (row + 0.5) / N as f32 * 2.0 - 1.0);
        let r = (u * u + v * v * 1.6).sqrt();
        let n = sound::perlin(col * 0.05 + 3.1, row * 0.05 + 7.7) * 0.6 + sound::perlin(col * 0.12, row * 0.12 + 2.0) * 0.4;
        let a = (1.0 - r).clamp(0.0, 1.0) * (0.35 + n).clamp(0.0, 1.0);
        Color::WHITE.alpha(a * a * (3.0 - 2.0 * a))
    });
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single(t, Rect::new(0.0, 0.0, N as f32, N as f32), v2(0.5, 0.5), N as f32);
    game::keep(s);
    FOG.set(s);
    s
}
/// The same banks on every client: the seed hangs on the key of the map, not on a hash of the process.
fn make_fog(d: &Def) -> Vec<Bank> {
    if fog_alpha() <= 0.0 { return Vec::new(); }
    let sprite = fog_sprite();
    let mut seed = 2166136261u32 as i32;
    for ch in d.key.encode_utf16() { seed = (seed ^ ch as i32).wrapping_mul(16777619); }
    let mut rnd = season::dice::Seeded::new(seed ^ 0x5eed);
    let (w, h) = (d.max.x - d.min.x, d.max.y - d.min.y);
    (0..BANKS).map(|i| {
        let go = place::child(place::world(), &format!("Ravenhollow_Fog_{i}"), 0);
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(sprite);
        r.set_sortingOrder(400);
        let mut unit = || rnd.unit() as f32;
        let pos = v2(d.min.x + unit() * w, d.min.y + unit() * h);
        let vel = v2(0.18 + unit() * 0.16, (unit() - 0.5) * 0.06);
        let (size, alpha, phase) = (6.0 + unit() * 6.0, 0.6 + unit() * 0.4, unit() * 6.28);
        go.transform().set_localScale(v3(size * 1.6, size, 1.0));
        Bank { r: Gc::new(r), pos: Cell::new(pos), vel, alpha, phase }
    }).collect()
}

impl World {
    fn fog_tick(&self, dt: f32) {
        if self.banks.is_empty() { return; }
        let d = place::map();
        let (base, t, miasma) = (fog_alpha(), engine::time(), self.miasma.get());
        let mix = |a: f32, b: f32| a + (b - a) * miasma;
        let (red, green, blue) = (mix(0.78, 0.55), mix(0.84, 0.86), mix(0.88, 0.32));
        for b in &self.banks {
            if !b.r.alive() { continue; }
            let mut p = b.pos.get() + b.vel * dt * mix(1.0, 0.4);
            if p.x > d.max.x + FOG_PAD { p.x = d.min.x - FOG_PAD; }
            if p.y > d.max.y + FOG_PAD { p.y = d.min.y - FOG_PAD; }
            if p.y < d.min.y - FOG_PAD { p.y = d.max.y + FOG_PAD; }
            b.pos.set(p);
            let breathe = 0.75 + 0.25 * (t * 0.21 + b.phase).sin();
            b.r.transform().set_position(v3(p.x, p.y, -3.0));
            b.r.set_color(Color::new(red, green, blue, (base * b.alpha * breathe * mix(1.0, 2.2)).clamp(0.0, 1.0)));
        }
    }
    fn tick(&self, dt: f32) {
        let now = engine::time();
        self.ritual.tick(dt);
        let meeting = MeetingHud::Instance().alive();
        let (mut reactor, mut oxygen, mut lights) = (false, false, false);
        if !meeting {
            reactor = sabotage::system::<ReactorSystemType>(SystemTypes::Reactor).is_some_and(|s| s.IsActive());
            oxygen = sabotage::system::<LifeSuppSystemType>(SystemTypes::LifeSupp).is_some_and(|s| s.IsActive());
            lights = sabotage::system::<SwitchSystem>(SystemTypes::Electrical).is_some_and(|s| s.ActualSwitches() != s.ExpectedSwitches());
        }

        // the death knell
        if reactor {
            if now >= self.next_knell.get() {
                self.next_knell.set(now + KNELL_EVERY);
                self.pulse.set(1.0);
                sound::knell(0.75);
                info!("[Halloween/Graveyard] the knell tolls");
            }
        } else {
            self.next_knell.set(0.0);
        }
        self.pulse.set((self.pulse.get() - dt / 0.7).max(0.0));

        // miasma
        let want = if oxygen { 1.0 } else { 0.0 };
        let m = self.miasma.get();
        self.miasma.set(m + (want - m).clamp(-dt * 0.5, dt * 0.5));
        self.fog_tick(dt);

        // lamps
        if lights != self.lamps_off.get() {
            self.lamps_off.set(lights);
            for l in &self.lamps {
                if !l.r.alive() { continue; }
                l.r.set_sprite(if lights && l.off.get().alive() { l.off.get() } else { l.orig.get() });
            }
            if lights { sound::WHOOSH.play(0.35); }
            info!("[Halloween/Graveyard] lamps {}", if lights { "out" } else { "on again" });
        }

        // a raven, an owl
        if now >= self.next_ambient.get() {
            self.next_ambient.set(now + Random::Range(22.0, 48.0));
            if !MeetingHud::Instance().alive() {
                if Random::value() < 0.65 { sound::caw(0.22); } else { sound::OWL.play(0.18); }
            }
        }
    }
}

fn sight(_: Vector2) -> f32 {
    let Some(w) = world() else { return 1.0 };
    let mut f = 1.0;
    let miasma = w.miasma.get();
    if miasma > 0.0 { f *= 1.0 + (miasma_factor() - 1.0) * miasma; }
    let pulse = w.pulse.get();
    if pulse > 0.0 && knell_dims() { f *= 1.0 - 0.3 * (pulse * pulse * (3.0 - 2.0 * pulse)); }
    f
}

every_frame! { TICK; while { FEATURE.live() } {
    if let Some(w) = world() { w.tick(engine::delta_time()); }
} }

il2::on_test! {
    // gysabo reactor|oxygen|lights|off: as the host pressed it, without the overview
    "gysabo" => |a| {
        let send = |which, amount| sabotage::update(which, amount);
        match a.first() {
            // 128 starts the crisis itself: the sabotage system would still be on cooldown after the last one
            Some(&"reactor") => send(SystemTypes::Reactor, 128),
            Some(&"oxygen") => send(SystemTypes::LifeSupp, 128),
            Some(&"lights") => send(SystemTypes::Sabotage, SystemTypes::Electrical.0 as u8),
            _ => {
                send(SystemTypes::Reactor, 16);
                send(SystemTypes::LifeSupp, 16);
                if let Some(s) = sabotage::system::<SwitchSystem>(SystemTypes::Electrical) {
                    let wrong = s.ActualSwitches() ^ s.ExpectedSwitches();
                    for i in (0..5).filter(|i| wrong & (1 << i) != 0) { send(SystemTypes::Electrical, i); }
                }
            }
        }
        format!("{:?}", a.first())
    };
    // gyworld: what the cemetery does right now
    "gyworld" => |_| {
        let Some(w) = world() else { return "not on Ravenhollow".into() };
        format!("banks {} lamps {} off {} miasma {:.2} pulse {:.2} sight {:.2}", w.banks.len(), w.lamps.len(), w.lamps_off.get(), w.miasma.get(), w.pulse.get(), sight(Vector2::ZERO))
    };
}
