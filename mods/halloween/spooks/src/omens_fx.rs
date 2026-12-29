//! What the omens show (C# `OmensFx`): the card, rain and lightning, the ravens over the bodies.
use crate::art::{self, picture, rgb, rgba};
use crate::omens::{self as om, COUNT, NONE};
use crate::shared::*;
use season::canvas::Canvas;
use season::dice::Seeded;
use season::hud;

pub(crate) fn icon(o: u8) -> Sprite { let i = o.min(COUNT - 1); picture("omens", &format!("omen_{}.png", om::KEYS[i as usize]), || draw_icon(i)) }
fn card() -> Sprite { picture("omens", "omen_card.png", draw_card) }
fn rain() -> Sprite {
    let s = picture("omens", "fx_rain.png", draw_rain);
    if let Some(t) = s.live().and_then(|s| s.texture().live()) { if t.wrapMode() != TextureWrapMode::Repeat { t.set_wrapMode(TextureWrapMode::Repeat); } }
    s
}
fn raven(frame: i32) -> Sprite { let f = frame.rem_euclid(6); picture("omens", &format!("fx_raven_{}.png", f + 1), || draw_raven(f)) }

fn draw_icon(o: u8) -> Canvas {
    let mut c = Canvas::new(128, 128);
    match o {
        om::RAVEN => {
            c.disc(64.0, 70.0, 46.0, rgba(0.32, 0.26, 0.42, 0.55));
            art::bird(&mut c, 64.0, 62.0, 2.4, 0.4, rgb(0.06, 0.05, 0.08));
        }
        om::NEW_MOON => {
            c.disc(64.0, 64.0, 44.0, rgb(0.13, 0.14, 0.22));
            c.ring(64.0, 64.0, 44.0, 44.0, 3.0, rgba(0.55, 0.62, 0.86, 0.9));
            for i in 0..6 { c.disc(16.0 + i as f32 * 19.0, 112.0 - (i % 2) as f32 * 90.0, 2.2, rgb(0.9, 0.92, 1.0)); }
        }
        om::FULL_MOON => {
            c.disc(64.0, 64.0, 52.0, rgba(1.0, 0.95, 0.7, 0.25));
            c.disc(64.0, 64.0, 44.0, rgb(1.0, 0.94, 0.7));
            for (x, y, r) in [(48.0, 76.0, 9.0), (78.0, 54.0, 12.0), (70.0, 84.0, 5.0)] { c.disc(x, y, r, rgb(0.88, 0.8, 0.55)); }
        }
        om::BAT_NIGHT => {
            c.disc(64.0, 70.0, 44.0, rgba(0.62, 0.36, 0.72, 0.8));
            art::bat(&mut c, 64.0, 60.0, 2.6, 0.2, rgb(0.07, 0.04, 0.09));
        }
        om::HARVEST => {
            c.ellipse(64.0, 52.0, 44.0, 34.0, rgb(0.95, 0.5, 0.1));
            c.ellipse(50.0, 52.0, 16.0, 32.0, rgb(0.85, 0.42, 0.06));
            c.ellipse(78.0, 52.0, 16.0, 32.0, rgb(0.85, 0.42, 0.06));
            c.ellipse(64.0, 52.0, 12.0, 33.0, rgb(1.0, 0.58, 0.16));
            c.rect(60.0, 82.0, 68.0, 100.0, rgb(0.36, 0.5, 0.16));
            c.tri(68.0, 96.0, 88.0, 104.0, 72.0, 90.0, rgb(0.4, 0.62, 0.2));
        }
        om::SILENT_NIGHT => {
            c.disc(64.0, 64.0, 42.0, rgb(0.85, 0.92, 1.0));
            c.erase(80.0, 76.0, 38.0);
            for i in 0..5 { c.disc(84.0 + (i % 2) as f32 * 18.0, 30.0 + i as f32 * 18.0, 2.4, rgb(0.9, 0.95, 1.0)); }
        }
        _ => {
            c.ellipse(64.0, 84.0, 44.0, 20.0, rgb(0.42, 0.46, 0.55));
            c.disc(44.0, 92.0, 18.0, rgb(0.48, 0.52, 0.6));
            c.disc(76.0, 98.0, 22.0, rgb(0.5, 0.54, 0.62));
            c.tri(70.0, 70.0, 50.0, 40.0, 64.0, 40.0, rgb(1.0, 0.9, 0.3));
            c.tri(60.0, 46.0, 74.0, 46.0, 52.0, 10.0, rgb(1.0, 0.9, 0.3));
        }
    }
    c.outline(rgba(0.0, 0.0, 0.0, 0.85), 2);
    c
}
fn draw_card() -> Canvas {
    let mut c = Canvas::new(640, 200);
    c.rect(4.0, 4.0, 636.0, 196.0, rgb(0.78, 0.7, 0.9));
    c.rect(9.0, 9.0, 631.0, 191.0, rgba(0.1, 0.07, 0.15, 0.97));
    c.rect(26.0, 16.0, 194.0, 184.0, rgb(0.18, 0.13, 0.26));
    c.rect(214.0, 126.0, 610.0, 129.0, rgb(0.5, 0.42, 0.62));
    c
}
fn draw_rain() -> Canvas {
    let mut c = Canvas::new(128, 128);
    let mut r = Seeded::new(7);
    for _ in 0..26 {
        let (x, y, len) = (r.below(128) as f32, r.below(128) as f32, 10.0 + r.below(14) as f32);
        let col = rgba(0.75, 0.82, 1.0, 0.35 + r.unit() as f32 * 0.35);
        for ox in [-128.0f32, 0.0, 128.0] {
            for oy in [-128.0f32, 0.0, 128.0] { c.line(x + ox, y + oy, x + ox - len * 0.28, y + oy - len, 1.1, col); }
        }
    }
    c
}
fn draw_raven(f: i32) -> Canvas {
    let mut c = Canvas::new(128, 128);
    art::bird(&mut c, 58.0, 62.0, 2.3, 0.5 + 0.5 * (f as f32 / 6.0 * std::f32::consts::TAU).sin(), rgb(0.06, 0.05, 0.08));
    c.disc(91.0, 70.0, 1.6, rgb(1.0, 0.85, 0.35));
    c
}

