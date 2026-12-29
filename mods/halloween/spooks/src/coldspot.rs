//! Cold spots of the ghosts (C# `ColdSpot`): a frosty swirl a ghost leaves; whoever walks through breathes clouds for a moment.
use crate::art::{picture, rgb, rgba};
use crate::button::{Button, Spec};
use crate::art;
use crate::shared::*;
use hw_base::options::cold_spot as o;
use hw_base::MECHANICS;
use season::canvas::Canvas;
use season::dice::Seeded;
use season::{hud, slots};
use tor::CustomButton_ButtonPositions as Grid;

const PLACE: u8 = 10;
const COOLDOWN: f32 = 20.0;
const FORM: f32 = 2.0;
const LIFE: f32 = 16.0;
const RADIUS: f32 = 0.55;
const MIN_LIVING: f32 = 1.5;
const MIN_BODY: f32 = 3.0;
const BREATH: f32 = 4.0;
const SLOW_TIME: f32 = 2.5;
const SLOW: f32 = 0.8;
const SIZE: f32 = 1.5;

struct Spot { owner: u8, slot: u8, at: Vector2, born: f32, root: Held<GameObject>, sprite: Held<SpriteRenderer>, chilled: Vec<u8> }
struct Breath { player: u8, until: f32, next: f32 }
struct Puff { root: Held<GameObject>, sprite: Held<SpriteRenderer>, born: f32, from: Vector3, way: f32 }
struct State {
    spots: RefCell<Vec<Spot>>, breaths: RefCell<Vec<Breath>>, puffs: RefCell<Vec<Puff>>, placed: Cell<usize>, next_slot: Cell<u8>,
    chills: Cell<u32>, slow_until: Cell<f32>, frost_until: Cell<f32>, frost: Held<SpriteRenderer>, shiver: Held<AudioClip>,
    bodies_at: Cell<f32>, bodies: RefCell<Vec<Vector2>>,
}
static S: MainCell<State> = MainCell::new(State {
    spots: RefCell::new(Vec::new()), breaths: RefCell::new(Vec::new()), puffs: RefCell::new(Vec::new()), placed: Cell::new(0), next_slot: Cell::new(0),
    chills: Cell::new(0), slow_until: Cell::new(-1.0), frost_until: Cell::new(-1.0), frost: Held::new(SpriteRenderer::NULL), shiver: Held::new(AudioClip::NULL),
    bodies_at: Cell::new(-1.0), bodies: RefCell::new(Vec::new()),
});

fn enabled() -> bool { o::ON.bool() }
fn per_round() -> usize { (o::PER_GHOST.sel() + 1).clamp(1, 3) as usize }
fn slows() -> bool { o::CHILL.sel() == 1 }
fn ghost(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| d.IsDead() && !d.Disconnected()) }

