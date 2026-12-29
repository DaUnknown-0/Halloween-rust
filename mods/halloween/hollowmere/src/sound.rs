//! The sounds of Atlas the manor uses.
use atlas_base::maps;
use common::assets::Cue;

macro_rules! cues { ($($n:ident $f:literal)*) => { $(pub static $n: Cue = Cue::stored(&maps::STORE, $f);)* } }
cues! { CLICK "sfx_click" CLACK "sfx_clack" THUD "sfx_thud" SPLASH "sfx_splash" DING "sfx_ding" POP "sfx_pop" RUSH "sfx_rush" CHIME "sfx_chime" WHOOSH "sfx_whoosh" CREAK "sfx_creak" SLAM "sfx_slam" BOOM "sfx_boom" GRIND "sfx_grind" CLOCK "sfx_clock" }

use game::*;
use il2::prelude::*;
use ::kit::sound::Pcm;

/// The folder of the mod in the BepInEx config folder (lists, own sounds).
pub fn config_dir() -> std::path::PathBuf { il2::host::path(il2::host::Dir::Config).join("UnknownsHalloween") }

/// 16 bit PCM of a wav file.
pub fn wav(d: &[u8]) -> Option<Pcm> {
    if d.len() < 44 { return None; }
    let word = |at: usize| u16::from_le_bytes([d[at], d[at + 1]]);
    let dword = |at: usize| u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]);
    let (channels, rate, bits) = (word(22), dword(24), word(34));
    let mut pos = 12;
    while pos + 8 <= d.len() {
        let len = dword(pos + 4) as usize;
        if &d[pos..pos + 4] == b"data" { pos += 8; break; }
        pos += 8 + len;
    }
    if bits != 16 || channels == 0 || pos >= d.len() { return None; }
    let samples = d[pos..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
    Some(Pcm { samples, channels: channels as u8, rate })
}

/// The voice of a being: an own file in the config folder, else the one of the packages.
pub fn summon_pcm(key: &str) -> Option<Pcm> {
    let dir = config_dir().join("sounds");
    let own = |ext: &str| std::fs::read(dir.join(format!("summon_{key}.{ext}"))).ok();
    if let Some(p) = own("wav").and_then(|d| wav(&d)) { info!("[Halloween/Villa] summon sound {key}: own file"); return Some(p); }
    if let Some(p) = own("ogg").and_then(|d| ::kit::sound::ogg(&d).ok()) { info!("[Halloween/Villa] summon sound {key}: own file"); return Some(p); }
    crate::res::read(&format!("hw2026.villa_summon.summon_{key}.wav")).and_then(|d| wav(&d))
}

static CLIPS: MainCell<RefCell<Vec<(String, Gc<AudioClip>)>>> = MainCell::new(RefCell::new(Vec::new()));
/// A clip made once per session. NULL while it cannot be made (the package is not here yet).
pub fn clip(name: &str, make: impl FnOnce() -> Option<Pcm>) -> AudioClip {
    if let Some(c) = CLIPS.borrow().iter().find(|c| c.0 == name).map(|c| c.1.get()).filter(|c| c.alive()) { return c; }
    let Some(p) = make() else { return AudioClip::NULL };
    let c = common::assets::clip(name, &p);
    let mut l = CLIPS.borrow_mut();
    l.retain(|c| c.0 != name);
    l.push((name.to_string(), Gc::new(c)));
    c
}

/// A small noise source for synthesized sounds.
pub struct Noise(u32);
impl Noise {
    pub fn new(seed: u32) -> Self { Noise(seed.wrapping_mul(0x9E37_79B9) | 1) }
    /// 0 .. 1
    pub fn value(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / (1u32 << 24) as f32 }
    /// -1 .. 1
    pub fn signed(&mut self) -> f32 { self.value() * 2.0 - 1.0 }
}
/// 44.1 kHz mono from a function of (time, length).
pub fn synth(len: f32, mut f: impl FnMut(f32, f32) -> f32) -> Pcm {
    const RATE: u32 = 44100;
    let n = (RATE as f32 * len) as usize;
    Pcm { samples: (0..n).map(|i| f(i as f32 / RATE as f32, len).clamp(-1.0, 1.0)).collect(), channels: 1, rate: RATE }
}
