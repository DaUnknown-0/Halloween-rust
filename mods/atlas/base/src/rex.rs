//! The rex of the museum, as far as others know him: the sabotage (package `worlds`) says how he is, the two games that send him to sleep (`rexmusic` and
//! `rexlight`, package `mechanics`) say what the player does.
//! ```ignore
//! if !rex::now().awake { leave }
//! rex::input(rex::MUSIC, turning > rex::CRANK.0 && turning < rex::CRANK.1);   // in every frame, false when the window closes
//! rex::note(0.55, 1.0);
//! ```
use crate::maps;
use common::assets;
use game::*;
use il2::prelude::*;

pub const MUSIC: u8 = 0;
pub const LIGHT: u8 = 1;
/// Between these two the crank of the music box turns in time.
pub const CRANK: (f32, f32) = (0.75, 1.35);
/// So many degrees beside the stars still count.
pub const AIM: f32 = 9.0;
#[derive(Clone, Copy, Default)]
pub struct Rex {
    pub awake: bool,
    /// 0 to 100: then he sleeps.
    pub sleep: f32,
    /// Seconds until the impostors have won.
    pub left: f32,
    /// How often he has roared in this round.
    pub roars: i32,
    /// 0 to 1 before he roars.
    pub warn: f32,
    pub music: bool, pub light: bool,
}
struct State { rex: Cell<Rex>, input: [Cell<bool>; 2], next: Cell<usize>, notes: RefCell<Vec<Gc<AudioClip>>> }
static S: MainCell<State> = MainCell::new(State { rex: Cell::new(Rex { awake: false, sleep: 0.0, left: 0.0, roars: 0, warn: 0.0, music: false, light: false }), input: [const { Cell::new(false) }; 2], next: Cell::new(0), notes: RefCell::new(Vec::new()) });
pub fn now() -> Rex { S.rex.get() }
pub fn set(r: Rex) { S.rex.set(r) }
/// The player does the right thing at this station. While he does it at the music box, he hears his own melody.
pub fn input(station: u8, on: bool) { S.input[station as usize].set(on) }
pub fn mine(station: u8) -> bool { S.input[station as usize].get() }

const MELODY: &[u8] = b"224224247655412311231365467007534203454007534203210";
/// The next note of the lullaby.
pub fn note(volume: f32, pitch: f32) {
    if volume <= 0.01 { return; }
    if S.notes.borrow().iter().any(|n| !n.alive()) || S.notes.borrow().is_empty() { tune(); }
    let n = (MELODY[S.next.replace((S.next.get() + 1) % MELODY.len())] - b'0') as usize;
    let (Some(c), Some(m)) = (S.notes.borrow().get(n).map(|c| c.get()), SoundManager::instance().live()) else { return };
    if let Some(s) = m.PlaySound(c, false, volume, AudioMixerGroup::NULL).live() { s.set_pitch(pitch); }
}
/// One tone recorded, eight played: each its own clip, so that they ring into each other.
fn tune() {
    let Some(p) = maps::STORE.path("sfx_musicbox.ogg").and_then(|p| std::fs::read(p).ok()).and_then(|b| ::kit::sound::ogg(&b).ok()) else { return };
    let rate = p.rate as f32;
    let mut p = p;
    *S.notes.borrow_mut() = [261.63, 293.66, 329.63, 349.23, 392.0, 440.0, 493.88, 523.25].iter().enumerate().map(|(i, hz)| { p.rate = (rate * hz * 2.0 / 880.0).round() as u32; Gc::new(assets::clip(&format!("atlas_musicbox_{i}"), &p)) }).collect();
}
/// When his map goes.
pub fn reset() {
    S.rex.set(Rex::default());
    S.input.iter().for_each(|i| i.set(false));
    for n in S.notes.take() { if n.alive() { UObject::Destroy(n.get()); } }
}