fn floor() -> Sprite { picture("coldspot", "spot_floor.png", || draw_spot(false)) }
fn icon() -> Sprite {
    SEASON.made("coldspot:button", || { let t = draw_spot(true).texture(); Some(season::art::cut(t, season::art::whole(t), v2(0.5, 0.5), 230.0)) })
}
fn draw_spot(is_button: bool) -> Canvas {
    let n = 256.0f32;
    let mut c = Canvas::new(256, 256);
    let (cx, cy) = (n * 0.5, n * 0.5);
    if is_button {
        c.disc(cx, cy, n * 0.49, rgb(0.10, 0.06, 0.14));
        c.ring(cx, cy, n * 0.47, n * 0.47, 6.0, rgb(1.0, 0.46, 0.09));
    } else {
        for r in (1..=10).rev() { c.disc(cx, cy, n * 0.046 * r as f32, rgba(0.62, 0.82, 1.0, 0.05)); }
    }
    let mut rng = Seeded::new(2190);
    let big = n * if is_button { 0.36 } else { 0.44 };
    let ice = rgba(0.80, 0.92, 1.0, if is_button { 1.0 } else { 0.85 });
    for arm in 0..3 {
        let from = arm as f32 * std::f32::consts::TAU / 3.0;
        let mut prev = v2(cx, cy);
        for i in 1..=26 {
            let k = i as f32 / 26.0;
            let (a, r) = (from + k * 3.4, big * k);
            let p = v2(cx + a.cos() * r, cy + a.sin() * r);
            c.line(prev.x, prev.y, p.x, p.y, (if is_button { 9.0 } else { 6.0 }) * (1.1 - k * 0.7), ice);
            prev = p;
        }
    }
    for _ in 0..if is_button { 1 } else { 7 } {
        let a = rng.unit() as f32 * std::f32::consts::TAU;
        let r = if is_button { 0.0 } else { big * (0.55 + rng.unit() as f32 * 0.4) };
        let (sx, sy) = (cx + a.cos() * r, cy + a.sin() * r);
        let len = if is_button { n * 0.2 } else { n * (0.04 + rng.unit() as f32 * 0.03) };
        for k in 0..6 {
            let b = k as f32 * std::f32::consts::PI / 3.0;
            c.line(sx, sy, sx + b.cos() * len, sy + b.sin() * len, if is_button { 7.0 } else { 3.0 }, Color::WHITE);
            if is_button {
                let (mx, my) = (sx + b.cos() * len * 0.6, sy + b.sin() * len * 0.6);
                for d in [0.7f32, -0.7] { c.line(mx, my, mx + (b + d).cos() * len * 0.3, my + (b + d).sin() * len * 0.3, 5.0, Color::WHITE); }
            }
        }
    }
    c
}
fn puff() -> Sprite {
    SEASON.made("coldspot:breath", || {
        let mut c = Canvas::new(96, 96);
        let lobes = [(36.0, 44.0, 20.0), (56.0, 50.0, 22.0), (50.0, 34.0, 18.0), (66.0, 36.0, 14.0)];
        for (x, y, r) in lobes { c.disc(x, y, r + 3.0, rgba(0.36, 0.55, 0.78, 0.9)); }
        for (x, y, r) in lobes { c.disc(x, y, r, rgba(0.90, 0.97, 1.0, 0.95)); }
        Some(c.sprite(1.0))
    })
}
fn frost() -> Sprite {
    SEASON.made("coldspot:frost", || {
        const W: i32 = 160;
        const H: i32 = 90;
        let mut noise = Seeded::new(2192);
        let px: Vec<Color> = (0..H).flat_map(|y| (0..W).map(move |x| (x, y))).map(|(x, y)| {
            let (dx, dy) = (((x as f32 + 0.5) / W as f32 * 2.0 - 1.0).abs(), ((y as f32 + 0.5) / H as f32 * 2.0 - 1.0).abs());
            let a = ((dx.max(dy) - 0.70) / 0.30 + (noise.unit() as f32 - 0.5) * 0.3).clamp(0.0, 1.0);
            rgba(0.86, 0.95, 1.0, a * a)
        }).collect();
        let t = common::ui::paint_colors(W, H, |x, y| px[(y as i32 * W + x as i32) as usize]);
        Some(season::art::cut(t, season::art::whole(t), v2(0.5, 0.5), H as f32))
    })
}
fn shiver() -> AudioClip {
    S.shiver.get().live().unwrap_or_else(|| {
        let mut noise = Seeded::new(2191);
        let mut low = 0.0f32;
        let c = hud::make_clip("coldspot_shiver", 0.9, |t, len| {
            let n = noise.unit() as f32 * 2.0 - 1.0;
            low += (n - low) * 0.08;
            let env = (std::f32::consts::PI * (t / len).clamp(0.0, 1.0)).sin();
            let ring = (std::f32::consts::TAU * 1760.0 * t).sin() * (-t * 5.0).exp() * 0.12;
            (low * 1.6 + ring) * env * 0.8
        });
        S.shiver.set(c);
        c
    })
}

