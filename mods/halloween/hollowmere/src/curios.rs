//! The phonograph and the radio (C# HollowmereWorld.Curios, sounds made here) and the tape recorder of the nursery
//! (HollowmereWorld.Nursery): once per round, the host decides, everyone hears it.
use crate::radio_mic as mic;
use crate::sound::{self, Noise};
use crate::net;
use atlas_base::uses::Spot;
use atlas_base::{props, uses};
use atlas_base::prelude::*;
use std::rc::Rc;

const SUB_CURIO: u8 = 41;
const SUB_TAPE_REQUEST: u8 = 44;
const SUB_TAPE_PLAY: u8 = 45;
const SUB_TAPE_ROUND: u8 = 46;
const REACH: f32 = 1.0;
const COOLDOWN: f32 = 20.0;
const TAPE_COOLDOWN: f32 = 30.0;
const TAPE_REACH: f32 = 1.10;
const PHONOGRAPH: Vector2 = v2(22.0 - 17.0, 14.0 - 6.8);

struct Tape { at: Vector2, spot: Spot, round: Cell<u32>, used: Cell<bool>, was_meeting: Cell<bool>, ready_at: Cell<f32>, audio: Cell<AudioSource> }
struct Room { phonograph: Spot, radio: Spot, ready: Cell<f32>, tape: Option<Tape> }
static S: MainCell<RefCell<Option<Rc<Room>>>> = MainCell::new(RefCell::new(None));
fn room() -> Option<Rc<Room>> { S.borrow().clone() }

pub fn start() {
    mic::start();
    net::on(SUB_CURIO, curio_told);
    for s in [SUB_TAPE_REQUEST, SUB_TAPE_PLAY, SUB_TAPE_ROUND] { net::on(s, tape_told); }
}

pub fn build() {
    mic::reset();
    let radio = uses::spot(mic::SPOT, REACH, "TUNE", "task_villa_btn_secret.png", radio_pressed);
    let phonograph = uses::spot(PHONOGRAPH, REACH, "PLAY", "task_villa_btn_secret.png", || curio(0));
    let tape = props::of_kind("nursery_tonband").first().map(|p| {
        let at = p.2 + v2(0.0, 0.44);
        info!("[Halloween/Villa] tape recorder at {:.2}/{:.2}", at.x, at.y);
        let spot = uses::spot(at, TAPE_REACH, "PLAY TAPE", "task_villa_btn_secret.png", request_tape);
        Tape { at, spot, round: Cell::new(0), used: Cell::new(false), was_meeting: Cell::new(false), ready_at: Cell::new(0.0), audio: Cell::new(AudioSource::NULL) }
    });
    *S.borrow_mut() = Some(Rc::new(Room { phonograph, radio, ready: Cell::new(0.0), tape }));
}
pub fn gone() {
    mic::reset();
    let Some(r) = S.borrow_mut().take() else { return };
    r.phonograph.remove();
    r.radio.remove();
    if let Some(t) = &r.tape { t.spot.remove(); }
}

pub fn tick() {
    mic::tick();
    let Some(r) = room() else { return };
    let now = engine::time();
    let me = now::me().filter(|m| now::data(*m).is_some_and(|d| !d.IsDead()));
    let ready = now >= r.ready.get();
    let wait = || format!("WAIT {}", (r.ready.get() - now).ceil() as i32);
    r.phonograph.on(me.is_some());
    r.phonograph.ready(ready);
    r.phonograph.label(&if ready { "PLAY".to_string() } else { wait() });
    let may = me.is_some_and(mic::may_use);
    r.radio.on(me.is_some());
    // while recording the button stays wherever one walks
    let recording = may.then(mic::recording_left).flatten();
    r.radio.radius(if recording.is_some() { 1000.0 } else { REACH });
    if let Some(left) = recording {
        r.radio.ready(false);
        r.radio.label(&format!("REC {left}"));
    } else if may {
        let w = mic::wait();
        r.radio.ready(w.is_none());
        r.radio.label(&w.map_or_else(|| "SPEAK".to_string(), |s| format!("WAIT {s}")));
    } else {
        r.radio.ready(ready);
        r.radio.label(&if ready { "TUNE".to_string() } else { wait() });
    }
    if let Some(t) = &r.tape { tape_tick(t); }
}

