//! Harmless spook moments on the map and the midnight moment (C# `Spooks`). The host picks the places, everybody plays them from the seed.
use crate::art::{self, picture, rgb, rgba};
use crate::omens::{self as om, rules};
use crate::shared::*;
use season::canvas::Canvas;
use season::dice::Seeded;
use season::{hud, spots};

const GHOST: u8 = 0;
const BATS: u8 = 1;
const SPIDER: u8 = 2;
const PUMPKIN: u8 = 3;
const KINDS: [&str; 4] = ["Ghost", "Bats", "Spider", "Pumpkin"];
#[derive(Clone, Copy)]
pub(crate) struct Spot { pub at: Vector2, pub kind: u8, pub param: u8 }

const DIRS: [Vector2; 8] = [v2(1.0, 0.0), v2(0.71, 0.71), v2(0.0, 1.0), v2(-0.71, 0.71), v2(-1.0, 0.0), v2(-0.71, -0.71), v2(0.0, -1.0), v2(0.71, -0.71)];

il2::icall! { fn ray(scene: *const i32, from: *const Vector2, way: *const Vector2, len: f32, filter: *const ContactFilter2D, hit: *mut RaycastHit2D) = "UnityEngine.PhysicsScene2D::Raycast_Internal_Injected" }
/// Distance to the nearest solid thing that way, `f32::MAX` when nothing is.
pub(crate) fn hit(from: Vector2, way: Vector2, len: f32) -> f32 {
    let filter = ContactFilter2D { useTriggers: false, useLayerMask: true, useDepth: false, useOutsideDepth: false, useNormalAngle: false, useOutsideNormalAngle: false, layerMask: LayerMask { m_Mask: spots::mask() }, minDepth: 0.0, maxDepth: 0.0, minNormalAngle: 0.0, maxNormalAngle: 0.0 };
    let mut out = RaycastHit2D { m_Centroid: Vector2::ZERO, m_Point: Vector2::ZERO, m_Normal: Vector2::ZERO, m_Distance: 0.0, m_Fraction: 0.0, m_Collider: 0 };
    ray(&0, &from, &way, len, &filter, &mut out);
    if out.m_Collider != 0 && out.m_Distance > 0.01 { out.m_Distance } else { f32::MAX }
}

