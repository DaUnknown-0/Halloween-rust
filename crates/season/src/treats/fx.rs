//! What players see and hear of the sweets (C# `TreatFx`, `CookieFx`): the sweets on the floor, the card of the eater, the hint,
//! the list of running effects, the screen effects, crows, glows, and the drawn pictures and sounds that have no file.
use super::data::*;
use super::Treats;
use crate::canvas::Canvas;
use crate::dice::Seeded;
use crate::prelude::*;
use crate::{calm, hud};
use common::season::{boxes, Sweets};
use common::ui::Kept;
use std::collections::{BTreeMap, BTreeSet};
use tor::Arrow;

/// Width of a drawn sweet in the world.
const DRAWN_WIDTH: f32 = 0.42;
/// Width of a sweet that comes as a picture, and where its floor lies in it.
const PICTURE_WIDTH: f32 = 0.5;
const FLOOR_PIVOT: f32 = 0.09;
const POPUP_LIFE: f32 = 8.0;
const HINT_LIFE: f32 = 2.2;

struct Obj { index: u8, kind: u8, go: Gc<GameObject>, art: Gc<Transform>, shadow: bool, phase: f32 }

#[derive(Default)]
struct Card { root: Gc<GameObject>, back: Gc<SpriteRenderer>, icon: Gc<SpriteRenderer>, title: Gc<TextMeshPro>, body: Gc<TextMeshPro>, picture: bool, at: f32, text_base: f32, icon_scale: f32, icon_on: bool }

#[derive(Default)]
struct Blur { cam: Gc<GameObject>, target: Gc<RenderTexture>, picture: Gc<Texture2D>, sprite: Gc<Sprite>, first: Gc<SpriteRenderer>, second: Gc<SpriteRenderer>, failed: bool }

#[derive(Default)]
pub(crate) struct State {
    root: Gc<GameObject>,
    sweets: Vec<Obj>,
    puffs: Vec<(Gc<SpriteRenderer>, Vector2, f32)>,
    card: Card,
    hint: Gc<TextMeshPro>,
    hint_secret: bool,
    hint_at: f32,
    status: Gc<TextMeshPro>,
    status_next: f32,
    mint: Option<Arrow>,
    mint_next: f32,
    mint_at: Vector3,
    echoes: BTreeMap<u8, Gc<SpriteRenderer>>,
    silhouette: Gc<Material>,
    blur: Blur,
    swaying: bool,
    muted: Option<f32>,
    fake_beep: f32,
    fake: Gc<SpriteRenderer>,
    flash_until: f32,
    flash_color: (f32, f32, f32),
    flash: Gc<SpriteRenderer>,
    glows: BTreeMap<u8, Gc<SpriteRenderer>>,
    crows: BTreeMap<u8, Vec<Gc<SpriteRenderer>>>,
}

fn fx<R>(t: &Treats, f: impl FnOnce(&mut State) -> R) -> R { t.with(|s| f(&mut s.fx)) }
fn cookie(t: &Treats) -> bool { t.flavor.sweet() == Sweet::Cookie }
fn hex(c: (f32, f32, f32)) -> String { let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8; format!("{:02X}{:02X}{:02X}", b(c.0), b(c.1), b(c.2)) }
fn tinted(t: &Treats, what: Fx) -> String { format!("<color=#{}>{}</color>", hex(what.tint()), what.name(t.flavor.sweet())) }
fn destroy_go(go: GameObject) { if go.alive() { UObject::Destroy(go); } }
fn destroy_r(r: SpriteRenderer) { if r.alive() { UObject::Destroy(r.gameObject()); } }

// ---------------------------------------------------------------------------------------------- pictures

fn file(t: &Treats, kind: u8) -> String {
    let slug: String = t.kind_name(kind).to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    format!("{}{slug}.png", t.flavor.art())
}
pub(crate) fn is_picture(t: &Treats, kind: u8) -> bool { t.flavor.season().has(&file(t, kind)) }
static DRAWN: Kept = Kept::new();
/// The picture of the package, or the drawn one while it is not there.
pub(crate) fn kind_sprite(t: &Treats, kind: u8) -> Sprite {
    let f = file(t, kind);
    let s = t.flavor.season();
    if s.has(&f) {
        let sprite = s.sprite(&f, PICTURE_WIDTH, v2(0.5, FLOOR_PIVOT));
        if sprite.alive() { return sprite; }
    }
    DRAWN.or(kind as i32 + if cookie(t) { 100 } else { 0 }, || {
        let mut c = Canvas::new(64, 64);
        t.flavor.draw(kind, &mut c);
        c.outline(Color::new(0.08, 0.04, 0.1, 1.0), 2);
        c.sprite(DRAWN_WIDTH)
    })
}
/// The card behind the text, one unit wide.
fn card_sprite(t: &Treats) -> Option<Sprite> {
    let f = format!("{}card.png", t.flavor.art());
    let s = t.flavor.season();
    if !s.has(&f) { return None; }
    s.sprite(&f, 1.0, v2(0.5, 0.5)).live()
}
pub(crate) fn menu_icon(t: &Treats) -> Sprite {
    let f = format!("{}menu_icon.png", t.flavor.art());
    let s = t.flavor.season();
    if s.has(&f) { let sprite = s.sprite(&f, 1.0, v2(0.5, 0.5)); if sprite.alive() { return sprite; } }
    kind_sprite(t, POISON_KIND)
}

static CROWS: Kept = Kept::new();
fn crow(frame: i32) -> Sprite {
    CROWS.or(frame & 1, || {
        let mut c = Canvas::new(40, 26);
        let (black, wing) = (Color::new(0.07, 0.06, 0.09, 1.0), Color::new(0.13, 0.12, 0.16, 1.0));
        if frame & 1 == 0 { c.tri(13.0, 12.0, 24.0, 12.0, 9.0, 25.0, black); c.tri(17.0, 12.0, 26.0, 12.0, 20.0, 23.0, wing); }
        else { c.tri(13.0, 11.0, 24.0, 11.0, 8.0, 2.0, black); c.tri(17.0, 11.0, 26.0, 11.0, 21.0, 3.0, wing); }
        c.ellipse(19.0, 12.0, 8.5, 4.0, black);
        c.tri(9.0, 12.0, 3.0, 15.0, 3.0, 9.0, black);
        c.disc(28.0, 14.0, 4.0, black);
        c.tri(31.0, 15.5, 37.0, 14.0, 31.0, 12.5, Color::new(0.85, 0.65, 0.15, 1.0));
        c.disc(29.0, 15.0, 0.9, Color::new(1.0, 0.9, 0.4, 1.0));
        c.sprite(DRAWN_WIDTH)
    })
}
static WRAPPERS: Kept = Kept::new();
/// Candy wrappers, or crumbs behind a cookie eater.
pub(crate) fn wrapper_sprite(t: &Treats, v: usize) -> Sprite {
    let v = v % 3;
    let crumbs = cookie(t);
    WRAPPERS.or(v as i32 + if crumbs { 100 } else { 0 }, || {
        let mut c = Canvas::new(40, 24);
        let col = |r: f32, g: f32, b: f32| Color::new(r, g, b, 1.0);
        let shade = |x: Color, k: f32| Color::new(x.r * k, x.g * k, x.b * k, 1.0);
        if crumbs {
            let dough = [col(0.82, 0.58, 0.3), col(0.7, 0.45, 0.22), col(0.9, 0.7, 0.42)][v];
            let dark = shade(dough, 0.7);
            let i = v as f32;
            c.ellipse(18.0 + i * 2.0, 11.0, 6.0, 4.5, dough);
            c.disc(28.0 - i * 3.0, 14.0 - i, 3.2, dark);
            c.disc(10.0 + i * 2.0, 15.0, 2.4, dark);
            c.disc(25.0, 7.0 + i, 2.0, dough);
            c.disc(32.0, 12.0, 1.6, dough);
            c.disc(15.0, 6.0, 1.5, dark);
        } else {
            let paper = [col(1.0, 0.55, 0.12), col(0.6, 0.25, 0.85), col(0.35, 0.85, 0.35)][v];
            let dark = shade(paper, 0.6);
            c.tri(14.0, 12.0, 3.0, 20.0, 3.0, 4.0, dark);
            c.tri(26.0, 12.0, 37.0, 20.0, 37.0, 4.0, dark);
            c.ellipse(20.0, 12.0, 8.0, 6.5, paper);
            c.line(15.0, 9.0, 25.0, 15.0, 1.2, Color::new(1.0, 1.0, 1.0, 0.5));
        }
        c.outline(Color::new(0.08, 0.04, 0.1, 1.0), 1);
        c.sprite(0.3)
    })
}
static FROST: Kept = Kept::new();
/// Ice on the edges of the screen (the same stipple on every client: .NET random 21).
pub(crate) fn frost_sprite(_t: &Treats) -> Sprite {
    FROST.or(0, || {
        let (w, h) = (160i32, 90i32);
        let mut noise = Seeded::new(21);
        let mut alpha = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let dx = ((x as f32 + 0.5) / w as f32 * 2.0 - 1.0).abs();
                let dy = ((y as f32 + 0.5) / h as f32 * 2.0 - 1.0).abs();
                let a = ((dx.max(dy) - 0.62) / 0.38 + (noise.unit() as f32 - 0.5) * 0.25).clamp(0.0, 1.0);
                alpha.push(a * a);
            }
        }
        let tex = common::ui::paint_colors(w, h, |x, y| Color::new(0.82, 0.93, 1.0, alpha[((h - 1 - y as i32) * w + x as i32) as usize]));
        crate::art::cut(tex, crate::art::whole(tex), v2(0.5, 0.5), h as f32)
    })
}