fn refresh_bodies() {
    if engine::time() - S.bodies_at.get() < 0.4 { return; }
    S.bodies_at.set(engine::time());
    *S.bodies.borrow_mut() = crate::bodies().into_iter().map(|b| b.1).collect();
}
/// Why no spot may be laid here.
fn blocked(at: Vector2) -> Option<&'static str> {
    if crate::omens::in_meeting() { return Some("meeting"); }
    if S.placed.get() >= per_round() { return Some("no spots left this round"); }
    if now::players().into_iter().any(|p| common::net::alive(p) && (p.GetTruePosition() - at).sqr_magnitude() < MIN_LIVING * MIN_LIVING) { return Some("a living player is too close"); }
    refresh_bodies();
    if S.bodies.borrow().iter().any(|b| (*b - at).sqr_magnitude() < MIN_BODY * MIN_BODY) { return Some("a body is too close"); }
    None
}
fn world_sprite(name: &str, s: Sprite) -> (GameObject, SpriteRenderer) {
    let go = GameObject::named(name);
    go.set_layer(11);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    (go, r)
}
fn destroy(o: &Held<GameObject>) { if let Some(g) = o.get().live() { UObject::Destroy(g); } }
fn apply_place(owner: u8, slot: u8, at: Vector2) {
    if S.spots.borrow().iter().any(|s| s.owner == owner && s.slot == slot) { return; }
    let (go, r) = world_sprite(&format!("ColdSpot_{owner}_{slot}"), floor());
    go.transform().set_position(v3(at.x, at.y, (at.y + 0.6) / 1000.0 + 0.001));
    go.transform().set_localScale(Vector3::ONE * 0.1);
    S.spots.borrow_mut().push(Spot { owner, slot, at, born: engine::time(), root: Held::new(go), sprite: Held::new(r), chilled: Vec::new() });
    SEASON.info(format!("[Halloween/ColdSpot] spot {owner}/{slot} at {:.2},{:.2} ({} on the map)", at.x, at.y, S.spots.borrow().len()));
}
/// True: laid.
fn place_mine() -> bool {
    let Some(me) = now::me() else { return false };
    if !enabled() || !ghost(me) { return false; }
    let at = me.GetTruePosition();
    if let Some(why) = blocked(at) { SEASON.info(format!("[Halloween/ColdSpot] not here: {why}")); return false; }
    S.placed.set(S.placed.get() + 1);
    let slot = (S.next_slot.get() + 1) % 250;
    S.next_slot.set(slot);
    let owner = me.PlayerId();
    apply_place(owner, slot, at);
    MECHANICS.send(PLACE, |w| { w.Write_Byte(owner); w.Write_Byte(slot); w.Write_Single(at.x); w.Write_Single(at.y); });
    true
}
fn chill(owner: u8, slot: u8, at: Vector2, p: PlayerControl) {
    let id = p.PlayerId();
    let t = engine::time();
    {
        let mut l = S.breaths.borrow_mut();
        l.retain(|b| b.player != id);
        l.push(Breath { player: id, until: t + BREATH, next: t });
    }
    S.chills.set(S.chills.get() + 1);
    SEASON.info(format!("[Halloween/ColdSpot] chilled: {} in spot {owner}/{slot} at {:.2},{:.2}", common::people::name(p), at.x, at.y));
    if now::me().is_some_and(|m| m.same(p)) {
        S.frost_until.set(t + 1.6);
        if slows() { S.slow_until.set(t + SLOW_TIME); }
        hud::play(shiver(), 0.75, 0.0);
    }
}
fn tick_frost() {
    let t = engine::time();
    if t >= S.frost_until.get() { if let Some(r) = S.frost.get().live() { r.set_enabled(false); } return; }
    let r = S.frost.get().live().unwrap_or_else(|| { let r = hud::picture("ColdSpotFrost", frost(), 154); S.frost.set(r); r });
    hud::cover(r, -47.0);
    let left = S.frost_until.get() - t;
    r.set_color(Color::WHITE.alpha(0.8 * (left / 0.6).clamp(0.0, 1.0) * ((1.6 - left) / 0.15).clamp(0.0, 1.0)));
    r.set_enabled(true);
}
fn busy() -> bool { !S.spots.borrow().is_empty() || !S.breaths.borrow().is_empty() || !S.puffs.borrow().is_empty() || S.frost_until.get() > 0.0 }
every_frame! { TICK; while { busy() } { tick() } }
fn tick() {
    if crate::omens::in_meeting() || !season::place::in_round() { return reset(); }
    tick_frost();
    if engine::time() >= S.frost_until.get() { S.frost_until.set(-1.0); }
    let t = engine::time();
    let mut spots = S.spots.take();
    spots.retain_mut(|s| {
        let age = t - s.born;
        let (Some(go), Some(r)) = (s.root.get().live(), s.sprite.get().live()) else { return false };
        if age >= LIFE { UObject::Destroy(go); return false; }
        let grow = (age / FORM).clamp(0.0, 1.0);
        let melt = ((LIFE - age) / 2.5).clamp(0.0, 1.0);
        go.transform().set_localScale(Vector3::ONE * (SIZE * art::lerp(0.15, 1.0, grow * grow * (3.0 - 2.0 * grow))));
        go.transform().set_localEulerAngles(v3(0.0, 0.0, age * 9.0));
        r.set_color(Color::WHITE.alpha(0.7 * grow * melt));
        if age < FORM { return true; }
        for p in now::players() {
            if !common::net::alive(p) || p.inVent() || s.chilled.contains(&p.PlayerId()) { continue; }
            if (p.GetTruePosition() - s.at).sqr_magnitude() > RADIUS * RADIUS { continue; }
            s.chilled.push(p.PlayerId());
            chill(s.owner, s.slot, s.at, p);
        }
        true
    });
    S.spots.borrow_mut().extend(spots);
    let mut breaths = S.breaths.take();
    breaths.retain_mut(|b| {
        let Some(p) = now::player(b.player).filter(|p| common::net::alive(*p)) else { return false };
        if t >= b.until { return false; }
        if t >= b.next {
            b.next = t + 0.38;
            if p.Visible() && !p.inVent() { spawn_puff(p); }
        }
        true
    });
    S.breaths.borrow_mut().extend(breaths);
    S.puffs.borrow_mut().retain(|f| {
        let k = (engine::time() - f.born) / 1.1;
        let (Some(go), Some(r)) = (f.root.get().live(), f.sprite.get().live()) else { return false };
        if k >= 1.0 { UObject::Destroy(go); return false; }
        go.transform().set_position(f.from + v3(f.way * 0.22 * k, 0.28 * k, 0.0));
        go.transform().set_localScale(Vector3::ONE * art::lerp(0.5, 1.15, k));
        r.set_color(Color::WHITE.alpha(0.95 * (1.0 - k * k) * (k * 6.0).clamp(0.0, 1.0)));
        true
    });
}
fn spawn_puff(p: PlayerControl) {
    let way = if p.cosmetics().live().is_some_and(|c| c.FlipX()) { -1.0 } else { 1.0 };
    let from = p.transform().position() + v3(way * 0.24, 0.18, -0.01);
    let (go, r) = world_sprite("ColdBreath", puff());
    go.transform().set_position(from);
    go.transform().set_localScale(Vector3::ONE * 0.5);
    S.puffs.borrow_mut().push(Puff { root: Held::new(go), sprite: Held::new(r), born: engine::time(), from, way });
}
fn reset() {
    for s in S.spots.take() { destroy(&s.root); }
    for f in S.puffs.take() { destroy(&f.root); }
    S.breaths.borrow_mut().clear();
    S.slow_until.set(-1.0);
    S.frost_until.set(-1.0);
    if let Some(r) = S.frost.get().live() { r.set_enabled(false); }
}
fn new_round() { reset(); S.placed.set(0); }