fn radio_pressed() {
    if now::me().is_some_and(mic::may_use) { mic::start_recording(); } else { curio(1); }
}
fn curio(what: u8) {
    let Some(r) = room() else { return };
    if engine::time() < r.ready.get() { return; }
    r.ready.set(engine::time() + COOLDOWN);
    let variant = Random::Range_Int32_Int32(0, 3) as u8;
    net::tell(SUB_CURIO, |w| { w.Write_Byte(what); w.Write_Byte(variant); });
    play_curio(what, variant);
}
fn curio_told(_: u8, r: MessageReader, _: PlayerControl) {
    let (what, variant) = (r.ReadByte(), r.ReadByte());
    if what <= 1 && variant <= 2 { play_curio(what, variant); }
}
fn play_curio(what: u8, variant: u8) {
    let at = if what == 0 { PHONOGRAPH } else { mic::SPOT };
    let vol = frame::me().map_or(1.0, |m| (1.1 - (m.at - at).magnitude() / 14.0).clamp(0.0, 1.0));
    if vol <= 0.05 { return; }
    let v = variant as usize;
    let clip = if what == 0 { sound::clip(&format!("phono{v}"), || Some(phonograph(v))) } else { sound::clip(&format!("radio{v}"), || Some(radio(v))) };
    if clip.alive() { common::assets::play(clip, vol); }
    info!("[Halloween/Villa] {} played, variant {v}", if what == 0 { "phonograph" } else { "radio" });
}