// ---------------------------------------------------------------------------------------------- the sweets on the floor

pub(crate) fn rebuild(t: &'static Treats) {
    drop_sweets(t);
    let list = t.candies();
    if list.is_empty() || !ShipStatus::Instance().alive() { return; }
    let root = fx(t, |s| s.root.live()).unwrap_or_else(|| {
        let g = GameObject::named(if cookie(t) { "WinterCookiesCookies" } else { "TrickOrTreatCandies" });
        g.set_layer(11);
        fx(t, |s| s.root = Gc::new(g));
        g
    });
    for c in list {
        if c.eaten || c.cab != super::cabinets::NONE { continue; }
        let go = GameObject::named(&format!("{}{}", if cookie(t) { "cookie" } else { "candy" }, c.index));
        go.set_layer(11);
        go.transform().SetParent_Transform_Boolean(root.transform(), false);
        go.transform().set_position(v3(c.at.x, c.at.y, c.at.y / 1000.0 + 0.0005));
        let shadow = !is_picture(t, c.kind);
        if shadow {
            let sh = GameObject::named("shadow");
            sh.set_layer(11);
            sh.transform().SetParent_Transform_Boolean(go.transform(), false);
            sh.transform().set_localPosition(v3(0.0, -0.17, 0.0002));
            sh.transform().set_localScale(v3(0.36, 0.1, 1.0));
            let r = sh.add::<SpriteRenderer>();
            r.set_sprite(hud::glow());
            r.set_color(Color::new(0.0, 0.0, 0.0, 0.55));
        }
        let art = GameObject::named("art");
        art.set_layer(11);
        art.transform().SetParent_Transform_Boolean(go.transform(), false);
        art.add::<SpriteRenderer>().set_sprite(kind_sprite(t, c.kind));
        let o = Obj { index: c.index, kind: c.kind, go: Gc::new(go), art: Gc::new(art.transform()), shadow, phase: c.index as f32 * 0.77 };
        fx(t, |s| s.sweets.push(o));
    }
}
fn drop_sweets(t: &Treats) {
    let l = fx(t, |s| std::mem::take(&mut s.sweets));
    for o in l { destroy_go(o.go.get()); }
}
pub(crate) fn remove(t: &'static Treats, index: u8) {
    let Some(o) = fx(t, |s| s.sweets.iter().position(|o| o.index == index).map(|i| s.sweets.remove(i))) else { return };
    if let Some(go) = o.go.live() {
        t.step("Treats", || puff(t, go.transform().position(), o.kind));
        destroy_go(go);
    }
}
fn puff(t: &'static Treats, at: Vector3, kind: u8) {
    let col = [(1.0, 0.6, 0.15), (0.7, 0.35, 0.95), (0.5, 0.25, 0.7), (1.0, 1.0, 1.0), (0.65, 0.67, 0.7), (0.6, 0.25, 0.8), (1.0, 1.0, 1.0), (1.0, 0.93, 0.55), (0.94, 0.88, 0.72), (0.4, 0.9, 0.3), (0.9, 0.15, 0.15), (0.64, 0.78, 0.52)][kind as usize % 12];
    let now = engine::time();
    for i in 0..7 {
        let go = GameObject::named("puff");
        go.set_layer(11);
        go.transform().set_position(at + v3(0.0, 0.0, -0.01));
        go.transform().set_localScale(v3(0.09, 0.09, 0.09));
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(hud::glow());
        r.set_color(Color::new(col.0, col.1, col.2, 1.0));
        let angle = i as f32 / 7.0 * std::f32::consts::TAU;
        fx(t, |s| s.puffs.push((Gc::new(r), v2(angle.cos() * 0.9, angle.sin() * 0.9), now + 0.45)));
    }
}
fn tick_floor(t: &Treats) {
    let now = engine::time();
    let l: Vec<(Gc<Transform>, bool, f32)> = fx(t, |s| s.sweets.iter().map(|o| (o.art.clone(), o.shadow, o.phase)).collect());
    for (art, shadow, phase) in l {
        let Some(a) = art.live() else { continue };
        if !shadow {
            let b = 0.035 * (now * 2.6 + phase).sin();
            a.set_localScale(v3(1.0 - b * 0.6, 1.0 + b, 1.0));
        } else {
            a.set_localPosition(v3(0.0, 0.05 + 0.035 * (now * 2.6 + phase).sin(), 0.0));
            a.set_localRotation(Quaternion::euler_z(6.0 * (now * 1.7 + phase).sin()));
        }
    }
    let dt = engine::delta_time();
    let puffs: Vec<(Gc<SpriteRenderer>, Vector2, f32)> = fx(t, |s| s.puffs.clone());
    for (r, v, until) in &puffs {
        let Some(r) = r.live() else { continue };
        if now >= *until { destroy_r(r); continue; }
        let at = r.transform().position();
        r.transform().set_position(v3(at.x + v.x * dt, at.y + v.y * dt, at.z));
        let c = r.color();
        r.set_color(Color::new(c.r, c.g, c.b, ((until - now) / 0.45).clamp(0.0, 1.0)));
    }
    fx(t, |s| s.puffs.retain(|p| p.0.live().is_some() && now < p.2));
}

// ---------------------------------------------------------------------------------------------- the card of the eater