struct State {
    root: Held<GameObject>, back: Held<SpriteRenderer>, icon: Held<SpriteRenderer>, title: Held<TextMeshPro>, body: Held<TextMeshPro>,
    at: Cell<f32>, life: Cell<f32>, omen: Cell<u8>, text_base: Cell<f32>,
    rain: Held<SpriteRenderer>, rain_size: Cell<Vector2>, flash: Held<SpriteRenderer>, strike_at: Cell<f32>, storm: RefCell<Option<Seeded>>, next_strike: Cell<f32>, strikes: Cell<u32>,
    ravens: RefCell<Vec<(u8, [Held<SpriteRenderer>; 3])>>,
}
static S: MainCell<State> = MainCell::new(State {
    root: Held::new(GameObject::NULL), back: Held::new(SpriteRenderer::NULL), icon: Held::new(SpriteRenderer::NULL), title: Held::new(TextMeshPro::NULL), body: Held::new(TextMeshPro::NULL),
    at: Cell::new(-100.0), life: Cell::new(0.0), omen: Cell::new(NONE), text_base: Cell::new(-1.0),
    rain: Held::new(SpriteRenderer::NULL), rain_size: Cell::new(Vector2::ZERO), flash: Held::new(SpriteRenderer::NULL), strike_at: Cell::new(-100.0), storm: RefCell::new(None), next_strike: Cell::new(-1.0), strikes: Cell::new(0),
    ravens: RefCell::new(Vec::new()),
});

fn shown() -> Option<GameObject> { S.root.get().live().filter(|r| r.activeSelf()) }
pub(crate) fn card_state() -> &'static str { if shown().is_some() { om::NAMES.get(S.omen.get() as usize).copied().unwrap_or("") } else { "" } }