fn phonograph(v: usize) -> ::kit::sound::Pcm {
    let tune: &[(i32, f32)] = match v {
        0 => &[(12, 1.0), (15, 1.0), (19, 1.0), (24, 2.0), (22, 1.0), (19, 1.0), (15, 2.0), (17, 1.0), (14, 1.0), (12, 3.0)],
        1 => &[(7, 1.0), (12, 1.0), (12, 1.0), (11, 1.0), (14, 1.0), (14, 1.0), (12, 1.0), (16, 1.0), (16, 1.0), (14, 3.0)],
        _ => &[(0, 1.5), (0, 0.5), (0, 1.0), (3, 1.5), (2, 0.5), (2, 1.0), (0, 1.0), (-1, 1.0), (0, 3.0)],
    };
    let beat = match v { 0 => 0.28, 1 => 0.32, _ => 0.5 };
    let len = tune.iter().map(|n| n.1 * beat).sum::<f32>() + 1.2;
    let mut noise = Noise::new(40 + v as u32);
    let mut at = 0.4;
    let starts: Vec<(f32, f32, f32)> = tune.iter().map(|&(semi, beats)| {
        let n = (at, 220.0 * 2f32.powf(semi as f32 / 12.0), beats * beat);
        at += beats * beat;
        n
    }).collect();
    const TAU: f32 = core::f32::consts::TAU;
    sound::synth(len, move |t, l| {
        let mut s = 0.0;
        for &(start, f, d) in &starts {
            let u = t - start;
            if u < 0.0 || u > d + 0.9 { continue; }
            let env = (-u * if v == 0 { 3.5 } else { 2.2 }).exp() * (u / 0.005).clamp(0.0, 1.0);
            s += env * ((TAU * f * u).sin() + 0.3 * (2.0 * TAU * f * u).sin() + if v == 0 { 0.2 * (3.05 * TAU * f * u).sin() } else { 0.0 });
        }
        let wow = 1.0 + 0.004 * (TAU * 0.55 * t).sin();
        let crackle = if noise.value() > 0.9993 { noise.signed() * 0.8 } else { 0.0 };
        let hiss = noise.signed() * 0.025;
        let fade = (t / 0.3).clamp(0.0, 1.0) * ((l - t) / 0.8).clamp(0.0, 1.0);
        (0.32 * s * wow + crackle + hiss) * fade
    })
}
/// Static, some morse beeps and the whisper of a ghost.
fn radio(v: usize) -> ::kit::sound::Pcm {
    let whisper = sound::summon_pcm("ghost").map(|p| {
        let ch = p.channels.max(1) as usize;
        let mono: Vec<f32> = p.samples.chunks_exact(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
        (mono, p.rate as f32)
    });
    let mut noise = Noise::new(77 + v as u32);
    let start = 1.2 + v as f32 * 0.4;
    let length = whisper.as_ref().map_or(0.0, |w| w.0.len() as f32 / w.1);
    let len = (start + length + 0.8).max(3.5);
    let mut at = 0.3;
    let beeps: Vec<(f32, f32)> = (0..6).map(|_| {
        let d = if noise.value() > 0.5 { 0.18 } else { 0.06 };
        let b = (at, d);
        at += d + 0.07;
        b
    }).collect();
    const TAU: f32 = core::f32::consts::TAU;
    let mut low = 0.0;
    sound::synth(len, move |t, l| {
        low += (noise.signed() - low) * 0.35;
        let tuning = 0.5 + 0.5 * (TAU * 0.4 * t).sin();
        let voice = whisper.is_some() && t >= start && t < start + length;
        let mut s = low * if voice { 0.1 } else { 0.22 } * (0.5 + 0.5 * tuning);
        for &(from, d) in &beeps { if t >= from && t < from + d { s += 0.25 * (TAU * 760.0 * t).sin(); } }
        if let Some((w, rate)) = &whisper {
            if t >= start {
                if let Some(x) = w.get(((t - start) * rate) as usize) { s += x * 0.85 * (0.75 + 0.25 * (TAU * 7.0 * t).sin()); }
            }
        }
        s * (t / 0.1).clamp(0.0, 1.0) * ((l - t) / 0.4).clamp(0.0, 1.0)
    })
}

// ---------------------------------------------------------------------------------------------- the tape recorder

fn tape_meeting() -> bool { MeetingHud::Instance().alive() || ExileController::Instance().alive() }
fn in_reach(p: PlayerControl, at: Vector2) -> bool {
    if !p.alive() || p.inVent() || now::data(p).is_none_or(|d| d.Disconnected() || d.IsDead()) { return false; }
    let from = p.GetTruePosition();
    (from - at).sqr_magnitude() < TAPE_REACH * TAPE_REACH && !PhysicsHelpers::AnythingBetween(from, at, Constants::ShadowMask(), false)
}
fn tape_ready(t: &Tape) -> bool { !t.used.get() && !tape_meeting() && engine::real_time() >= t.ready_at.get() }
fn tape_tick(t: &Tape) {
    let meeting = tape_meeting();
    if !meeting && t.was_meeting.get() && now::am_host() {
        new_round(t, t.round.get() + 1);
        net::tell(SUB_TAPE_ROUND, |w| w.Write_UInt32(t.round.get()));
    }
    t.was_meeting.set(meeting);
    let on = !meeting && now::me().is_some_and(|m| in_reach(m, t.at));
    t.spot.on(on);
    if !on { return; }
    let de = season::de();
    let seconds = (t.ready_at.get() - engine::real_time()).ceil() as i32;
    t.spot.ready(tape_ready(t));
    t.spot.label(&if t.used.get() { (if de { "NACH MEETING" } else { "AFTER MEETING" }).to_string() }
        else if seconds > 0 { format!("{} {seconds}", if de { "WARTEN" } else { "WAIT" }) }
        else { (if de { "ABSPIELEN" } else { "PLAY TAPE" }).to_string() });
}
fn new_round(t: &Tape, round: u32) {
    t.round.set(round);
    t.used.set(false);
}
fn request_tape() {
    let Some(r) = room() else { return };
    let Some(t) = &r.tape else { return };
    let Some(me) = now::me().filter(|m| tape_ready(t) && in_reach(*m, t.at)) else { return };
    if now::am_host() { host_play(t, me, t.round.get()); }
    else { net::tell(SUB_TAPE_REQUEST, |w| w.Write_UInt32(t.round.get())); }
}
fn host_play(t: &Tape, p: PlayerControl, round: u32) -> bool {
    if !now::am_host() || round != t.round.get() || !tape_ready(t) || !in_reach(p, t.at) { return false; }
    apply_play(t);
    net::tell(SUB_TAPE_PLAY, |w| w.Write_UInt32(round));
    true
}
fn apply_play(t: &Tape) {
    t.used.set(true);
    t.ready_at.set(engine::real_time() + TAPE_COOLDOWN);
    let name = if season::de() { "nursery_tape_de" } else { "nursery_tape_en" };
    let clip = sound::clip(name, || crate::res::read(&format!("{name}.ogg")).and_then(|d| ::kit::sound::ogg(&d).ok()));
    let manager = SoundManager::instance();
    if !clip.alive() || !manager.alive() { warning!("[Halloween/Villa] nursery tape: no audio"); return; }
    let source = manager.PlaySound(clip, false, 0.92, AudioMixerGroup::NULL);
    if source.alive() { source.set_spatialBlend(0.0); }
    t.audio.set(source);
    info!("[Halloween/Villa] nursery tape plays");
}
fn tape_told(sub: u8, r: MessageReader, from: PlayerControl) {
    let Some(room) = room() else { return };
    let Some(t) = &room.tape else { return };
    if sub == SUB_TAPE_REQUEST {
        if now::am_host() { host_play(t, from, r.ReadUInt32()); }
        return;
    }
    if !net::require_host(from, "Hollowmere.NurseryTape") { return; }
    let round = r.ReadUInt32();
    if sub == SUB_TAPE_ROUND && round > t.round.get() { new_round(t, round); }
    if sub == SUB_TAPE_PLAY && round == t.round.get() && !t.used.get() { apply_play(t); }
}