/// "until the next meeting", "for 2 meetings".
fn rounds(t: &Treats) -> String {
    let n = t.meetings_for();
    if de() { if n == 1 { "bis zum nächsten Meeting".into() } else { format!("für {n} Meetings") } }
    else if n == 1 { "until the next meeting".into() } else { format!("for {n} meetings") }
}
/// The sentence on the card. `param` is what the host drew with it.
pub(crate) fn line(t: &Treats, what: Fx, imp: bool, param: u8) -> String {
    let german = de();
    let c = cookie(t);
    let r = rounds(t);
    let text: String = match what {
        Fx::IronTaffy => if imp { if german { format!("Der nächste Sheriff-Schuss auf dich scheitert ({r}).") } else { format!("The next Sheriff shot at you fails ({r}).") } }
            else if german { format!("Der nächste Kill gegen dich scheitert ({r}).") } else { format!("The next kill on you fails ({r}).") },
        Fx::SugarRush => say("5 s lang 40 % schneller.", "40% faster for 5 s.").into(),
        Fx::CinnamonStick => if german { format!("8 % schneller, {r}.") } else { format!("8% faster, {r}.") },
        Fx::NightOwl => if german { format!("20 % mehr Sicht, {r}.") } else { format!("20% more vision, {r}.") },
        Fx::ShortcutCaramel => if imp { say("Deine Kill-Abklingzeit sinkt einmal um 2,5 s.", "Your kill cooldown drops by 2.5 s, once.") } else { say("Eine deiner Aufgaben ist erledigt.", "One of your tasks is done.") }.into(),
        Fx::PrizeInside => if imp { say("Die Sabotage-Abklingzeit steht auf 0.", "The sabotage cooldown is back to 0.") } else { say("Ein offener Aufgabenschritt hat sich selbst erledigt.", "An open task step finished itself.") }.into(),
        Fx::GuidingMint => say("20 s lang zeigt ein Pfeil zur nächsten Leiche.", "For 20 s an arrow points to the nearest body.").into(),
        Fx::LuckyLolly => say("Du hast einen Notfallknopf mehr.", "You get one more emergency meeting.").into(),
        Fx::EchoDrop => say("10 s lang siehst du Spieler im Umkreis von 6 m durch Wände.", "For 10 s you see players within 6 m through walls.").into(),
        Fx::RockCandy => say("30 s lang 30 % langsamer.", "30% slower for 30 s.").into(),
        Fx::FogFudge => say("60 s lang 25 % weniger Sicht.", "25% less vision for 60 s.").into(),
        Fx::ExtraChore => if imp { say("Deine Kill-Abklingzeit wächst einmal um 2,5 s.", "Your kill cooldown grows by 2.5 s, once.") } else { say("Du hast eine Aufgabe mehr.", "You got one more task.") }.into(),
        Fx::Hiccups => say("60 s Schluckauf. Wer in der Nähe ist, hört ihn.", "60 s of hiccups. Players nearby can hear them.").into(),
        Fx::LightsOut => say("10 s lang gehen deine Lichter aus. Nur deine.", "Your lights go out for 10 s. Only yours.").into(),
        Fx::Earmuffs => say("60 s lang hörst du keine Spielgeräusche.", "No game sounds for you for 60 s.").into(),
        Fx::Jinkies => say("20 s lang verschwimmt deine Sicht.", "Your sight blurs for 20 s.").into(),
        Fx::Butterfingers => if imp { say("30 s lang kein Venten und kein Kill.", "No venting and no kill for 30 s.") } else { say("30 s lang kannst du keine Aufgaben öffnen.", "You cannot open tasks for 30 s.") }.into(),
        Fx::Glowing => say("60 s lang leuchtest du, auch im Dunkeln.", "You glow for 60 s, even in the dark.").into(),
        Fx::CrowCompany => say("30 s lang kreisen Krähen über dir. Alle sehen sie.", "Crows circle above you for 30 s. Everyone sees them.").into(),
        Fx::Gobstopper => if german { format!("Dein Notfallknopf ist weg, {r}.") } else { format!("Your emergency button is gone, {r}.") },
        Fx::HardCandy => if german { format!("10 % langsamer, dafür gegen einen Kill gepanzert ({r}).") } else { format!("10% slower, but armored against one kill ({r}).") },
        Fx::Brittle => if german { format!("15 % schneller, 20 % weniger Sicht, {r}.") } else { format!("15% faster, 20% less vision, {r}.") },
        Fx::Nausea => say("20 s lang schwankt dein Bild, dafür 20 % schneller.", "Your view sways for 20 s, but you are 20% faster.").into(),
        Fx::Regurgitate => if c { say("Die Wirkung deines letzten Plätzchens ist weg.", "The effect of your last cookie is gone.") } else { say("Die Wirkung deiner letzten Süßigkeit ist weg.", "The effect of your last candy is gone.") }.into(),
        Fx::NothingQ => say("Nichts passiert. Oder doch?", "Nothing happens. Or does it?").into(),
        Fx::SwapSweet => {
            let n = now::player(param).and_then(|p| now::data(p)).map_or("?".to_string(), |d| d.PlayerName().to_string());
            if german { format!("30 s lang siehst du für alle aus wie {n}.") } else { format!("For 30 s you look like {n} to everyone.") }
        }
        Fx::ShrinkSherbet => if german { format!("Du bist kleiner und 5 % schneller, {r}.") } else { format!("You are smaller and 5% faster, {r}.") },
        Fx::BigBite => if german { format!("Du bist größer und 5 % langsamer, {r}.") } else { format!("You are bigger and 5% slower, {r}.") },
        Fx::DoubleDip => say("Deine Stimme zählt im nächsten Meeting doppelt.", "Your vote counts twice in the next meeting.").into(),
        Fx::CandyCornCompass => say("15 s lang zeigt ein Pfeil zum nächsten lebenden Spieler.", "For 15 s an arrow points to the nearest living player.").into(),
        Fx::PeekAPop => say("5 s lang siehst du die Admin-Karte.", "You see the admin map for 5 s.").into(),
        Fx::StickyToffee => if german { format!("Wer dich tötet, klebt danach 5 s lang fest ({r}).") } else { format!("Whoever kills you is stuck for 5 s afterwards ({r}).") },
        Fx::VentMint => if imp { if german { format!("Zwei Vents sind für dich verbunden, {r}.") } else { format!("Two vents are linked for you, {r}.") } }
            else if german { format!("Du darfst einmal venten ({r}).") } else { format!("You may use a vent once ({r}).") },
        Fx::FizzPop => say("15 s lang siehst du die Fußspuren aller Spieler.", "For 15 s you see everyone's footprints.").into(),
        Fx::HomingHumbug => if german { format!("Ein Knopf bringt dich einmal zurück zum Treffpunkt ({r}).") } else { format!("A button takes you back to the meeting spot once ({r}).") },
        Fx::TattletaleTaffy => say("Die Impostoren sehen dich 10 s lang, im nächsten Meeting alle, wo du warst.", "The impostors see you for 10 s, the next meeting tells everyone where you were.").into(),
        Fx::BrainFreeze => say("3 s lang eingefroren.", "Frozen for 3 s.").into(),
        Fx::ReverseGummy => say("10 s lang ist deine Steuerung vertauscht.", "Your controls are reversed for 10 s.").into(),
        Fx::WrapperTrail => if c { say("30 s lang hinterlässt du eine Krümelspur.", "For 30 s you leave a trail of crumbs.") } else { say("30 s lang hinterlässt du eine Spur aus Bonbonpapier.", "For 30 s you leave a trail of candy wrappers.") }.into(),
        Fx::SugarCrash => say("20 s lang 30 % schneller, dann 20 s lang 30 % langsamer.", "30% faster for 20 s, then 30% slower for 20 s.").into(),
        Fx::GhostlyGum => say("20 s lang bist du für alle halb durchsichtig.", "You are half see-through for everyone for 20 s.").into(),
        Fx::CopycatCaramel | Fx::VolatileStarlight => String::new(),
        Fx::SnowmanDisguise => if german { format!("Stehst du 2 s still, sehen alle nur einen Schneemann, bis du dich bewegst ({r}).") } else { format!("Stand still for 2 s and everybody sees a snowman until you move ({r}).") },
        Fx::SnowballPocket => if german { format!("Drei Schneebälle (Rechtsklick). Ein Treffer bremst 3 s lang um 30 % ({r}).") } else { format!("Three snowballs (right-click). A hit slows by 30% for 3 s ({r}).") },
        Fx::HotChocolate => if german { format!("Der nächste schlechte Plätzchen-Effekt prallt an dir ab ({r}).") } else { format!("The next bad cookie effect bounces off you ({r}).") },
        Fx::FrostBreath => say("20 s lang: Der erste Spieler, den du berührst, friert 3 s ein.", "For 20 s: the first player you touch freezes for 3 s.").into(),
        Fx::NaughtyList => say("Der Krampus kommt und jagt 20 s lang nur dich.", "The Krampus comes and hunts only you for 20 s.").into(),
        Fx::ThinIce => say("40 s lang: Stehst du 3 s still, bricht das Eis. 3 s eingefroren, deine Aufgabe schließt sich.", "For 40 s: stand still for 3 s and the ice breaks. Frozen for 3 s, your task closes.").into(),
        Fx::Avalanche => say("In 30 s fallen drei Schneebälle auf dich. Jeder bremst dich 2 s lang.", "Three snowballs fall on you within 30 s. Each slows you for 2 s.").into(),
        Fx::FrozenPole => if imp { if german { format!("Nach deinem nächsten Kill klebst du 4 s fest ({r}).") } else { format!("After your next kill you are stuck for 4 s ({r}).") } }
            else if german { format!("Nach deiner nächsten erledigten Aufgabe klebst du 4 s fest ({r}).") } else { format!("After your next finished task you are stuck for 4 s ({r}).") },
    };
    text
}

