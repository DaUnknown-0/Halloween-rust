//! What one hears all the time in museum, forest and carnival: a bed for each, rain, a fire, and now and then an owl or a clock.
use crate::between::{weather, Weather};
use crate::{air, blaze};
use atlas_base::prelude::*;
use il2::task;

/// A sound that goes on and on and gets louder and quieter slowly.
pub struct Bed { cue: Cue, from: Held<AudioSource>, loud: Cell<f32>, rate: f32 }
impl Bed {
    pub const fn new(name: &'static str, rate: f32) -> Self { Bed { cue: Cue::stored(&maps::STORE, name), from: Held::new(AudioSource::NULL), loud: Cell::new(0.0), rate } }
    /// How loud it should be; again in the next frame when it says true: it is not there yet. It is only read when it is wanted for the first time.
    pub fn aim(&'static self, want: f32, dt: f32) -> bool {
        if !self.from.get().alive() {
            if want <= 0.001 { return false; }
            self.cue.warm();
            if self.cue.ready().is_none() { return false; }
            let Some(s) = self.cue.start(0.0, true) else { return false };
            self.from.set(s);
            self.loud.set(0.0);
        }
        let (old, step) = (self.loud.get(), self.rate * dt);
        if old == want { return false; }
        self.loud.set(old + (want - old).clamp(-step, step));
        self.from.get().set_volume(self.loud.get());
        true
    }
    pub fn stop(&self) { if self.from.replace(AudioSource::NULL).alive() { self.cue.stop(); } self.loud.set(0.0); }
}
const RATE: f32 = 0.35;
static BEDS: MainCell<[Bed; 3]> = MainCell::new([Bed::new("sfx_museum_bed", RATE), Bed::new("sfx_wald_bed", RATE), Bed::new("sfx_park_bed", RATE)]);
static RAIN: MainCell<Bed> = MainCell::new(Bed::new("sfx_rain", RATE));
static FIRE: MainCell<Bed> = MainCell::new(Bed::new("sfx_fire", RATE));
static OWL: Cue = Cue::stored(&maps::STORE, "sfx_owl");
static TWIG: Cue = Cue::stored(&maps::STORE, "sfx_twig");
static CREAK: Cue = Cue::stored(&maps::STORE, "sfx_creak");
static CLOCK: Cue = Cue::stored(&maps::STORE, "sfx_clock");
static CHIME: Cue = Cue::stored(&maps::STORE, "sfx_chime");
static THUNDER: Cue = Cue::stored(&maps::STORE, "sfx_thunder");
struct State { which: Cell<usize>, next: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { which: Cell::new(0), next: Cell::new(0.0) });
static F: Feature = Feature::new("ambience", |d| d.built_in, || {
    let which = match &*place::map().key { "wald" => 1, "park" => 2, _ => 0 };
    S.which.set(which);
    S.next.set(engine::time() + air::any(14.0, 30.0));
    for c in [[&CREAK, &CLOCK].as_slice(), &[&OWL, &TWIG, &THUNDER], &[&CREAK, &CHIME]][which] { c.warm(); }
}, || { for b in BEDS.iter() { b.stop(); } RAIN.stop(); FIRE.stop(); });
pub fn start() { place::add(&F) }

every_frame! { TICK @8; while { F.live() } {
    let (dt, quiet, which, w) = (engine::delta_time(), frame::meeting(), S.which.get(), weather());
    let or_quiet = |v: f32| if quiet { 0.0 } else { v };
    let bed = BEDS[which].aim(or_quiet([0.28, 0.35, 0.3][which]), dt);
    let rain = RAIN.aim(or_quiet(match w { Weather::Storm => 0.55, Weather::Rain => 0.4, _ => 0.0 }), dt);
    let fire = FIRE.aim(or_quiet(blaze::middle().map_or(0.0, |at| air::volume(at, 0.45, 0.05, 18.0))), dt);
    if bed || rain || fire { stay(); }
    let now = engine::time();
    if quiet || now < S.next.get() { return; }
    S.next.set(now + air::any(14.0, 30.0));
    match which {
        1 => if w != Weather::Storm { if air::chance(0.6) { &OWL } else { &TWIG }.play(0.3) },
        2 => if air::chance(0.5) { &CREAK } else { &CHIME }.play(0.12),
        _ => if air::chance(0.5) { &CREAK } else { &CLOCK }.play(0.22),
    }
} }
/// Light is faster.
pub fn thunder(at: Vector2) {
    let far = frame::me().map_or(10.0, |m| (m.at - at).magnitude());
    task::spawn_while(|| F.live(), async move { task::wait((far * 0.06).clamp(0.1, 2.5)).await; THUNDER.play(air::lerp(0.9, 0.35, (far / 30.0).min(1.0))); });
}