fn shuffled(n: usize) -> Vec<usize> {
    let mut l: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() { l.swap(i, Random::Range_Int32_Int32(0, i as i32 + 1) as usize); }
    l
}
/// Host: up to 24 places, at most 6 of a kind.
fn pick_spots() -> Vec<Spot> {
    let mut list: Vec<Spot> = Vec::new();
    if !ShipStatus::Instance().alive() { return list; }
    let reach = spots::reachable(&SEASON);
    let mut per = [0usize; 4];
    let spread = |list: &[Spot], at: Vector2, kind: u8| list.iter().all(|s| (s.at - at).sqr_magnitude() >= if s.kind == kind { 16.0 } else { 2.25 });
    for i in shuffled(reach.len()) {
        if list.len() >= 24 { break; }
        let p = reach[i].0;
        let mut kinds = [0u8, 1, 2, 3];
        kinds.sort_by_key(|k| per[*k as usize]);
        for k in kinds {
            if per[k as usize] >= 6 { continue; }
            let spot = match k {
                GHOST => 'g: {
                    let up = hit(p, v2(0.0, 1.0), 3.0);
                    if !(0.8..=3.0).contains(&up) { break 'g None; }
                    let at = p + v2(0.0, up - 0.55);
                    if hit(at, v2(1.0, 0.0), 1.6) < 1.6 || hit(at, v2(-1.0, 0.0), 1.6) < 1.6 { break 'g None; }
                    Some(Spot { at, kind: k, param: Random::Range_Int32_Int32(0, 2) as u8 })
                }
                SPIDER => {
                    let up = hit(p, v2(0.0, 1.0), 3.5);
                    (1.1..=3.5).contains(&up).then(|| Spot { at: p, kind: k, param: ((up - 0.15) * 10.0).round_ties_even().clamp(5.0, 34.0) as u8 })
                }
                PUMPKIN => {
                    let (l, r) = (hit(p, v2(-1.0, 0.0), 1.1), hit(p, v2(1.0, 0.0), 1.1));
                    let (d, u) = (hit(p, v2(0.0, -1.0), 1.1), hit(p, v2(0.0, 1.0), 1.1));
                    (l.min(r) <= 1.1 && d.min(u) <= 1.1).then_some(Spot { at: p, kind: k, param: 0 })
                }
                _ => {
                    let di = Random::Range_Int32_Int32(0, 8);
                    let way = DIRS[di as usize];
                    spots::clear(p - way * 3.0, p + way * 3.0).then_some(Spot { at: p, kind: k, param: di as u8 })
                }
            };
            let Some(s) = spot.filter(|s| spread(&list, s.at, k)) else { continue };
            list.push(s);
            per[k as usize] += 1;
            break;
        }
    }
    SEASON.info(format!("[Halloween/Spooks] spots: Ghost {}, Bats {}, Spider {}, Pumpkin {} (from {} reachable points)", per[0], per[1], per[2], per[3], reach.len()));
    list
}

struct Moment { kind: u8, at: Vector2, param: u8, born: f32, life: f32, root: Held<GameObject>, parts: Vec<Held<SpriteRenderer>>, thread: Held<SpriteRenderer>, glow: Held<SpriteRenderer> }
struct State {
    spots: RefCell<Vec<Spot>>, seed: Cell<i32>, rng: RefCell<Option<Seeded>>, next: Cell<f32>, played: Cell<u32>, last: Cell<&'static str>,
    moments: RefCell<Vec<Moment>>,
    pending: Cell<bool>, midnight_at: Cell<f32>, last_day: Cell<u32>, strike: Cell<i32>,
    dark: Held<SpriteRenderer>, moon: Held<SpriteRenderer>, halo: Held<SpriteRenderer>, text: Held<TextMeshPro>,
}
static S: MainCell<State> = MainCell::new(State {
    spots: RefCell::new(Vec::new()), seed: Cell::new(0), rng: RefCell::new(None), next: Cell::new(-1.0), played: Cell::new(0), last: Cell::new(""),
    moments: RefCell::new(Vec::new()),
    pending: Cell::new(false), midnight_at: Cell::new(-1.0), last_day: Cell::new(0), strike: Cell::new(0),
    dark: Held::new(SpriteRenderer::NULL), moon: Held::new(SpriteRenderer::NULL), halo: Held::new(SpriteRenderer::NULL), text: Held::new(TextMeshPro::NULL),
});

/// Anything to do in a round.
pub(crate) fn planned() -> bool { rules().spooks || !S.spots.borrow().is_empty() || S.pending.get() || S.midnight_at.get() > 0.0 || !S.moments.borrow().is_empty() }

pub(crate) fn host_plan() {
    if !rules().spooks || !now::am_host() { return; }
    let mut list = pick_spots();
    let seed = Random::Range_Int32_Int32(1, i32::MAX);
    om::send_spooks(seed, &list);
    for p in &mut list { p.at = v2((p.at.x * 100.0).round_ties_even() / 100.0, (p.at.y * 100.0).round_ties_even() / 100.0); }
    apply_plan(seed, list);
}
pub(crate) fn apply_plan(seed: i32, list: Vec<Spot>) {
    SEASON.info(format!("[Halloween/Spooks] plan of the round: {} spots, seed {seed}", list.len()));
    S.seed.set(seed);
    *S.spots.borrow_mut() = list;
    *S.rng.borrow_mut() = None;
    S.next.set(-1.0);
}

fn ghost() -> Sprite { picture("spook", "spook_ghost.png", draw_ghost) }
fn spider() -> Sprite { picture("spook", "spook_spider.png", draw_spider) }
fn pumpkin() -> Sprite { picture("spook", "spook_pumpkin.png", draw_pumpkin) }
fn moon() -> Sprite { picture("spook", "spook_moon.png", draw_moon) }
fn bat(f: i32) -> Sprite { let i = f.rem_euclid(6); picture("spook", &format!("spook_bat_{}.png", i + 1), || draw_bat(i)) }

fn play(s: Spot) {
    let kind = s.kind.min(PUMPKIN);
    let root = GameObject::named(&format!("Spook_{}", KINDS[kind as usize]));
    root.set_layer(11);
    let part = |name: &str, sprite: Sprite| {
        let go = GameObject::named(name);
        go.set_layer(11);
        go.transform().SetParent_Transform_Boolean(root.transform(), false);
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(sprite);
        r
    };
    let mut m = Moment { kind, at: s.at, param: s.param, born: engine::time(), life: 0.0, root: Held::new(root), parts: Vec::new(), thread: Held::default(), glow: Held::default() };
    match kind {
        GHOST => { m.life = 5.5; m.parts.push(Held::new(part("ghost", ghost()))); }
        BATS => { m.life = 3.0; m.parts.extend((0..5).map(|i| Held::new(part(&format!("bat{i}"), bat(i))))); }
        SPIDER => {
            m.life = 6.5;
            let thread = part("thread", hud::pixel());
            thread.set_color(rgba(0.85, 0.85, 0.9, 0.55));
            m.thread.set(thread);
            m.parts.push(Held::new(part("spider", spider())));
        }
        _ => {
            m.life = 4.2;
            let glow = part("glow", hud::glow());
            glow.set_color(rgba(1.0, 0.55, 0.12, 0.0));
            m.glow.set(glow);
            m.parts.push(Held::new(part("pumpkin", pumpkin())));
        }
    }
    S.played.set(S.played.get() + 1);
    S.last.set(KINDS[kind as usize]);
    SEASON.info(format!("[Halloween/Spooks] moment #{}: {} at {:.1},{:.1} ({:.0} s of play)", S.played.get(), KINDS[kind as usize], s.at.x, s.at.y, om::played()));
    tick_moment(&m, 0.0);
    S.moments.borrow_mut().push(m);
}
fn fade(t: f32, life: f32, fin: f32, fout: f32) -> f32 { (t / fin).clamp(0.0, 1.0) * (1.0 - ((t - (life - fout)) / fout).clamp(0.0, 1.0)) }
fn smooth(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn put(r: SpriteRenderer, at: Vector3, size: f32) { r.transform().set_position(at); r.transform().set_localScale(Vector3::ONE * size); }
fn tick_moment(m: &Moment, t: f32) {
    let z = m.at.y / 1000.0 - 0.6;
    let Some(first) = m.parts.first().and_then(|p| p.get().live()) else { return };
    match m.kind {
        GHOST => {
            let way = if m.param == 0 { 1.0 } else { -1.0 };
            let p = m.at + v2(way * art::lerp(-1.7, 1.7, t / m.life), 0.12 * (t * 2.2).sin());
            put(first, v3(p.x, p.y, (p.y - 0.5) / 1000.0), 1.15);
            first.set_flipX(way < 0.0);
            first.set_color(rgba(0.92, 0.96, 1.0, 0.6 * fade(t, m.life, 1.2, 1.4)));
        }
        BATS => {
            let way = DIRS[m.param as usize % 8];
            let side = v2(-way.y, way.x);
            for (i, p) in m.parts.iter().enumerate() {
                let Some(r) = p.get().live() else { continue };
                let f = i as f32;
                let k = ((t - f * 0.12) / (m.life - 0.6)).clamp(0.0, 1.0);
                let p = m.at + way * art::lerp(-3.4, 3.4, k) + side * ((((i * 37) % 9) as f32 - 4.0) * 0.13 + 0.12 * (t * 9.0 + f * 1.7).sin()) + v2(0.0, 1.0) * (0.9 + 0.1 * (t * 11.0 + f).sin());
                put(r, v3(p.x, p.y, z - 0.01 * f), 0.36 + 0.04 * (i % 3) as f32);
                r.set_sprite(bat((t * 16.0) as i32 + i as i32 * 2));
                r.set_flipX(way.x < 0.0);
                r.set_color(Color::WHITE.alpha(if k > 0.0 && k < 1.0 { 1.0 } else { 0.0 }));
            }
        }
        SPIDER => {
            let (top, low) = (m.param as f32 / 10.0, 0.95);
            let drop = if t < 1.6 { smooth(t / 1.6) } else if t < m.life - 1.6 { 1.0 } else { smooth(1.0 - (t - (m.life - 1.6)) / 1.6) };
            let y = art::lerp(top, low, drop);
            let sway = if drop >= 1.0 { 0.05 * (t * 2.4).sin() } else { 0.0 };
            let anchor = m.at + v2(0.0, top);
            let sp = m.at + v2(sway, y);
            put(first, v3(sp.x, sp.y, z), 0.38);
            first.transform().set_localEulerAngles(v3(0.0, 0.0, sway * 120.0));
            first.set_color(Color::WHITE);
            let len = (top - y + 0.12).max(0.01);
            if let Some(th) = m.thread.get().live() {
                th.transform().set_position(v3((anchor.x + sp.x) / 2.0, anchor.y - len / 2.0 + 0.06, z + 0.001));
                th.transform().set_localScale(v3(0.018, len, 1.0));
            }
        }
        _ => {
            let a = fade(t, m.life, 0.4, 0.7);
            let pop = if t < 0.4 { art::lerp(0.6, 1.08, t / 0.4) } else { 1.0 + 0.03 * (t * 5.0).sin() };
            put(first, v3(m.at.x, m.at.y + 0.18, m.at.y / 1000.0 + 0.0005), 0.58 * pop);
            first.set_color(Color::WHITE.alpha(a));
            if let Some(g) = m.glow.get().live() {
                put(g, v3(m.at.x, m.at.y + 0.2, m.at.y / 1000.0 + 0.001), 1.4);
                g.set_color(rgba(1.0, 0.55, 0.12, 0.45 * a * (0.85 + 0.15 * (t * 7.0).sin())));
            }
        }
    }
}

const MIDNIGHT_LIFE: f32 = 14.5;
const FIRST_STRIKE: f32 = 1.2;
const STRIKE_GAP: f32 = 0.9;
pub(crate) fn queue_midnight() {
    S.pending.set(true);
    SEASON.info("[Halloween/Spooks] midnight: queued");
}
fn host_clock() {
    if !rules().spooks || !now::am_host() { return; }
    let t = kit::Clock::now();
    let day = t.year as u32 * 10000 + t.month as u32 * 100 + t.day as u32;
    if t.hour != 0 || t.minute != 0 || S.last_day.get() == day { return; }
    S.last_day.set(day);
    om::send_midnight();
    queue_midnight();
}
fn hud_sprite(slot: &Held<SpriteRenderer>, name: &str, s: impl FnOnce() -> Sprite, order: i32) -> SpriteRenderer {
    slot.get().live().unwrap_or_else(|| { let r = hud::picture(name, s(), order); slot.set(r); r })
}
fn tick_midnight(hide: bool) {
    let from = S.midnight_at.get();
    if from < 0.0 { return; }
    let t = engine::time() - from;
    if hide || t > MIDNIGHT_LIFE { return stop_midnight(); }
    let Some(cam) = hud::camera() else { return };
    let dark = hud_sprite(&S.dark, "MidnightDark", hud::pixel, -62);
    hud::cover(dark, -44.0);
    let d = (t / FIRST_STRIKE).clamp(0.0, 1.0) * (1.0 - ((t - (MIDNIGHT_LIFE - 1.6)) / 1.6).clamp(0.0, 1.0));
    dark.set_color(rgba(0.02, 0.01, 0.06, 0.55 * d));
    dark.set_enabled(true);
    let m = hud_sprite(&S.moon, "MidnightMoon", moon, -54);
    let halo = hud_sprite(&S.halo, "MidnightMoonGlow", hud::glow, -55);
    let k = t / MIDNIGHT_LIFE;
    let mp = cam.ViewportToWorldPoint(v3(art::lerp(-0.1, 1.1, k), 0.8 + 0.06 * (k * std::f32::consts::PI).sin(), 10.0));
    put(m, v3(mp.x, mp.y, -43.0), cam.orthographicSize() * 0.62);
    m.set_color(Color::WHITE.alpha(d));
    m.set_enabled(true);
    put(halo, v3(mp.x, mp.y, -42.9), cam.orthographicSize() * 1.25);
    halo.set_color(rgba(1.0, 0.95, 0.75, 0.35 * d));
    halo.set_enabled(true);
    let strike = if t < FIRST_STRIKE { 0 } else { (1 + ((t - FIRST_STRIKE) / STRIKE_GAP) as i32).min(12) };
    if strike != S.strike.get() {
        S.strike.set(strike);
        if !season::calm::on() { if let Some(c) = now::hud().and_then(|h| h.PlayerCam().live()) { c.ShakeScreen(0.3, if strike == 12 { 0.5 } else { 0.25 }); } }
    }
    if strike == 0 { if let Some(x) = S.text.get().live() { x.gameObject().SetActive(false); } return; }
    let text = match S.text.get().live() {
        Some(x) => x,
        None => {
            let Some(x) = hud::text("MidnightStrike") else { return };
            x.set_alignment(TextAlignmentOptions::Center);
            x.rectTransform().set_pivot(v2(0.5, 0.5));
            x.rectTransform().set_sizeDelta(v2(12.0, 4.0));
            x.set_sortingOrder(-40);
            S.text.set(x);
            x
        }
    };
    let since = t - FIRST_STRIKE - (strike - 1) as f32 * STRIKE_GAP;
    let last = strike == 12 && since > STRIKE_GAP * 0.6;
    let line = if last { format!("<color=#FFE9A8>{}</color>", say("Mitternacht", "Midnight")) } else { format!("<color=#FFE9A8>Dong</color>\n<size=45%><color=#C8B8E8>{strike} / 12</color></size>") };
    text.set_text(line);
    let at = cam.ViewportToWorldPoint(v3(0.5, 0.56, 10.0));
    let jit = if since < 0.25 { 0.03 } else { 0.0 };
    text.transform().set_position(v3(at.x + Random::Range(-jit, jit), at.y + Random::Range(-jit, jit), -41.0));
    let pop = if last { 1.1 } else { 1.0 + 0.35 * (1.0 - since / 0.3).max(0.0) };
    text.transform().set_localScale(Vector3::ONE * (0.9 * pop));
    text.set_alpha(if last { (1.0 - (t - (MIDNIGHT_LIFE - 1.2)) / 1.2).clamp(0.0, 1.0) } else { (1.2 - since / STRIKE_GAP).clamp(0.0, 1.0) });
    text.gameObject().SetActive(true);
}
fn stop_midnight() {
    S.midnight_at.set(-1.0);
    for s in [&S.dark, &S.moon, &S.halo] { if let Some(r) = s.get().live() { r.set_enabled(false); } }
    if let Some(x) = S.text.get().live() { x.gameObject().SetActive(false); }
}

fn drop_moments() {
    for m in S.moments.take() { if let Some(r) = m.root.get().live() { UObject::Destroy(r); } }
}
pub(crate) fn tick(hide: bool) {
    host_clock();
    if hide {
        drop_moments();
        tick_midnight(true);
        return;
    }
    if S.pending.get() && S.midnight_at.get() < 0.0 {
        S.pending.set(false);
        S.midnight_at.set(engine::time());
        S.strike.set(0);
        SEASON.info("[Halloween/Spooks] midnight: the clock strikes twelve");
    }
    tick_midnight(false);
    if rules().spooks && !S.spots.borrow().is_empty() && S.seed.get() != 0 {
        let due = {
            let mut rng = S.rng.borrow_mut();
            let rng = rng.get_or_insert_with(|| Seeded::new(S.seed.get()));
            if S.next.get() < 0.0 { S.next.set(60.0 + rng.unit() as f32 * 60.0); }
            (om::played() >= S.next.get()).then(|| {
                S.next.set(S.next.get() + 60.0 + rng.unit() as f32 * 60.0);
                let l = S.spots.borrow();
                l[rng.below(l.len())]
            })
        };
        if let Some(s) = due { play(s); }
    }
    let mut list = S.moments.take();
    let now_s = engine::time();
    list.retain(|m| {
        let t = now_s - m.born;
        let Some(root) = m.root.get().live() else { return false };
        if t > m.life { UObject::Destroy(root); return false; }
        tick_moment(m, t);
        true
    });
    S.moments.borrow_mut().extend(list);
}
pub(crate) fn reset() {
    drop_moments();
    S.spots.borrow_mut().clear();
    S.seed.set(0);
    *S.rng.borrow_mut() = None;
    S.next.set(-1.0);
    S.pending.set(false);
    stop_midnight();
}

fn draw_ghost() -> Canvas {
    let mut c = Canvas::new(256, 256);
    let w = rgba(0.95, 0.97, 1.0, 0.92);
    c.disc(128.0, 168.0, 62.0, w);
    c.rect(66.0, 70.0, 190.0, 168.0, w);
    for i in 0..4 { c.disc(81.0 + i as f32 * 31.3, 70.0, 16.0, w); }
    for i in 0..3 { c.erase(96.0 + i as f32 * 31.3, 56.0, 13.0); }
    c.ellipse(106.0, 172.0, 10.0, 15.0, rgb(0.1, 0.1, 0.16));
    c.ellipse(150.0, 172.0, 10.0, 15.0, rgb(0.1, 0.1, 0.16));
    c.ellipse(128.0, 136.0, 12.0, 9.0, rgba(0.1, 0.1, 0.16, 0.85));
    c
}
fn draw_bat(f: i32) -> Canvas {
    let mut c = Canvas::new(96, 96);
    art::bat(&mut c, 48.0, 42.0, 1.9, 0.5 + 0.5 * (f as f32 / 6.0 * std::f32::consts::TAU).sin(), rgb(0.08, 0.05, 0.1));
    c.disc(45.0, 58.0, 1.3, rgb(1.0, 0.5, 0.4));
    c.disc(51.0, 58.0, 1.3, rgb(1.0, 0.5, 0.4));
    c
}
fn draw_spider() -> Canvas {
    let mut c = Canvas::new(96, 96);
    let b = rgb(0.1, 0.08, 0.1);
    for s in [-1.0f32, 1.0] {
        for i in 0..4 {
            let f = i as f32;
            let y = 50.0 - f * 6.0;
            c.line(48.0, y, 48.0 + s * 22.0, y + 8.0 - f * 3.0, 3.0, b);
            c.line(48.0 + s * 22.0, y + 8.0 - f * 3.0, 48.0 + s * 32.0, y - 10.0 - f * 4.0, 2.5, b);
        }
    }
    c.ellipse(48.0, 40.0, 14.0, 17.0, b);
    c.disc(48.0, 60.0, 9.0, b);
    c.disc(44.0, 62.0, 2.2, rgb(1.0, 0.3, 0.3));
    c.disc(52.0, 62.0, 2.2, rgb(1.0, 0.3, 0.3));
    c
}
fn draw_pumpkin() -> Canvas {
    let mut c = Canvas::new(128, 128);
    c.ellipse(64.0, 54.0, 50.0, 40.0, rgb(0.93, 0.48, 0.09));
    c.ellipse(46.0, 54.0, 18.0, 38.0, rgb(0.82, 0.4, 0.05));
    c.ellipse(82.0, 54.0, 18.0, 38.0, rgb(0.82, 0.4, 0.05));
    c.ellipse(64.0, 54.0, 14.0, 39.0, rgb(1.0, 0.56, 0.14));
    c.rect(59.0, 90.0, 69.0, 106.0, rgb(0.35, 0.48, 0.15));
    let face = rgb(1.0, 0.88, 0.35);
    c.tri(38.0, 66.0, 56.0, 66.0, 47.0, 80.0, face);
    c.tri(72.0, 66.0, 90.0, 66.0, 81.0, 80.0, face);
    c.tri(58.0, 52.0, 70.0, 52.0, 64.0, 62.0, face);
    c.tri(32.0, 42.0, 96.0, 42.0, 64.0, 24.0, face);
    c.rect(48.0, 38.0, 54.0, 43.0, rgb(0.93, 0.48, 0.09));
    c.rect(74.0, 38.0, 80.0, 43.0, rgb(0.93, 0.48, 0.09));
    c.outline(rgba(0.2, 0.08, 0.02, 0.9), 2);
    c
}
fn draw_moon() -> Canvas {
    let mut c = Canvas::new(256, 256);
    c.disc(128.0, 128.0, 112.0, rgb(1.0, 0.96, 0.78));
    for (x, y, r) in [(92.0, 160.0, 22.0), (160.0, 100.0, 30.0), (150.0, 176.0, 12.0), (84.0, 92.0, 14.0)] { c.disc(x, y, r, rgb(0.9, 0.84, 0.64)); }
    c
}

il2::on_test! {
    // hspook [ghost|bats|spider|pumpkin [x y]] | hspook midnight | hspook state. With no place: the nearest spot of the plan, or next to me.
    "hspook" => |a| {
        match a.first() {
            Some(x) if *x == "midnight" => queue_midnight(),
            Some(x) => if let Some(k) = KINDS.iter().position(|n| n.eq_ignore_ascii_case(x)) {
                let me = now::me().map_or(Vector2::ZERO, |m| m.GetTruePosition());
                let planned = S.spots.borrow().iter().filter(|s| s.kind == k as u8).min_by(|a, b| (a.at - me).sqr_magnitude().total_cmp(&(b.at - me).sqr_magnitude())).copied();
                let given = a.get(1).and_then(|x| x.parse::<f32>().ok()).zip(a.get(2).and_then(|x| x.parse::<f32>().ok())).map(|(x, y)| v2(x, y));
                let spot = Spot { at: given.or(planned.map(|s| s.at)).unwrap_or(me), kind: k as u8, param: planned.map_or(if k == SPIDER as usize { 20 } else { 0 }, |s| s.param) };
                play(spot);
            },
            None => {}
        }
        let near: Vec<String> = { let l = S.spots.borrow(); (0..4u8).filter_map(|k| l.iter().find(|s| s.kind == k).map(|s| format!("{} {:.1},{:.1}", KINDS[k as usize], s.at.x, s.at.y))).collect() };
        format!("spots {} [{}] moments {} played {} last {} midnight pending {} strike {}", S.spots.borrow().len(), near.join("; "), S.moments.borrow().len(), S.played.get(), S.last.get(), S.pending.get(), if S.midnight_at.get() > 0.0 { S.strike.get() } else { -1 })
    };
}