fn make_card(t: &'static Treats) -> Option<()> {
    let h = now::hud()?;
    let root = GameObject::named(if cookie(t) { "CookieCard" } else { "TreatCard" });
    root.set_layer(hud::LAYER);
    root.transform().SetParent_Transform_Boolean(h.transform(), false);
    let art = card_sprite(t);
    let back = hud::picture("back", art.unwrap_or_else(hud::pixel), 300);
    back.transform().SetParent_Transform_Boolean(root.transform(), false);
    let icon = hud::picture("icon", kind_sprite(t, 0), 302);
    icon.transform().SetParent_Transform_Boolean(root.transform(), false);
    let title = hud::text(if cookie(t) { "CookieCardText" } else { "TreatCardText" })?;
    title.transform().SetParent_Transform_Boolean(root.transform(), false);
    title.set_alignment(TextAlignmentOptions::Left);
    title.rectTransform().set_pivot(v2(0.0, 0.5));
    let mut body = TextMeshPro::NULL;
    if art.is_some() {
        if let Some(b) = hud::text(if cookie(t) { "CookieCardBody" } else { "TreatCardBody" }) {
            b.transform().SetParent_Transform_Boolean(root.transform(), false);
            b.set_alignment(TextAlignmentOptions::TopLeft);
            b.rectTransform().set_pivot(v2(0.0, 1.0));
            b.set_sortingOrder(305);
            body = b;
        }
        title.set_alignment(TextAlignmentOptions::BottomLeft);
        title.set_sortingOrder(305);
    }
    let size = title.fontSize();
    fx(t, |s| s.card = Card { root: Gc::new(root), back: Gc::new(back), icon: Gc::new(icon), title: Gc::new(title), body: Gc::new(body), picture: art.is_some(), at: 0.0, text_base: size, icon_scale: 1.0, icon_on: true });
    Some(())
}
/// `name` None: just a title and a line (the shield).
fn show(t: &'static Treats, icon: Option<Sprite>, title: &str, name: Option<&str>, body: &str) {
    t.step("Treats", || {
        if fx(t, |s| s.card.root.live().is_none()) && make_card(t).is_none() { return; }
        let (root, sprite, title_text, body_text, picture) = fx(t, |s| (s.card.root.get(), s.card.icon.get(), s.card.title.get(), s.card.body.get(), s.card.picture));
        if let Some(i) = sprite.live() {
            if let Some(s) = icon.and_then(|s| s.live()) { i.set_sprite(s); }
            i.set_enabled(icon.is_some());
        }
        let Some(tt) = title_text.live() else { return };
        let has_body = body_text.live().is_some();
        match name {
            None => {
                tt.set_text(format!("<color=#FFB060>{title}</color>"));
                match body_text.live() { Some(b) => b.set_text(body), None if !body.is_empty() => tt.set_text(format!("<color=#FFB060>{title}</color>\n<size=48%>{body}</size>")), None => {} }
            }
            Some(n) if picture && has_body => {
                tt.set_text(format!("<size=62%><color=#FFB060>{title}</color></size>\n{n}"));
                if let Some(b) = body_text.live() { b.set_text(body); }
            }
            Some(n) => tt.set_text(format!("<size=55%><color=#FFB060>{title}</color></size>\n{n}\n<size=48%>{body}</size>")),
        }
        let at = engine::time();
        fx(t, |s| { s.card.at = at; s.card.icon_on = icon.is_some(); });
        // Candy and cookie cards share one place (as in C#): the new one replaces the other.
        for other in boxes::all().into_iter().filter(|o| o.kind() != t.kind()) { other.hide_card(); }
        if let Some(r) = root.live() { r.SetActive(true); }
        layout(t);
    });
}
/// The card after a bite.
#[allow(clippy::too_many_arguments)]
pub(crate) fn card(t: &'static Treats, kind: u8, kind_name: &str, shown: Fx, real: Fx, imp: bool, param: u8, extra: Option<String>, boot: bool) {
    let name = tinted(t, shown);
    let mut body = if shown.stand_in() {
        format!("{}{}: {}", say("wirkt wie ", "acts as "), tinted(t, real), line(t, real, imp, param))
    } else { line(t, real, imp, param) };
    if let Some(e) = extra.filter(|e| !e.is_empty()) { body = if matches!(real, Fx::Regurgitate | Fx::GuidingMint | Fx::SwapSweet) { e } else { format!("{body} {e}") }; }
    let icon = if boot { t.flavor.boot_picture(kind).unwrap_or_else(|| kind_sprite(t, 0)) } else { kind_sprite(t, if (kind as usize) < KINDS + 1 { kind } else { 0 }) };
    show(t, Some(icon), kind_name, Some(&name), &body);
}
/// Hot Chocolate took it.
pub(crate) fn blocked_card(t: &'static Treats, kind: u8, kind_name: &str, blocked: Fx, boot: bool) {
    let name = format!("<color=#{}><s>{}</s></color>  {}", hex(blocked.tint()), blocked.name(t.flavor.sweet()), tinted(t, Fx::HotChocolate));
    let icon = if boot { t.flavor.boot_picture(kind).unwrap_or_else(|| kind_sprite(t, 0)) } else { kind_sprite(t, if (kind as usize) < KINDS + 1 { kind } else { 0 }) };
    show(t, Some(icon), kind_name, Some(&name), "");
}
pub(crate) fn poison_card(t: &'static Treats) {
    let name = format!("<color=#B98CFF>{}</color>", say("Tödlich", "Deadly"));
    let body = if cookie(t) { say("Dieses Plätzchen war tödlich. Deine Leiche liegt dort, wo du gegessen hast.", "This one was deadly. Your body lies where you ate it.") }
        else { say("Diese Süßigkeit war tödlich. Deine Leiche liegt dort, wo du gegessen hast.", "This one was deadly. Your body lies where you ate it.") };
    show(t, Some(kind_sprite(t, POISON_KIND)), t.kind_name(POISON_KIND), Some(&name), body);
}
pub(crate) fn shield_flash(t: &'static Treats, what: Fx) {
    let color = if what == Fx::HardCandy { (1.0, 0.85, 0.4) } else { (0.7, 0.85, 1.0) };
    let until = engine::time() + 0.9;
    fx(t, |s| { s.flash_until = until; s.flash_color = color; });
    show(t, None, say("Gerettet", "Saved"), None, say("Ein Kill gegen dich ist gescheitert.", "A kill on you just failed."));
}