pub(crate) fn start() {
    MECHANICS.on(PLACE, |_, r, from| {
        let (owner, slot) = (r.ReadByte(), r.ReadByte());
        let at = v2(r.ReadSingle(), r.ReadSingle());
        if !at.x.is_finite() || !at.y.is_finite() || !enabled() { return; }
        if !from.alive() || from.PlayerId() != owner || !ghost(from) {
            SEASON.warn(format!("[Halloween/ColdSpot] spot of {owner} ignored."));
            return;
        }
        apply_place(owner, slot, at);
    });
    BUTTON.open();
}

static BUTTON: Button = Button::new(Spec {
    click: || { if place_mine() { BUTTON.restart(); } },
    shown: || enabled() && now::me().is_some_and(ghost),
    usable: || now::me().is_some_and(|m| blocked(m.GetTruePosition()).is_none()),
    meeting: || { BUTTON.with(|b| b.set_Timer(5.0)); },
    icon, at: Grid::lowerRowCenter, key: KeyCode::G, text: || "CHILL",
    cooldown: || COOLDOWN, first: || 5.0,
});
patch! { USES = HudManager::M_Update, (this: HudManager); while { o::ON.bool() } postfix {
    BUTTON.label(&format!("CHILL ({})", per_round().saturating_sub(S.placed.get())));
    BUTTON.with(slots::place);
} }
patch! { SLOWED = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { S.slow_until.get() > 0.0 } postfix {
    if engine::time() >= S.slow_until.get() { S.slow_until.set(-1.0); return; }
    if this.myPlayer().live().is_some_and(|p| now::me().is_some_and(|m| m.same(p))) {
        if let Some(body) = this.body().live() { body.set_velocity(body.velocity() * SLOW); }
    }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix { new_round() } }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { new_round() } }

il2::on_test! {
    // hcold: state | hcold place (as the button) | hcold at <x> <y>
    "hcold" => |a| {
        match a.first() {
            Some(x) if *x == "place" => { place_mine(); }
            Some(x) if *x == "at" => {
                let n = |i: usize| a.get(i).and_then(|x| x.parse::<f32>().ok());
                if let (Some(x), Some(y)) = (n(1), n(2)) { let slot = (S.next_slot.get() + 1) % 250; S.next_slot.set(slot); apply_place(99, slot, v2(x, y)); }
            }
            _ => {}
        }
        format!("on {} spots {} placed {} chills {} puffs {} slow {:.1}", enabled(), S.spots.borrow().len(), S.placed.get(), S.chills.get(), S.puffs.borrow().len(), (S.slow_until.get() - engine::time()).max(0.0))
    };
}