/// A sprite of the card, a child of `root`.
fn part(root: GameObject, name: &str, s: Sprite, order: i32) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(hud::LAYER);
    go.transform().SetParent_Transform_Boolean(root.transform(), false);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    r.set_sortingOrder(order);
    r
}
fn line_of_text(root: GameObject, name: &str, align: TextAlignmentOptions) -> TextMeshPro {
    let Some(t) = hud::text(name) else { return TextMeshPro::NULL };
    t.transform().SetParent_Transform_Boolean(root.transform(), false);
    t.gameObject().set_layer(hud::LAYER);
    t.set_alignment(align);
    t.set_sortingOrder(305);
    t
}
pub(crate) fn show_card(o: u8, life: f32) {
    if o >= COUNT { return; }
    let Some(h) = now::hud() else { return };
    let root = match S.root.get().live() {
        Some(r) => r,
        None => {
            let root = GameObject::named("OmenCard");
            root.set_layer(hud::LAYER);
            root.transform().SetParent_Transform_Boolean(h.transform(), false);
            S.back.set(part(root, "back", card(), 300));
            S.icon.set(part(root, "icon", icon(o), 302));
            S.title.set(line_of_text(root, "OmenCardTitle", TextAlignmentOptions::BottomLeft));
            S.body.set(line_of_text(root, "OmenCardBody", TextAlignmentOptions::TopLeft));
            S.root.set(root);
            root
        }
    };
    S.omen.set(o);
    if let Some(i) = S.icon.get().live() { i.set_sprite(icon(o)); }
    if let Some(t) = S.title.get().live() {
        let c = om::TINTS[o as usize];
        let hex = format!("{:02X}{:02X}{:02X}", (c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8);
        t.set_text(format!("<size=62%><color=#C8B8E8>{}</color></size>\n<color=#{hex}>{}</color>", say("Omen der Runde", "Omen of the round"), om::NAMES[o as usize]));
    }
    if let Some(t) = S.body.get().live() { t.set_text(om::line(o)); }
    S.at.set(engine::time());
    S.life.set(life);
    root.SetActive(true);
    layout_card();
}
const CARD_W: f32 = 640.0;
const CARD_H: f32 = 200.0;
const ICON: (f32, f32) = (110.0, 100.0);
const ICON_PX: f32 = 156.0;
const TEXT_X: f32 = 228.0;
const TEXT_R: f32 = 604.0;
const TITLE_R: f32 = 568.0;
const TITLE_TOP: f32 = 20.0;
const TITLE_BOTTOM: f32 = 72.0;
const BODY_TOP: f32 = 84.0;
const BODY_BOTTOM: f32 = 180.0;
fn layout_card() {
    let (Some(cam), Some(_)) = (hud::camera(), S.root.get().live()) else { return };
    let top = cam.ViewportToWorldPoint(v3(0.5, 0.8, 10.0));
    let w = cam.orthographicSize() * cam.aspect();
    let cw = (w * 1.5).min(5.8);
    let u = cw / CARD_W;
    let (l, tp) = (top.x - cw / 2.0, top.y + CARD_H * u / 2.0);
    let at = |px: f32, py: f32, z: f32| v3(l + px * u, tp - py * u, z);
    if let Some(back) = S.back.get().live() {
        back.transform().set_position(v3(top.x, top.y, -60.0));
        back.transform().set_localScale(v3(cw, cw, 1.0));
    }
    if let Some(i) = S.icon.get().live() {
        i.transform().set_position(at(ICON.0, ICON.1, -61.0));
        i.transform().set_localScale(Vector3::ONE * (ICON_PX * u / art::width(i.sprite()).max(0.01)));
    }
    const TS: f32 = 0.42;
    if let Some(t) = S.title.get().live() {
        if S.text_base.get() < 0.0 { S.text_base.set(t.fontSize()); }
        let base = S.text_base.get();
        t.transform().set_position(at(TEXT_X, TITLE_BOTTOM, -61.0));
        t.transform().set_localScale(Vector3::ONE * TS);
        t.rectTransform().set_pivot(v2(0.0, 0.0));
        t.rectTransform().set_sizeDelta(v2((TITLE_R - TEXT_X) * u / TS, (TITLE_BOTTOM - TITLE_TOP) * u / TS));
        t.set_enableWordWrapping(false);
        t.set_enableAutoSizing(true);
        t.set_fontSizeMax(base * 1.15);
        t.set_fontSizeMin(base * 0.3);
    }
    if let Some(t) = S.body.get().live() {
        let base = if S.text_base.get() > 0.0 { S.text_base.get() } else { t.fontSize() };
        t.transform().set_position(at(TEXT_X, BODY_TOP, -61.0));
        t.transform().set_localScale(Vector3::ONE * TS);
        t.rectTransform().set_pivot(v2(0.0, 1.0));
        t.rectTransform().set_sizeDelta(v2((TEXT_R - TEXT_X) * u / TS, (BODY_BOTTOM - BODY_TOP) * u / TS));
        t.set_enableWordWrapping(true);
        t.set_enableAutoSizing(true);
        t.set_fontSizeMax(base * 0.7);
        t.set_fontSizeMin(base * 0.22);
    }
}
fn tick_card(meeting: bool) {
    let Some(root) = shown() else { return };
    let (t, life) = (engine::time() - S.at.get(), S.life.get());
    if t > life || meeting { root.SetActive(false); return; }
    let a = (t / 0.3).clamp(0.0, 1.0) * (1.0 - ((t - (life - 0.8)) / 0.8).clamp(0.0, 1.0));
    layout_card();
    let pop = 1.0 + 0.12 * (1.0 - t / 0.3).max(0.0);
    if let Some(i) = S.icon.get().live() {
        i.transform().set_localScale(i.transform().localScale() * pop);
        i.set_color(Color::WHITE.alpha(a));
    }
    if let Some(b) = S.back.get().live() { b.set_color(Color::WHITE.alpha(a)); }
    if let Some(t) = S.title.get().live() { t.set_alpha(a); }
    if let Some(t) = S.body.get().live() { t.set_alpha(a); }
}

pub(crate) fn on_omen() {
    *S.storm.borrow_mut() = None;
    S.next_strike.set(-1.0);
    S.strike_at.set(-100.0);
    S.strikes.set(0);
    ravens(&[]);
}
pub(crate) fn lightning_boost() -> f32 {
    let t = engine::time() - S.strike_at.get();
    if !(0.0..=1.2).contains(&t) { return 0.0; }
    if t <= 0.2 { return 1.0; }
    let k = 1.0 - (t - 0.2);
    k * k
}
/// A light radius that reaches the corners of the screen.
pub(crate) fn full_sight() -> f32 {
    let Some(c) = Camera::main().live() else { return 8.0 };
    c.orthographicSize() * (1.0 + c.aspect() * c.aspect()).sqrt() + 0.6
}
fn strike() {
    S.strike_at.set(engine::time());
    S.strikes.set(S.strikes.get() + 1);
    SEASON.info(format!("[Halloween/Omens] lightning #{} at {:.1} s of play", S.strikes.get(), om::played()));
}
fn kept(slot: &Held<SpriteRenderer>, name: &str, s: Sprite, order: i32) -> SpriteRenderer {
    slot.get().live().unwrap_or_else(|| { let r = hud::picture(name, s, order); slot.set(r); r })
}
fn hide_it(slot: &Held<SpriteRenderer>) { if let Some(r) = slot.get().live() { r.set_enabled(false); } }
const TILE: f32 = 2.2;
fn tick_storm(hidden: bool) {
    let on = !hidden && om::current() == om::THUNDERSTORM;
    if on {
        let due = {
            let mut rng = S.storm.borrow_mut();
            let rng = rng.get_or_insert_with(|| Seeded::new(om::seed() ^ 0x51A7));
            if S.next_strike.get() < 0.0 { S.next_strike.set(40.0 + rng.unit() as f32 * 50.0); }
            let due = om::played() >= S.next_strike.get();
            if due { S.next_strike.set(S.next_strike.get() + 40.0 + rng.unit() as f32 * 50.0); }
            due
        };
        if due { strike(); }
        let r = S.rain.get().live().unwrap_or_else(|| {
            let r = hud::picture("OmenRain", rain(), -60);
            r.set_drawMode(SpriteDrawMode::Tiled);
            r.transform().set_localScale(Vector3::ONE * TILE);
            r.set_color(Color::WHITE.alpha(0.55));
            S.rain_size.set(Vector2::ZERO);
            S.rain.set(r);
            r
        });
        if let Some(cam) = hud::camera() {
            let hh = cam.orthographicSize() * 2.3;
            let ww = hh * cam.aspect() * 1.1;
            // Unity lays all tiles anew for every size it is given, also for the same one
            let size = v2(ww / TILE + 2.0, hh / TILE + 2.0);
            if S.rain_size.replace(size) != size { r.set_size(size); }
            let t = engine::time();
            let (oy, ox) = (-((t * 3.2) % 1.0) * TILE, ((t * 0.9) % 1.0) * TILE);
            let c = cam.transform().position();
            r.transform().set_position(v3(c.x + ox, c.y + oy, -45.0));
        }
        r.set_enabled(true);
    } else {
        hide_it(&S.rain);
    }
    let ft = engine::time() - S.strike_at.get();
    if hidden || !(0.0..=1.2).contains(&ft) { return hide_it(&S.flash); }
    let f = kept(&S.flash, "OmenFlash", hud::pixel(), -58);
    hud::cover(f, -46.0);
    let mut a = if ft < 0.06 { 0.8 } else if ft < 0.1 { 0.35 } else if ft < 0.2 { 0.65 } else { 0.22 * (1.0 - (ft - 0.2)) };
    if season::calm::on() { a *= 0.2; }
    f.set_color(rgba(0.93, 0.96, 1.0, a));
    f.set_enabled(true);
}

/// Three ravens over every body that is due: (victim, place, time of the kill).
pub(crate) fn ravens(due: &[(u8, Vector2, f32)]) {
    if due.is_empty() && S.ravens.borrow().is_empty() { return; }
    let mut list = S.ravens.take();
    let (k, t) = (hud::per_world(), engine::time());
    for &(victim, at, when) in due {
        let i = list.iter().position(|e| e.0 == victim && e.1[0].get().alive()).unwrap_or_else(|| {
            let birds = std::array::from_fn(|_| Held::new(hud::picture("raven", raven(0), -52)));
            list.push((victim, birds));
            list.len() - 1
        });
        let fade = ((t - when - om::RAVEN_DELAY) / 1.5).clamp(0.0, 1.0);
        for (n, slot) in list[i].1.iter().enumerate() {
            let Some(r) = slot.get().live() else { continue };
            let f = n as f32;
            let ang = t * (1.1 + 0.15 * f) + f * (std::f32::consts::TAU / 3.0) + victim as f32;
            let radius = 0.9 + 0.15 * (t * 0.8 + f * 2.0).sin();
            let world = v3(at.x + ang.cos() * radius, at.y + 1.5 + ang.sin() * radius * 0.35 + 0.08 * (t * 2.3 + f).sin(), 0.0);
            let Some((ui, there)) = hud::on_screen(world) else { r.set_enabled(false); continue };
            if !there { r.set_enabled(false); continue; }
            r.transform().set_position(ui + v3(0.0, 0.0, 0.3 * f));
            r.transform().set_localScale(Vector3::ONE * (0.75 * k));
            r.set_sprite(raven((t * 10.0) as i32 + n as i32 * 2));
            r.set_flipX(ang.sin() > 0.0);
            r.set_color(Color::WHITE.alpha(fade));
            r.set_enabled(true);
        }
    }
    list.retain(|e| {
        let want = due.iter().any(|d| d.0 == e.0);
        if !want { for s in &e.1 { if let Some(r) = s.get().live() { UObject::Destroy(r.gameObject()); } } }
        want
    });
    *S.ravens.borrow_mut() = list;
}
/// `hidden`: a meeting or the intro, nothing over the screen.
pub(crate) fn tick(hidden: bool) {
    tick_card(hidden && om::in_meeting());
    tick_storm(hidden);
    if hidden { ravens(&[]); }
}
pub(crate) fn clear() {
    ravens(&[]);
    hide_it(&S.rain);
    hide_it(&S.flash);
    if let Some(r) = S.root.get().live() { r.SetActive(false); }
    S.strike_at.set(-100.0);
    *S.storm.borrow_mut() = None;
    S.next_strike.set(-1.0);
}

il2::on_test! {
    // homenfx: lightning now | homenfx state
    "homenfx" => |a| {
        if a.first().is_some_and(|x| *x == "strike") { strike(); }
        let birds = S.ravens.borrow().iter().filter(|e| e.1[0].get().live().is_some_and(|r| r.enabled())).count();
        format!("card '{}' strikes {} boost {:.2} rain {} ravens {birds}", card_state(), S.strikes.get(), lightning_boost(), S.rain.get().live().is_some_and(|r| r.enabled()))
    };
}