const PX_W: f32 = 640.0;
const PX_H: f32 = 200.0;
/// Places of the picture in the card's own pixels (640x200).
fn layout(t: &'static Treats) {
    let Some(cam) = hud::camera() else { return };
    let (back, icon, title, body, picture, base) = fx(t, |s| (s.card.back.get(), s.card.icon.get(), s.card.title.get(), s.card.body.get(), s.card.picture, s.card.text_base));
    let (Some(back), Some(icon)) = (back.live(), icon.live()) else { return };
    let top = cam.ViewportToWorldPoint(v3(0.5, 0.8, 10.0));
    let w = cam.orthographicSize() * cam.aspect();
    let scale = if picture {
        let cw = (3.9f32).min(w);
        let u = cw / PX_W;
        let (left, upper) = (top.x - cw / 2.0, top.y + PX_H * u / 2.0);
        let at = |px: f32, py: f32, z: f32| v3(left + px * u, upper - py * u, z);
        back.transform().set_position(v3(top.x, top.y, -60.0));
        back.transform().set_localScale(v3(cw, cw, 1.0));
        let sprite = icon.sprite().live();
        let pivot_up = sprite.filter(|s| s.rect().height > 0.0).map_or(0.0, |s| 0.5 - s.pivot().y / s.rect().height);
        icon.transform().set_position(at(110.0, 100.0 + pivot_up * 150.0, -61.0));
        let units = sprite.map_or(1.0, |s| s.bounds().extents.x * 2.0);
        const TS: f32 = 0.42;
        if let Some(x) = title.live() {
            x.transform().set_position(at(228.0, 70.0, -61.0));
            x.transform().set_localScale(v3(TS, TS, TS));
            x.rectTransform().set_pivot(v2(0.0, 0.0));
            x.rectTransform().set_sizeDelta(v2((600.0 - 228.0) * u / TS, (70.0 - 22.0) * u / TS));
            x.set_enableWordWrapping(false);
            x.set_enableAutoSizing(true);
            x.set_fontSizeMax(base * 1.15);
            x.set_fontSizeMin(base * 0.3);
        }
        if let Some(x) = body.live() {
            x.transform().set_position(at(228.0, 84.0, -61.0));
            x.transform().set_localScale(v3(TS, TS, TS));
            x.rectTransform().set_sizeDelta(v2((600.0 - 228.0) * u / TS, (172.0 - 84.0) * u / TS));
            x.set_enableWordWrapping(true);
            x.set_enableAutoSizing(true);
            x.set_fontSizeMax(base * 0.72);
            x.set_fontSizeMin(base * 0.22);
        }
        150.0 * u / units.max(0.01)
    } else {
        let (cw, ch) = ((7.2f32).min(w * 1.7), 1.25);
        let left = top.x - cw / 2.0;
        back.transform().set_position(v3(top.x, top.y, -60.0));
        back.transform().set_localScale(v3(cw, ch, 1.0));
        icon.transform().set_position(v3(left + 0.62, top.y, -61.0));
        if let Some(x) = title.live() {
            x.transform().set_position(v3(left + 1.25, top.y, -61.0));
            x.transform().set_localScale(v3(0.42, 0.42, 0.42));
            x.rectTransform().set_sizeDelta(v2((cw - 1.4) / 0.42, 3.0));
            x.set_enableWordWrapping(true);
        }
        0.95 / DRAWN_WIDTH
    };
    icon.transform().set_localScale(v3(scale, scale, scale));
    fx(t, |s| s.card.icon_scale = scale);
}
pub(crate) fn tick_card(t: &'static Treats) {
    let (root, back, icon, title, body, picture, at, on) = fx(t, |s| (s.card.root.get(), s.card.back.get(), s.card.icon.get(), s.card.title.get(), s.card.body.get(), s.card.picture, s.card.at, s.card.icon_on));
    let Some(root) = root.live().filter(|r| r.activeSelf()) else { return };
    let age = engine::time() - at;
    if age > POPUP_LIFE || Treats::in_meeting() { root.SetActive(false); return; }
    let a = (age / 0.25).clamp(0.0, 1.0) * (1.0 - ((age - (POPUP_LIFE - 0.8)) / 0.8).clamp(0.0, 1.0));
    layout(t);
    let pop = 1.0 + 0.12 * (1.0 - age / 0.25).max(0.0);
    if let Some(i) = icon.live() {
        let k = fx(t, |s| s.card.icon_scale) * pop;
        i.transform().set_localScale(v3(k, k, k));
        i.set_color(Color::new(1.0, 1.0, 1.0, a));
        i.set_enabled(on);
    }
    if let Some(b) = back.live() { b.set_color(if picture { Color::new(1.0, 1.0, 1.0, a) } else { Color::new(0.07, 0.04, 0.1, 0.82 * a) }); }
    if let Some(x) = title.live() { x.set_alpha(a); }
    if let Some(x) = body.live() { x.set_alpha(a); }
}

// ---------------------------------------------------------------------------------------------- hint and status list

/// One line in the upper half for two seconds. `secret`: hidden from streams and recordings (the trick of the impostors).
pub(crate) fn hint(t: &'static Treats, text: &str, secret: bool) {
    t.step("Treats", || {
        let (old, was) = fx(t, |s| (s.hint.get(), s.hint_secret));
        if old.live().is_some() && was != secret { destroy_go(old.gameObject()); fx(t, |s| s.hint = Gc::default()); }
        let h = fx(t, |s| s.hint.live()).or_else(|| {
            let h = hud::text(if secret { "TreatHintOwn" } else { "TreatHint" })?;
            h.set_alignment(TextAlignmentOptions::Center);
            h.rectTransform().set_pivot(v2(0.5, 0.5));
            h.rectTransform().set_sizeDelta(v2(10.0, 2.0));
            h.set_sortingOrder(305);
            if secret { common::stream::hide(h.gameObject()); }
            fx(t, |s| { s.hint = Gc::new(h); s.hint_secret = secret; });
            Some(h)
        });
        let Some(h) = h else { return };
        for other in boxes::all().into_iter().filter(|o| o.kind() != t.kind()) { other.hide_line(); }
        h.set_text(format!("<color=#FFB060>{text}</color>"));
        h.gameObject().SetActive(true);
        let now = engine::time();
        fx(t, |s| s.hint_at = now);
        tick_hint(t);
    });
}
pub(crate) fn hide_hint(t: &Treats) { let old = fx(t, |s| s.hint.get()); if let Some(o) = old.live() { o.gameObject().SetActive(false); } }
pub(crate) fn hide_card(t: &Treats) { let old = fx(t, |s| s.card.root.get()); if let Some(r) = old.live() { r.SetActive(false); } }
/// The line that stands there now (tests).
pub(crate) fn hint_shown(t: &Treats) -> String { fx(t, |s| s.hint.live()).filter(|h| h.gameObject().activeSelf()).map_or(String::new(), |h| h.text().to_string()) }
fn tick_hint(t: &'static Treats) {
    let (h, at) = fx(t, |s| (s.hint.get(), s.hint_at));
    let Some(h) = h.live().filter(|h| h.gameObject().activeSelf()) else { return };
    let age = engine::time() - at;
    let Some(cam) = hud::camera().filter(|_| age <= HINT_LIFE && !Treats::in_meeting()) else { h.gameObject().SetActive(false); return };
    // above a mini game it stays readable at the very top
    let y = if Minigame::Instance().alive() { 0.945 } else { 0.64 };
    let p = cam.ViewportToWorldPoint(v3(0.5, y, 10.0));
    h.transform().set_position(v3(p.x, p.y + 0.08 * (age / 0.3).clamp(0.0, 1.0), -62.0));
    h.transform().set_localScale(v3(0.62, 0.62, 0.62));
    h.set_alpha((age / 0.15).clamp(0.0, 1.0) * (1.0 - ((age - (HINT_LIFE - 0.6)) / 0.6).clamp(0.0, 1.0)));
}
/// The height of the status list, for the other box that stacks under it.
pub(crate) fn list_height(t: &Treats) -> f32 {
    fx(t, |s| s.status.live()).filter(|x| x.gameObject().activeInHierarchy() && !x.text().to_string().is_empty()).map_or(0.0, |x| x.renderedHeight() * x.transform().lossyScale().y)
}
fn hide_status(t: &Treats) { if let Some(x) = fx(t, |s| s.status.live()) { x.gameObject().SetActive(false); } }
fn tick_status(t: &'static Treats, mine: &[Active]) {
    if mine.is_empty() { return hide_status(t); }
    let Some(x) = fx(t, |s| s.status.live()).or_else(|| {
        let x = hud::text(if cookie(t) { "CookieStatus" } else { "TreatStatus" })?;
        x.set_alignment(TextAlignmentOptions::TopLeft);
        x.rectTransform().set_pivot(v2(0.0, 1.0));
        x.rectTransform().set_sizeDelta(v2(12.0, 6.0));
        fx(t, |s| { s.status = Gc::new(x); s.status_next = 0.0; });
        Some(x)
    }) else { return };
    let Some(cam) = hud::camera() else { return };
    // the candies stand under the cookies when both boxes are open
    let below = if cookie(t) { 0.0 } else { boxes::all().into_iter().filter(|o| o.kind() == 1).map(|o| o.list_height()).sum() };
    let p = cam.ViewportToWorldPoint(v3(0.012, 0.6, 10.0));
    x.transform().set_position(v3(p.x, p.y - below, -55.0));
    x.transform().set_localScale(v3(0.3, 0.3, 0.3));
    x.gameObject().SetActive(true);
    let now = engine::time();
    if now < fx(t, |s| s.status_next) { return; }
    fx(t, |s| s.status_next = now + 0.25);
    let german = de();
    let mut out = String::new();
    for a in mine {
        let left = if a.fx == Fx::SnowballPocket { format!("x{}", a.count) }
            else if a.round { if german { format!("{} M.", a.meetings) } else { format!("{} mtg", a.meetings) } }
            else if a.fx.meeting_bound() { say("Meeting", "meeting").into() }
            else { format!("{}s", a.left.max(0.0).ceil() as i32) };
        out.push_str(&format!("{} <color=#FFFFFFAA>{left}</color>\n", tinted(t, a.fx)));
    }
    if x.text().to_string() != out { x.set_text(out); }
}

