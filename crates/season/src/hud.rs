//! Things in front of the picture: sprites that stand where something in the world is, lines of text, one hint at a time, sounds out of a formula.
//! What only this player may see belongs through `common::stream::hide`.
use crate::prelude::*;
use common::season::LINE;
use common::ui::Kept;

/// Sprites and texts of the hud lie on layer 5, in units of its own camera.
pub const LAYER: i32 = 5;
pub fn camera() -> Option<Camera> { now::hud().and_then(|h| h.UICamera().live()) }
/// Where a place in the world stands on the hud, and whether it is on the screen at all.
pub fn on_screen(world: Vector3) -> Option<(Vector3, bool)> {
    let (main, ui) = (Camera::main().live()?, camera()?);
    let at = main.WorldToViewportPoint(world);
    let p = ui.ViewportToWorldPoint(v3(at.x, at.y, 10.0));
    Some((p.with_z(-50.0), at.x > -0.1 && at.x < 1.1 && at.y > -0.1 && at.y < 1.1))
}
/// One unit of the world in units of the hud.
pub fn per_world() -> f32 { match (Camera::main().live(), camera()) { (Some(m), Some(u)) if m.orthographicSize() > 0.0 => u.orthographicSize() / m.orthographicSize(), _ => 1.0 } }
/// A picture on the hud that outlives the round; its position is set in the world of the hud's camera.
pub fn picture(name: &str, s: Sprite, order: i32) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(LAYER);
    UObject::DontDestroyOnLoad(go);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    r.set_sortingOrder(order);
    r
}
/// Stretches a sprite of one unit over the whole screen.
pub fn cover(r: SpriteRenderer, z: f32) {
    let Some(c) = camera().filter(|_| r.alive()) else { return };
    let p = c.transform().position();
    r.transform().set_position(p.with_z(z));
    let h = c.orthographicSize() * 2.2;
    r.transform().set_localScale(v3(h * c.aspect() * 1.05, h, 1.0));
}
/// A text in the look of the numbers on the kill button, a child of the hud.
pub fn text(name: &str) -> Option<TextMeshPro> {
    let hud = now::hud()?;
    let t = game::instantiate(hud.KillButton().live()?.cooldownTimerText().live()?, hud.transform());
    t.gameObject().set_name(name);
    t.set_enableWordWrapping(false);
    t.set_richText(true);
    t.gameObject().SetActive(true);
    Some(t)
}
static DRAWN: Kept = Kept::new();
/// One unit wide, white, soft to the edge.
pub fn glow() -> Sprite { DRAWN.or(0, || centered(common::ui::paint(96, 96, |x, y| (1.0 - (x / 48.0 - 1.0).hypot(y / 48.0 - 1.0)).max(0.0).powi(2)), 96.0)) }
/// One white unit.
pub fn pixel() -> Sprite { DRAWN.or(1, || centered(common::ui::paint(4, 4, |_, _| 1.0), 4.0)) }
fn centered(t: Texture2D, ppu: f32) -> Sprite { crate::art::cut(t, crate::art::whole(t), v2(0.5, 0.5), ppu) }

static HINT: MainCell<(Held<TextMeshPro>, Cell<f32>)> = MainCell::new((Held::new(TextMeshPro::NULL), Cell::new(-100.0)));
const HINT_LIFE: f32 = 2.2;
/// One line in the upper half for two seconds, rich text. The next one replaces it.
pub fn hint(line: &str) {
    let t = HINT.0.get().live().or_else(|| {
        let t = text("SeasonHint")?;
        t.set_alignment(TextAlignmentOptions::Center);
        t.rectTransform().set_pivot(v2(0.5, 0.5));
        t.rectTransform().set_sizeDelta(v2(10.0, 2.0));
        t.set_sortingOrder(305);
        HINT.0.set(t);
        Some(t)
    });
    let Some(t) = t else { return };
    t.set_text(format!("<color=#FFB060>{line}</color>"));
    t.gameObject().SetActive(true);
    HINT.1.set(engine::time());
    LINE.hold(engine::frame_count());
    hint_step();
}
/// The line that stands there now, for tests.
pub fn hint_shown() -> String { HINT.0.get().live().filter(|t| engine::active_self(t.gameObject())).map_or(String::new(), |t| t.text().to_string()) }
fn hint_step() {
    let Some(l) = HINT.0.get().live() else { return };
    let t = engine::time() - HINT.1.get();
    let Some(c) = camera().filter(|_| (0.0..=HINT_LIFE).contains(&t) && !now::meeting_or_exile() && LINE.mine()) else { l.gameObject().SetActive(false); HINT.1.set(-100.0); return };
    let at = c.ViewportToWorldPoint(v3(0.5, 0.64, 10.0));
    l.transform().set_position(v3(at.x, at.y + 0.08 * (t / 0.3).min(1.0), -62.0));
    l.transform().set_localScale(v3(0.62, 0.62, 0.62));
    l.set_alpha((t / 0.15).min(1.0) * (1.0 - ((t - (HINT_LIFE - 0.6)) / 0.6).clamp(0.0, 1.0)));
}
every_frame! { HINTS; when { crate::any() } while { HINT.1.get() >= 0.0 } { hint_step(); } }

/// A sound out of a formula: second, length of the whole, -1..1. Kept for the session by the caller.
pub fn make_clip(name: &str, seconds: f32, mut f: impl FnMut(f32, f32) -> f32) -> AudioClip {
    const RATE: u32 = 44100;
    let samples = (0..(RATE as f32 * seconds) as usize).map(|i| f(i as f32 / RATE as f32, seconds).clamp(-1.0, 1.0)).collect();
    common::assets::clip(name, &common::assets::Pcm { samples, channels: 1, rate: RATE })
}
/// `pan` -1 left, 1 right.
pub fn play(clip: AudioClip, volume: f32, pan: f32) {
    if !clip.alive() || !Constants::ShouldPlaySfx() { return; }
    let Some(m) = SoundManager::instance().live() else { return };
    if let Some(s) = m.PlaySound(clip, false, volume, AudioMixerGroup::NULL).live() { s.set_panStereo(pan); }
}
/// How a chewing player sounds: "munch_treat" of the packages, or drawn from noise.
pub fn munch(s: &Season) {
    static OWN: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    let c = s.cue("munch_treat").get().live().or_else(|| OWN.get().live()).unwrap_or_else(|| {
        let (mut seed, mut low) = (3u32, 0.0f32);
        let c = make_clip("treat_munch", 0.45, |t, _| {
            let e: f32 = [0.0, 0.13, 0.27].into_iter().filter(|s| t >= *s).map(|s| (-(t - s) * 38.0).exp()).sum();
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            low += ((seed >> 8) as f32 / 8_388_607.5 - 1.0 - low) * 0.45;
            0.7 * e * low
        });
        OWN.set(c);
        c
    });
    play(c, 0.8, 0.0);
}
