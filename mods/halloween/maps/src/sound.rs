//! The voices of the cemetery: the knell and the raven from the packages, else computed (C# SynthBell, SynthCaw); the rest is from Atlas.
use atlas_base::maps;
use common::assets::Cue;
use game::*;
use il2::prelude::*;
use kit::sound::Pcm;

pub static WHOOSH: Cue = Cue::stored(&maps::STORE, "sfx_whoosh");
pub static CLICK: Cue = Cue::stored(&maps::STORE, "sfx_click");
pub static OWL: Cue = Cue::stored(&maps::STORE, "sfx_owl");
il2::icall! { pub fn perlin(x: f32, y: f32) -> f32 = "UnityEngine.Mathf::PerlinNoise" }

const RATE: u32 = 44100;
static BELL: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
static CAW: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));

/// The death knell, also of the pentagram.
pub fn knell(volume: f32) { sound_of("knell", "ravenhollow_knell", &BELL, bell, volume) }
pub fn caw(volume: f32) { sound_of("crow", "ravenhollow_caw", &CAW, raven, volume) }

fn sound_of(recorded: &str, name: &str, own: &'static MainCell<Held<AudioClip>>, make: fn() -> Pcm, volume: f32) {
    let clip = hw_base::SEASON.cue(recorded).get().live().or_else(|| own.get().live()).unwrap_or_else(|| {
        let c = common::assets::clip(name, &make());
        own.set(c);
        c
    });
    season::hud::play(clip, volume, 0.0);
}

/// A big church bell (G2): hum, prime, minor third, fifth, nominal and overtones, each with its own decay, a short stroke of noise.
fn bell() -> Pcm {
    const F0: f32 = 98.0;
    #[rustfmt::skip]
    const PARTS: [(f32, f32, f32); 9] = [(0.5, 0.55, 0.9), (1.0, 0.75, 1.4), (1.19, 0.5, 2.0), (1.5, 0.35, 2.6), (2.0, 0.55, 3.2), (2.51, 0.22, 4.5), (2.99, 0.16, 5.5), (4.17, 0.1, 7.0), (5.43, 0.06, 9.0)];
    let n = (RATE as f32 * 4.2) as usize;
    let mut rnd = season::dice::Seeded::new(7);
    let (mut y, tau) = (0.0f32, core::f32::consts::TAU);
    let mut s: Vec<f32> = (0..n).map(|i| {
        let t = i as f32 / RATE as f32;
        let mut v: f32 = PARTS.iter().map(|&(r, a, d)| a * (-t * d).exp() * (tau * F0 * r * t).sin() * (1.0 + 0.04 * (tau * 1.3 * t).sin())).sum();
        if t < 0.03 {
            y += 0.3 * ((rnd.unit() * 2.0 - 1.0) as f32 - y);
            v += y * (1.0 - t / 0.03) * 1.5;
        }
        v * (t / 0.004).min(1.0)
    }).collect();
    let max = s.iter().fold(0.001f32, |m, v| m.max(v.abs()));
    for v in &mut s { *v = *v / max * 0.85; }
    Pcm { samples: s, channels: 1, rate: RATE }
}
/// Two rough "kraah": a saw with a falling pitch and noise, through a simple low pass.
fn raven() -> Pcm {
    const LEN: f32 = 0.36;
    let n = (RATE as f32 * 0.95) as usize;
    let mut rnd = season::dice::Seeded::new(11);
    let (mut phase, mut low) = (0.0f32, 0.0f32);
    let samples = (0..n).map(|i| {
        let t = i as f32 / RATE as f32;
        let local = if t < 0.38 { t } else { t - 0.5 };
        if t >= 0.38 && t < 0.5 || local < 0.0 || local > LEN { return 0.0; }
        let k = local / LEN;
        phase += (720.0 - 200.0 * k) / RATE as f32;
        let raw = (2.0 * (phase - phase.floor()) - 1.0) * 0.7 + (rnd.unit() * 2.0 - 1.0) as f32 * 0.45;
        low += 0.35 * (raw - low);
        let env = (core::f32::consts::PI * (k * 1.3).min(1.0)).sin() * (1.0 - 0.3 * k);
        (raw * 0.4 + low * 0.6) * env * 0.6
    }).collect();
    Pcm { samples, channels: 1, rate: RATE }
}