// ---------------------------------------------------------------------------------------------- screen effects of the eater

pub(crate) fn any_body() -> bool { UObject::find_all::<DeadBody>(false).iter().any(|b| b.alive() && !b.Reported()) }
fn drop_arrow(t: &Treats) {
    if let Some(a) = fx(t, |s| s.mint.take()) { let g = a.arrow(); destroy_go(g); }
}
fn tick_arrow(t: &'static Treats, me: Option<PlayerControl>) {
    let Some(me) = me else { return drop_arrow(t) };
    let now = engine::time();
    if now >= fx(t, |s| s.mint_next) {
        fx(t, |s| s.mint_next = now + 0.5);
        let from = me.GetTruePosition();
        let best = UObject::find_all::<DeadBody>(false).iter().filter(|b| b.alive() && !b.Reported()).map(|b| b.transform().position())
            .min_by(|a, b| (a.xy() - from).magnitude().total_cmp(&(b.xy() - from).magnitude()));
        let Some(best) = best else { return drop_arrow(t) };
        fx(t, |s| s.mint_at = best);
    }
    let (arrow, at) = fx(t, |s| (s.mint.clone(), s.mint_at));
    let arrow = arrow.unwrap_or_else(|| { let a = Arrow::new(Color::rgb(0.55, 1.0, 0.75)); let b = a.clone(); fx(t, |s| s.mint = Some(b)); a });
    arrow.Update_Vector3_Nullable(at, &il2::host::Managed::NULL);
    arrow.arrow().SetActive(true);
}
/// Silhouettes of the players around, through the walls.
fn tick_echo(t: &'static Treats, me: Option<PlayerControl>) {
    let mut want = BTreeSet::new();
    if let Some(me) = me {
        let mat = fx(t, |s| s.silhouette.live()).or_else(|| {
            let shader = Shader::Find("GUI/Text Shader").live()?;
            let m = Material::new(shader);
            m.set_hideFlags(HideFlags(HideFlags::HideAndDontSave.0 | HideFlags::DontUnloadUnusedAsset.0));
            fx(t, |s| s.silhouette = Gc::new(m));
            Some(m)
        });
        let k = hud::per_world();
        let pulse = 0.5 + 0.15 * (engine::time() * 6.0).sin();
        for p in now::players() {
            if p.same(me) || !common::net::alive(p) || (p.GetTruePosition() - me.GetTruePosition()).magnitude() > 6.0 { continue; }
            let Some(body) = p.cosmetics().live().and_then(|c| Some(c.currentBodySprite()).filter(|b| !b.is_null())).and_then(|b| b.BodySprite().live()) else { continue };
            let Some(sprite) = body.sprite().live() else { continue };
            let Some((at, true)) = hud::on_screen(body.transform().position()) else { continue };
            let id = p.PlayerId();
            want.insert(id);
            let r = fx(t, |s| s.echoes.get(&id).cloned()).and_then(|g| g.live()).unwrap_or_else(|| {
                let r = hud::picture(&format!("echo{id}"), sprite, 190);
                common::stream::hide(r.gameObject());
                if let Some(m) = mat { r.set_material(m); }
                fx(t, |s| s.echoes.insert(id, Gc::new(r)));
                r
            });
            r.set_sprite(sprite);
            r.set_flipX(body.flipX());
            r.transform().set_position(at);
            let big = body.transform().lossyScale();
            r.transform().set_localScale(v3(big.x * k, big.y * k, big.z * k));
            r.set_color(if mat.is_some() { Color::new(0.75, 0.95, 1.0, pulse) } else { Color::new(0.3, 0.4, 0.5, pulse) });
            r.set_enabled(true);
        }
    }
    let gone: Vec<Gc<SpriteRenderer>> = fx(t, |s| {
        let ids: Vec<u8> = s.echoes.keys().copied().filter(|k| !want.contains(k)).collect();
        ids.into_iter().filter_map(|i| s.echoes.remove(&i)).collect()
    });
    for r in gone { destroy_r(r.get()); }
}
fn drop_blur(t: &Treats, keep_failed: bool) {
    let b = fx(t, |s| std::mem::take(&mut s.blur));
    destroy_r(b.first.get());
    destroy_r(b.second.get());
    destroy_go(b.cam.get());
    if let Some(r) = b.target.live() { r.Release(); UObject::Destroy(r); }
    if let Some(s) = b.sprite.live() { UObject::Destroy(s); }
    if let Some(p) = b.picture.live() { UObject::Destroy(p); }
    fx(t, |s| s.blur.failed = keep_failed && b.failed);
}
/// The picture of the world, a twelfth as sharp, lies over the world: twice, the second one drifting.
fn tick_blur(t: &'static Treats, want: bool) {
    let (failed, used) = fx(t, |s| (s.blur.failed, s.blur.first.live().is_some() || s.blur.target.live().is_some()));
    if !want || failed {
        if used || failed && !want { drop_blur(t, want); }
        return;
    }
    let r = guard(std::panic::AssertUnwindSafe(|| {
        let (Some(main), Some(ui)) = (Camera::main().live(), hud::camera()) else { return };
        let (w, h) = ((Screen::width() / 12).max(32), (Screen::height() / 12).max(18));
        let mut fresh = false;
        if fx(t, |s| s.blur.target.live()).is_none_or(|r| r.width() != w || r.height() != h) {
            drop_blur(t, false);
            fresh = true;
            let target = RenderTexture::new_Int32_Int32_Int32(w, h, 16);
            target.set_filterMode(FilterMode::Bilinear);
            let picture = Texture2D::new_Int32_Int32_TextureFormat_Boolean(w, h, TextureFormat::RGB24, false);
            picture.set_filterMode(FilterMode::Bilinear);
            picture.set_wrapMode(TextureWrapMode::Clamp);
            let sprite = crate::art::cut(picture, crate::art::whole(picture), v2(0.5, 0.5), h as f32 / (ui.orthographicSize() * 2.0));
            let first = hud::picture("TreatBlur", sprite, -1000);
            let second = hud::picture("TreatBlur2", sprite, -999);
            let go = GameObject::named("TreatBlurCam");
            UObject::DontDestroyOnLoad(go);
            go.add::<Camera>().set_enabled(false);
            fx(t, |s| s.blur = Blur { cam: Gc::new(go), target: Gc::new(target), picture: Gc::new(picture), sprite: Gc::new(sprite), first: Gc::new(first), second: Gc::new(second), failed: false });
        }
        let (go, target, picture, first, second) = fx(t, |s| (s.blur.cam.get(), s.blur.target.get(), s.blur.picture.get(), s.blur.first.get(), s.blur.second.get()));
        if fresh || Time::frameCount() & 1 == 0 {
            let cam: Camera = go.get();
            cam.CopyFrom(main);
            cam.set_targetTexture(target);
            cam.Render();
            let before = RenderTexture::active();
            RenderTexture::set_active(target);
            picture.ReadPixels_Rect_Int32_Int32_Boolean(Rect::new(0.0, 0.0, w as f32, h as f32), 0, 0, false);
            picture.Apply_Boolean(false);
            RenderTexture::set_active(before);
        }
        let c = ui.transform().position();
        let now = engine::time();
        first.transform().set_position(v3(c.x, c.y, -40.0));
        first.set_color(Color::new(1.0, 1.0, 1.0, 0.93));
        second.transform().set_position(v3(c.x + 0.12 * (now * 1.9).sin(), c.y + 0.07 * (now * 1.3).cos(), -40.5));
        second.set_color(Color::new(1.0, 1.0, 1.0, 0.4));
    }));
    if let Err(e) = r {
        fx(t, |s| s.blur.failed = true);
        t.warn(format!("blur failed: {e}"));
    }
}
fn tick_sway(t: &Treats, want: bool) {
    let swaying = fx(t, |s| s.swaying);
    if !want && !swaying { return; }
    let Some(main) = Camera::main().live() else { return };
    if !want {
        main.transform().set_localRotation(Quaternion::euler_z(0.0));
        return fx(t, |s| s.swaying = false);
    }
    fx(t, |s| s.swaying = true);
    let now = engine::time();
    main.transform().set_localRotation(Quaternion::euler_z(6.0 * (now * 1.3).sin() + 2.0 * (now * 3.1).sin()));
}
fn tick_mute(t: &Treats, want: bool) {
    let muted = fx(t, |s| s.muted);
    if want && muted.is_none() {
        let was = AudioListener::volume();
        AudioListener::set_volume(0.0);
        fx(t, |s| s.muted = Some(was));
    } else if let (false, Some(was)) = (want, muted) {
        AudioListener::set_volume(if was <= 0.001 { 1.0 } else { was });
        fx(t, |s| s.muted = None);
    }
}
pub(crate) fn unmute(t: &'static Treats) { tick_mute(t, false) }
/// The line the fake sabotage writes into the task list. `since`: seconds since the bite.
pub(crate) fn fake_sabotage(p1: u8, since: f32) -> String {
    let left = (30.0 - since).ceil().max(1.0) as i32;
    let german = de();
    match p1 {
        0 => format!("<color=#FF0000FF>{} {left} (0/2)</color>", if german { "Reaktorschmelze in" } else { "Reactor Meltdown in" }),
        1 => format!("<color=#FF0000FF>{} (0%)</color>", if german { "Licht reparieren" } else { "Fix Lights" }),
        2 => format!("<color=#FF0000FF>{} {left} (0/2)</color>", if german { "Sauerstoff erschöpft in" } else { "Oxygen depleted in" }),
        _ => format!("<color=#FF0000FF>{}</color>", if german { "Kommunikation sabotiert" } else { "Comms Sabotaged" }),
    }
}
fn tick_fake(t: &'static Treats, a: Option<Active>) {
    let since = a.map_or(0.0, |a| engine::time() - a.started);
    let red = a.is_some_and(|a| (a.p1 == 0 || a.p1 == 2) && since >= 2.0);
    let old = fx(t, |s| s.fake.live());
    if !red { if let Some(r) = old { r.set_enabled(false); } return; }
    let r = old.unwrap_or_else(|| { let r = hud::picture("TreatFakeAlarm", hud::pixel(), 150); fx(t, |s| s.fake = Gc::new(r)); r });
    hud::cover(r, -48.0);
    let s = (since * std::f32::consts::PI).sin();
    r.set_color(Color::new(1.0, 0.0, 0.0, if calm::on() { 0.1 } else { 0.28 } * s * s));
    r.set_enabled(true);
    let now = engine::time();
    if now >= fx(t, |s| s.fake_beep) {
        fx(t, |s| s.fake_beep = now + 1.0);
        hud::play(alarm(), 0.55, 0.0);
    }
}
fn tick_flash(t: &Treats) {
    let (until, color, r) = fx(t, |s| (s.flash_until, s.flash_color, s.flash.get()));
    let left = until - engine::time();
    if left <= 0.0 { if let Some(r) = r.live() { r.set_enabled(false); } return; }
    let r = r.live().unwrap_or_else(|| { let r = hud::picture("TreatFlash", hud::pixel(), 160); common::stream::hide(r.gameObject()); fx(t, |s| s.flash = Gc::new(r)); r });
    hud::cover(r, -49.0);
    r.set_color(Color::new(color.0, color.1, color.2, if calm::on() { 0.12 } else { 0.45 } * (left / 0.9)));
    r.set_enabled(true);
}

// ---------------------------------------------------------------------------------------------- what everybody sees

fn owners(t: &Treats, what: Fx) -> Vec<u8> { t.with(|s| s.active.iter().filter(|a| a.fx == what).map(|a| a.owner).collect()) }
/// `hide`: nobody shows now; `destroy`: the round is gone.
fn tick_glow(t: &'static Treats, hide: bool, destroy: bool) {
    let mut want = BTreeSet::new();
    if !hide {
        if let Some(me) = now::me() {
            let reach = guard(|| ShipStatus::Instance().MaxLightRadius() * GameOptionsManager::Instance().currentNormalGameOptions().CrewLightMod() * 1.2).map_or(6.0, |r| r.max(4.0));
            let k = hud::per_world();
            for id in owners(t, Fx::Glowing) {
                let Some(p) = now::player(id).filter(|p| common::net::alive(*p) && !p.inVent()) else { continue };
                if !p.same(me) && (p.GetTruePosition() - me.GetTruePosition()).magnitude() > reach { continue; }
                let feet = p.GetTruePosition();
                let Some((at, true)) = hud::on_screen(v3(feet.x, feet.y + 0.3, 0.0)) else { continue };
                want.insert(id);
                let r = fx(t, |s| s.glows.get(&id).cloned()).and_then(|g| g.live()).unwrap_or_else(|| {
                    let r = hud::picture(&format!("glow{id}"), hud::glow(), 185);
                    fx(t, |s| s.glows.insert(id, Gc::new(r)));
                    r
                });
                let big = 1.9 * k * (1.0 + 0.08 * (engine::time() * 3.0 + id as f32).sin());
                r.transform().set_position(at + v3(0.0, 0.0, 0.5));
                r.transform().set_localScale(v3(big, big, big));
                r.set_color(Color::new(0.75, 1.0, 0.45, 0.32));
                r.set_enabled(true);
            }
        }
    }
    let ids: Vec<u8> = fx(t, |s| s.glows.keys().copied().filter(|k| !want.contains(k)).collect());
    for id in ids {
        let keep = !destroy && t.has(id, Fx::Glowing);
        let r = fx(t, |s| if keep { s.glows.get(&id).cloned() } else { s.glows.remove(&id) });
        let Some(r) = r else { continue };
        if keep { if let Some(r) = r.live() { r.set_enabled(false); } } else { destroy_r(r.get()); }
    }
}
fn tick_crows(t: &'static Treats, hide: bool, destroy: bool) {
    let mut want = BTreeSet::new();
    if !hide {
        let now_t = engine::time();
        for id in owners(t, Fx::CrowCompany) {
            let Some(p) = now::player(id).filter(|p| common::net::alive(*p)) else { continue };
            want.insert(id);
            let birds = fx(t, |s| s.crows.get(&id).cloned()).filter(|l| l.first().is_some_and(|r| r.live().is_some())).unwrap_or_else(|| {
                let l: Vec<Gc<SpriteRenderer>> = (0..3).map(|_| { let go = GameObject::named("crow"); go.set_layer(11); Gc::new(go.add::<SpriteRenderer>()) }).collect();
                let c = l.clone();
                fx(t, |s| s.crows.insert(id, c));
                l
            });
            let feet = p.GetTruePosition();
            let z = p.transform().position().z - 0.5;
            for (i, r) in birds.iter().enumerate() {
                let Some(r) = r.live() else { continue };
                let i = i as f32;
                let angle = now_t * 1.8 + i * (std::f32::consts::TAU / 3.0);
                let radius = 0.62 + 0.08 * (now_t * 2.3 + i).sin();
                r.transform().set_position(v3(feet.x + angle.cos() * radius, feet.y + 1.05 + angle.sin() * radius * 0.35 + 0.06 * (now_t * 5.0 + i).sin(), z));
                r.set_sprite(crow((now_t * 7.0) as i32 + i as i32));
                r.set_flipX(angle.sin() > 0.0);
                r.set_color(Color::WHITE);
                r.set_enabled(!p.inVent());
            }
        }
    }
    let ids: Vec<u8> = fx(t, |s| s.crows.keys().copied().filter(|k| !want.contains(k)).collect());
    for id in ids {
        let keep = !destroy && t.has(id, Fx::CrowCompany);
        let l = fx(t, |s| if keep { s.crows.get(&id).cloned() } else { s.crows.remove(&id) });
        for r in l.into_iter().flatten() {
            if keep { if let Some(r) = r.live() { r.set_enabled(false); } } else { destroy_r(r.get()); }
        }
    }
}
/// Every 8 s, heard by whoever stands near.
fn tick_hiccups(t: &'static Treats, me: PlayerControl) {
    let now_t = engine::time();
    let due: Vec<(u32, u8)> = t.with(|s| s.active.iter().filter(|a| a.fx == Fx::Hiccups && now_t >= a.next).map(|a| (a.id, a.owner)).collect());
    for (aid, owner) in due {
        t.edit(aid, |a| a.next = now_t + 8.0);
        let Some(p) = now::player(owner).filter(|p| common::net::alive(*p)) else { continue };
        let (volume, pan) = if p.same(me) { (0.9, 0.0) } else {
            let d = p.GetTruePosition() - me.GetTruePosition();
            (0.9 * (1.0 - d.magnitude() / 7.0).clamp(0.0, 1.0), (d.x / 5.0).clamp(-1.0, 1.0))
        };
        if volume < 0.04 { continue; }
        hud::play(hic(t), volume, pan);
        t.info(format!("hic of player {owner} (volume {volume:.2})."));
    }
}

pub(crate) fn tick(t: &'static Treats, meeting: bool) {
    t.step("Treats", || tick_floor(t));
    tick_card(t);
    tick_hint(t);
    let me = now::me();
    let Some(me) = me.filter(|_| !meeting) else {
        hide_screen(t);
        tick_crows(t, true, false);
        tick_glow(t, true, false);
        return;
    };
    let mine = t.running_of(me.PlayerId());
    let has = |what: Fx| mine.iter().any(|a| a.fx == what);
    t.step("Treats", || tick_status(t, &mine));
    t.step("Treats", || tick_arrow(t, has(Fx::GuidingMint).then_some(me)));
    t.step("Treats", || tick_echo(t, has(Fx::EchoDrop).then_some(me)));
    tick_blur(t, has(Fx::Jinkies));
    t.step("Treats", || tick_sway(t, has(Fx::Nausea)));
    t.step("Treats", || tick_mute(t, has(Fx::Earmuffs)));
    t.step("Treats", || tick_fake(t, mine.iter().find(|a| a.fx == Fx::NothingQ).copied()));
    t.step("Treats", || tick_flash(t));
    t.step("Treats", || tick_crows(t, false, false));
    t.step("Treats", || tick_glow(t, false, false));
    t.step("Treats", || tick_hiccups(t, me));
}
pub(crate) fn on_end(t: &'static Treats, a: &Active) {
    if now::me().is_none_or(|m| m.PlayerId() != a.owner) { return; }
    match a.fx {
        Fx::Nausea => tick_sway(t, false),
        Fx::Earmuffs => tick_mute(t, false),
        Fx::Jinkies => drop_blur(t, false),
        _ => {}
    }
}
fn hide_screen(t: &'static Treats) {
    drop_arrow(t);
    tick_echo(t, None);
    tick_blur(t, false);
    tick_sway(t, false);
    tick_mute(t, false);
    hide_status(t);
    let (fake, flash) = fx(t, |s| (s.fake.get(), s.flash.get()));
    if let Some(r) = fake.live() { r.set_enabled(false); }
    if let Some(r) = flash.live() { r.set_enabled(false); }
}
pub(crate) fn clear(t: &'static Treats) {
    t.step("Treats", || hide_screen(t));
    drop_sweets(t);
    tick_crows(t, true, true);
    tick_glow(t, true, true);
    let (card, hint, puffs) = fx(t, |s| (std::mem::take(&mut s.card), std::mem::take(&mut s.hint), std::mem::take(&mut s.puffs)));
    destroy_go(card.root.get());
    if let Some(h) = hint.live() { h.gameObject().SetActive(false); }
    fx(t, |s| s.hint = hint);
    for (r, _, _) in puffs { destroy_r(r.get()); }
}

// ---------------------------------------------------------------------------------------------- sounds

fn kept_clip(slot: &'static MainCell<Held<AudioClip>>, make: impl FnOnce() -> AudioClip) -> AudioClip {
    slot.get().live().unwrap_or_else(|| { let c = make(); slot.set(c); c })
}
fn hic(t: &Treats) -> AudioClip {
    if let Some(c) = t.flavor.season().cue("hiccup").get().live() { return c; }
    static OWN: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    kept_clip(&OWN, || {
        let mut noise = Seeded::new(11);
        let mut ph = 0.0f64;
        hud::make_clip("treat_hic", 0.22, move |s, len| {
            let click = if s < 0.012 { (noise.unit() as f32 * 2.0 - 1.0) * (1.0 - s / 0.012) } else { 0.0 };
            let f = 330.0 + (720.0 - 330.0) * ((s - 0.01) / 0.09).clamp(0.0, 1.0);
            ph += std::f64::consts::TAU * f as f64 / 44100.0;
            let env = ((s - 0.008) / 0.01).clamp(0.0, 1.0) * ((len - s) / 0.12).clamp(0.0, 1.0) * (-s * 9.0).exp();
            let voice = (ph.sin() + 0.35 * (ph * 2.0).sin() + 0.15 * (ph * 3.0).sin()) as f32;
            0.8 * click + 0.55 * env * voice
        })
    })
}
pub(crate) fn munch(t: &'static Treats) { t.step("Treats", || hud::munch(t.flavor.season())); }
pub(crate) fn rustle(volume: f32) {
    static OWN: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    let c = kept_clip(&OWN, || {
        let mut noise = Seeded::new(5);
        let mut low = 0.0f32;
        hud::make_clip("treat_rustle", 0.35, move |s, len| {
            let env = (s / 0.02).clamp(0.0, 1.0) * ((len - s) / 0.12).clamp(0.0, 1.0) * (0.55 + 0.45 * (s * 95.0).sin());
            low += ((noise.unit() as f32 * 2.0 - 1.0) - low) * 0.7;
            0.45 * env * low
        })
    });
    hud::play(c, volume, 0.0);
}
pub(crate) fn crackle() {
    static OWN: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    let c = kept_clip(&OWN, || {
        let mut noise = Seeded::new(9);
        hud::make_clip("treat_crackle", 0.5, move |s, _| {
            let tick = if noise.unit() < 0.012 { 1.0 } else { 0.0 };
            let hiss = (noise.unit() as f32 * 2.0 - 1.0) * 0.15 * (-s * 6.0).exp();
            0.6 * tick + hiss
        })
    });
    hud::play(c, 0.7, 0.0);
}
fn alarm() -> AudioClip {
    if let Some(c) = guard(|| ShipStatus::Instance().live().and_then(|s| s.SabotageSound().live())).ok().flatten() { return c; }
    static OWN: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    kept_clip(&OWN, || {
        let mut ph = 0.0f64;
        hud::make_clip("treat_alarm", 0.5, move |s, len| {
            ph += std::f64::consts::TAU * if s < 0.25 { 880.0 } else { 660.0 } / 44100.0;
            let env = (s / 0.01).clamp(0.0, 1.0) * ((len - s) / 0.05).clamp(0.0, 1.0);
            0.35 * env * if ph.sin() > 0.0 { 1.0 } else { -1.0 }
        })
    })
}
