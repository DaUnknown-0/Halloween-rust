//! What one hears in the Amberhive: ten quiet sounds, each louder near what makes it, together never louder than `MOST`. Only on this computer, with its own switch.
use super::*;
use atlas_base::options::{SOUND, SOUND_VOLUME};

const MOST: f32 = 0.24;
const FLOODS: usize = 8;
/// How loud it is at `near` metres; not to be heard at `far`.
struct Voice { cue: Cue, near: f32, far: f32, gain: f32, at: RefCell<Vec<Vector2>>, level: Cell<f32>, written: Cell<f32>, from: Held<AudioSource> }
const fn voice(name: &'static str, near: f32, far: f32, gain: f32) -> Voice { Voice { cue: Cue::stored(&maps::STORE, name), near, far, gain, at: RefCell::new(Vec::new()), level: Cell::new(0.0), written: Cell::new(0.0), from: Held::new(AudioSource::NULL) } }
static VOICES: MainCell<[Voice; 10]> = MainCell::new([
    voice("amberhive_snd_hive_buzz", 0.0, 9.0, 0.032), voice("amberhive_snd_brood_buzz", 1.6, 7.0, 0.13), voice("amberhive_snd_honey_well", 2.5, 8.0, 0.15), voice("amberhive_snd_bellows", 1.5, 6.5, 0.13),
    voice("amberhive_snd_nectar_press", 1.5, 6.5, 0.12), voice("amberhive_snd_wax_foundry", 1.5, 6.5, 0.13), voice("amberhive_snd_mead_chimes", 1.0, 7.0, 0.06), voice("amberhive_snd_bridge_turn", 2.5, 8.0, 0.14),
    voice("amberhive_snd_honey_flood", 0.5, 6.0, 0.14), voice("amberhive_snd_nectar_chute", 0.0, 1.0, 0.12),
]);
static S: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
static F: Feature = Feature::new("hive sound", |d| d.hive.is_some(), built, || silence());
pub fn start() { place::add(&F) }
fn built() {
    let d = place::map();
    let Some(h) = &d.hive else { return };
    let mid = atlas_base::map::mid;
    // where it stands, or else its room
    let of = |kind: &str, rooms: &[&str]| -> Vec<Vector2> {
        let l: Vec<Vector2> = d.props.iter().filter(|p| p.kind == kind).map(|p| v2((p.foot.0 + p.foot.1) / 2.0, p.base)).collect();
        if l.is_empty() { d.rooms.iter().filter(|r| rooms.contains(&&*r.key)).map(|r| mid(&r.area)).collect() } else { l }
    };
    let brood = [of("queen_throne", &["queen"]), of("brood_cradle", &["nursery"])].concat();
    let all = [d.rooms.iter().map(|r| mid(&r.area)).chain([h.pit]).collect(), brood, vec![h.pit], of("bellows_big", &["bellows"]), of("nectar_press", &["wpress", "epress"]), of("wax_cauldron", &["foundry"]), vec![d.button], vec![h.pit]];
    for (v, at) in VOICES.iter().zip(all) { *v.at.borrow_mut() = at; }
    S.set(engine::time());
}
/// 1 at `near` and closer, 0 at `far`.
fn falloff(d: f32, near: f32, far: f32) -> f32 { 1.0 - atlas_base::figure::smooth(((d - near) / (far - near).max(0.01)).clamp(0.0, 1.0)) }
fn distance(p: Vector2, area: &[Vector2]) -> f32 {
    if area.len() < 3 { return f32::INFINITY; }
    if inside(area, p) { return 0.0; }
    (0..area.len()).map(|i| {
        let (a, edge) = (area[i], area[(i + 1) % area.len()] - area[i]);
        let u = if edge.sqr_magnitude() > 1e-5 { (dot(p - a, edge) / edge.sqr_magnitude()).clamp(0.0, 1.0) } else { 0.0 };
        (p - a - edge * u).magnitude()
    }).fold(f32::INFINITY, f32::min)
}
every_frame! { TICK @4; while { F.live() } {
    let now = engine::time();
    let dt = (now - S.replace(now)).clamp(0.0, 0.1);
    let volume = if SOUND.get() { SOUND_VOLUME.get().clamp(0, 100) as f32 / 100.0 } else { 0.0 };
    let runs = now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Started || c.NetworkMode() == NetworkModes::FreePlay);
    let Some(me) = frame::me().filter(|_| volume > 0.0 && runs && !frame::meeting()) else { return silence() };
    let d = place::map();
    let Some(h) = &d.hive else { return };
    for (i, v) in VOICES.iter().enumerate() {
        let near = match i {
            FLOODS => flood_now().map_or(0.0, |(z, l)| falloff(distance(me.at, &h.zones[z]), v.near, v.far) * l),
            9 => if chute::slides() { 1.0 } else { 0.0 },
            7 if !turning() => 0.0,
            _ => falloff(v.at.borrow().iter().map(|p| (*p - me.at).sqr_magnitude()).fold(f32::INFINITY, f32::min).sqrt(), v.near, v.far),
        };
        let (old, step) = (v.level.get(), dt * if i >= 7 { 0.6 } else { 0.18 });
        v.level.set(old + (v.gain * near - old).clamp(-step, step));
    }
    let sum: f32 = VOICES.iter().map(|v| v.level.get()).sum();
    let gain = volume * if sum > MOST { MOST / sum } else { 1.0 };
    for v in VOICES.iter() { v.write(v.level.get() * gain); }
} }
impl Voice {
    fn write(&'static self, volume: f32) {
        if volume <= 0.0005 { return self.stop(); }
        let mut s = self.from.get();
        // a new scene or another mod may have ended it
        if s.alive() && !s.isPlaying() { self.stop(); s = AudioSource::NULL; }
        if !s.alive() {
            self.cue.warm();
            if self.cue.ready().is_none() { return; }
            let Some(new) = self.cue.start(0.0, true) else { return };
            if let Some(m) = SoundManager::instance().live() { new.set_outputAudioMixerGroup(m.SfxChannel()); }
            new.set_spatialBlend(0.0);
            new.set_panStereo(0.0);
            new.set_priority(220);
            self.from.set(new);
            self.written.set(0.0);
            s = new;
        }
        if (volume - self.written.get()).abs() < 0.0002 { return; }
        self.written.set(volume);
        s.set_volume(volume);
    }
    fn stop(&self) { if self.from.replace(AudioSource::NULL).alive() { self.cue.stop(); } }
}
fn silence() { for v in VOICES.iter() { v.stop(); v.level.set(0.0); } }
pub fn state() -> String { let l: Vec<String> = VOICES.iter().filter(|v| v.from.get().alive()).map(|v| format!("{} {:.3}", &v.cue.name()[14..], v.written.get())).collect(); format!("sound {}", l.join(", ")) }

#[cfg(test)]
#[test]
fn near_and_far() {
    let q = [v2(0.0, 0.0), v2(4.0, 0.0), v2(4.0, 4.0), v2(0.0, 4.0)];
    assert_eq!((distance(v2(1.0, 1.0), &q), distance(v2(7.0, 2.0), &q), distance(v2(-3.0, -4.0), &q)), (0.0, 3.0, 5.0));
    assert_eq!((falloff(1.0, 1.5, 6.5), falloff(4.0, 1.5, 6.5), falloff(9.0, 1.5, 6.5)), (1.0, 0.5, 0.0));
}
