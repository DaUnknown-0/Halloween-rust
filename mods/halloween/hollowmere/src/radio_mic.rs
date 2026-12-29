//! The radio microphone (C# HollowmereWorld.RadioMic): who may speak at the radio, three seconds of voice sent as IMA ADPCM in
//! parts, and the list of the host, which stays on his PC. The buttons are in `curios`, the menu and the chat command in `radio_menu`.
use crate::sound::{self, Noise};
use crate::{net, options};
use atlas_base::prelude::*;
use ::kit::sound::Pcm;
use std::collections::VecDeque;

pub const SPOT: Vector2 = v2(24.4 - 17.0, 14.0 - 1.25);
pub const SUB_ALLOWED: u8 = 42;
pub const SUB_PART: u8 = 43;
const RATE: u32 = 6000;
const SECONDS: f32 = 3.0;
const CHUNK: usize = 800;
const COOLDOWN: f32 = 30.0;
const PART_GAP: f32 = 0.2;
const HEADER: [&str; 2] = [
    "# Radio Microphone (Hollowmere): who may speak besides the host. One SHA-256 of a PUID or friend code per line.",
    "# Edit in the lobby menu (Radio Microphone) or with the chat command /mic <name>. \"host-off\": the host may not speak either.",
];

il2::icall!(fn mic_id(name: Str) -> i32 = "UnityEngine.Microphone::GetMicrophoneDeviceIDFromName");
il2::icall!(fn mic_start(device: i32, looped: bool, seconds: f32, rate: i32) -> AudioClip = "UnityEngine.Microphone::StartRecord");
il2::icall!(fn mic_end(device: i32) = "UnityEngine.Microphone::EndRecord");
il2::icall!(fn mic_devices() -> Arr<Str> = "UnityEngine.Microphone::get_devices");
static CAPS: il2::meta::Icall = il2::meta::Icall::new("UnityEngine.Microphone::GetDeviceCaps\0");
fn mic_caps(device: i32) -> (i32, i32) {
    let (mut min, mut max) = (0i32, 0i32);
    // SAFETY: the signature of the engine function is (int, out int, out int).
    unsafe {
        let f: unsafe extern "C-unwind" fn(i32, *mut i32, *mut i32) = core::mem::transmute(CAPS.get());
        f(device, &mut min, &mut max);
    }
    (min, max)
}

struct Incoming { from: u8, msg: u16, parts: Vec<Option<Vec<u8>>> }
struct State {
    /// Who may speak, as the host said. Kept across rounds.
    allowed: RefCell<Vec<u8>>,
    incoming: RefCell<Vec<Incoming>>, last_from: RefCell<Vec<(u8, f32)>>, outgoing: RefCell<VecDeque<Vec<u8>>>,
    msg: Cell<u16>, recording: Cell<bool>, sent_list: Cell<bool>, started: Cell<f32>, ready: Cell<f32>, next_part: Cell<f32>,
    rate: Cell<i32>, clip: RefCell<Option<Gc<AudioClip>>>, voices: RefCell<Vec<Gc<AudioClip>>>, host_off: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    allowed: RefCell::new(Vec::new()), incoming: RefCell::new(Vec::new()), last_from: RefCell::new(Vec::new()), outgoing: RefCell::new(VecDeque::new()),
    msg: Cell::new(0), recording: Cell::new(false), sent_list: Cell::new(false), started: Cell::new(0.0), ready: Cell::new(0.0), next_part: Cell::new(0.0),
    rate: Cell::new(16000), clip: RefCell::new(None), voices: RefCell::new(Vec::new()), host_off: Cell::new(false),
});

/// 0 selected players, 1 everyone, 2 off.
pub fn mode() -> i32 { options::RADIO_MIC.sel() }
pub fn may_use(p: PlayerControl) -> bool { p.alive() && mode() != 2 && (mode() == 1 || is_allowed(p.PlayerId())) }
pub fn is_allowed(id: u8) -> bool { S.allowed.borrow().contains(&id) }

// ---------------------------------------------------------------------------------------------- the list of the host

fn list_path() -> std::path::PathBuf { sound::config_dir().join("radio_mic.txt") }
fn save(set: &[String]) {
    let mut lines: Vec<&str> = HEADER.to_vec();
    if S.host_off.get() { lines.push("host-off"); }
    lines.extend(set.iter().map(String::as_str));
    let path = list_path();
    if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
    if let Err(e) = std::fs::write(&path, format!("{}\r\n", lines.join("\r\n"))) { warning!("[Halloween/Villa] radio_mic.txt not saved: {e}"); }
}
/// The hashes on the list; an empty file is made the first time.
pub fn load() -> Vec<String> {
    let path = list_path();
    if !path.exists() {
        S.host_off.set(false);
        save(&[]);
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => { warning!("[Halloween/Villa] radio_mic.txt: {e}"); return Vec::new(); }
    };
    S.host_off.set(false);
    let mut set: Vec<String> = Vec::new();
    for line in text.lines() {
        let s = line.trim();
        if s.eq_ignore_ascii_case("host-off") { S.host_off.set(true); }
        else if s.len() == 64 && !s.starts_with('#') { let s = s.to_ascii_lowercase(); if !set.contains(&s) { set.push(s); } }
    }
    set
}
fn hashes(p: PlayerControl) -> Vec<String> {
    let Some(d) = now::data(p) else { return Vec::new() };
    [d.Puid().to_string(), d.FriendCode().to_string()].into_iter().filter(|s| !s.is_empty()).map(|s| ::kit::hex(&::kit::sha256(s.as_bytes()))).collect()
}
pub fn listed(p: PlayerControl, list: &[String]) -> bool { p.alive() && ((p.AmOwner() && !S.host_off.get()) || hashes(p).iter().any(|h| list.contains(h))) }
/// Puts the player on the list or takes him off. None: he has no account id.
pub fn toggle(target: PlayerControl) -> Option<bool> {
    let mut list = load();
    let hashes = hashes(target);
    if hashes.is_empty() && !target.AmOwner() { return None; }
    let on = !listed(target, &list);
    for h in hashes { if on { if !list.contains(&h) { list.push(h); } } else { list.retain(|e| *e != h); } }
    if target.AmOwner() { S.host_off.set(!on); }
    save(&list);
    host_send();
    Some(on)
}
pub fn host_send() {
    if !now::am_host() { return; }
    let list = load();
    let ids: Vec<u8> = now::players().into_iter().filter(|p| now::data(*p).is_some() && listed(*p, &list)).map(|p| p.PlayerId()).collect();
    *S.allowed.borrow_mut() = ids.clone();
    net::tell(SUB_ALLOWED, |w| { w.Write_Byte(ids.len() as u8); for id in &ids { w.Write_Byte(*id); } });
}

// ---------------------------------------------------------------------------------------------- recording

pub fn reset() {
    if S.recording.replace(false) { let _ = guard(|| mic_end(0)); }
    S.incoming.borrow_mut().clear();
    S.outgoing.borrow_mut().clear();
    S.last_from.borrow_mut().clear();
    S.sent_list.set(false);
    S.ready.set(0.0);
}
pub fn tick() {
    let now = engine::time();
    if !S.sent_list.get() && now::am_host() && !now::players().is_empty() {
        S.sent_list.set(true);
        host_send();
    }
    if S.recording.get() && now - S.started.get() >= SECONDS + 0.1 { finish(); }
    if now >= S.next_part.get() {
        let part = S.outgoing.borrow_mut().pop_front();
        if let Some(part) = part {
            S.next_part.set(now + PART_GAP);
            net::tell(SUB_PART, |w| w.WriteBytesAndSize(game::bytes(&part)));
        }
    }
}
/// Seconds left of the running recording.
pub fn recording_left() -> Option<i32> { S.recording.get().then(|| ((SECONDS - (engine::time() - S.started.get())).ceil() as i32).max(1)) }
/// Seconds to wait before the next recording, None when ready.
pub fn wait() -> Option<i32> {
    let now = engine::time();
    if now >= S.ready.get() && S.outgoing.borrow().is_empty() { return None; }
    Some((S.ready.get() - now).max(1.0).ceil() as i32)
}
pub fn start_recording() {
    if S.recording.get() || engine::time() < S.ready.get() || frame::meeting() { return; }
    let started = guard(|| {
        let devices = mic_devices();
        if devices.is_null() || devices.len() == 0 {
            warning!("[Halloween/Villa] radio: no microphone");
            return false;
        }
        let device = mic_id(Str::NULL);
        let (min, max) = mic_caps(device);
        let rate = if max == 0 { 16000 } else { 16000.clamp(min.max(1), max.max(min.max(1))) };
        S.rate.set(rate);
        let clip = mic_start(device, false, SECONDS, rate);
        if !clip.alive() { return false; }
        *S.clip.borrow_mut() = Some(Gc::new(clip));
        true
    });
    match started {
        Ok(true) => {
            S.recording.set(true);
            S.started.set(engine::time());
            sound::CLACK.play(0.4);
        }
        Ok(false) => S.ready.set(engine::time() + 5.0),
        Err(e) => {
            warning!("[Halloween/Villa] radio: microphone failed: {e}");
            S.ready.set(engine::time() + 5.0);
        }
    }
}
fn finish() {
    S.recording.set(false);
    S.ready.set(engine::time() + COOLDOWN);
    let taken = guard(|| {
        let held = S.clip.borrow_mut().take();
        let mut rate = S.rate.get();
        let mut raw = Vec::new();
        if let Some(clip) = held.map(|g| g.get()).filter(|c| c.alive()) {
            let channels = clip.channels().max(1);
            let buf = floats(&vec![0.0; (clip.samples().max(0) * channels) as usize]);
            if buf.len() > 0 {
                clip.GetData(buf, 0);
                raw = buf.iter().collect::<Vec<f32>>();
                if channels > 1 { raw = mono(&raw, channels as usize); }
            }
            if clip.frequency() > 0 { rate = clip.frequency(); }
        }
        mic_end(mic_id(Str::NULL));
        (raw, rate)
    });
    let (raw, rate) = match taken {
        Ok(t) => t,
        Err(e) => { warning!("[Halloween/Villa] radio: reading the microphone failed: {e}"); return; }
    };
    if raw.is_empty() { return; }
    let peak = raw.iter().fold(0.0f32, |p, v| p.max(v.abs()));
    let pcm = normalize(resample(&raw, rate as u32, RATE));
    let adpcm = encode(&pcm);
    let Some(me) = now::me() else { return };
    let msg = S.msg.get().wrapping_add(1);
    S.msg.set(msg);
    let parts = split(me.PlayerId(), msg, &adpcm);
    let total = parts.len();
    S.outgoing.borrow_mut().extend(parts);
    play_voice(&pcm);
    info!("[Halloween/Villa] radio: {:.1} s recorded at {rate} Hz, peak {peak:.3}{}, {} bytes in {total} parts",
        pcm.len() as f32 / RATE as f32, if peak < 0.01 { " (silent: microphone muted?)" } else { "" }, adpcm.len());
}
/// `[player][msg lo][msg hi][index][count][0][data]`
fn split(player: u8, msg: u16, adpcm: &[u8]) -> Vec<Vec<u8>> {
    let total = adpcm.len().div_ceil(CHUNK);
    adpcm.chunks(CHUNK).enumerate().map(|(i, c)| {
        let mut p = vec![player, (msg & 0xFF) as u8, (msg >> 8) as u8, i as u8, total as u8, 0];
        p.extend_from_slice(c);
        p
    }).collect()
}

#[cfg(debug_assertions)]
pub fn probe() -> String {
    let devices = mic_devices();
    let count = if devices.is_null() { 0 } else { devices.len() };
    let (min, max) = mic_caps(mic_id(Str::NULL));
    format!("devices {count}, rates {min}..{max}, may speak {}, mode {}, list {}", now::me().is_some_and(may_use), mode(), S.allowed.borrow().len())
}
#[cfg(debug_assertions)]
pub fn test_voice() {
    let x: Vec<f32> = (0..RATE as usize).map(|i| 0.6 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE as f32).sin()).collect();
    play_voice(&decode(&encode(&x)));
}

// ---------------------------------------------------------------------------------------------- receiving

pub fn start() {
    net::on(SUB_ALLOWED, told_allowed);
    net::on(SUB_PART, told_part);
}
fn told_allowed(_: u8, r: MessageReader, from: PlayerControl) {
    let n = r.ReadByte();
    let ids: Vec<u8> = (0..n).map(|_| r.ReadByte()).collect();
    if !common::net::is_host(from) { return; }
    *S.allowed.borrow_mut() = ids;
}
fn told_part(_: u8, r: MessageReader, from: PlayerControl) {
    let data = r.ReadBytesAndSize();
    if data.is_null() || data.len() < 7 || !from.alive() || !may_use(from) { return; }
    let part: Vec<u8> = data.iter().collect();
    if part[0] != from.PlayerId() || now::data(from).is_none_or(|d| d.IsDead()) { return; }
    let msg = part[1] as u16 | (part[2] as u16) << 8;
    let (index, total) = (part[3] as usize, part[4] as usize);
    if !(1..=20).contains(&total) || index >= total { return; }
    let pid = from.PlayerId();
    let now = engine::time();
    let all = {
        let mut incoming = S.incoming.borrow_mut();
        if !incoming.iter().any(|m| m.from == pid && m.msg == msg && m.parts.len() == total) {
            let last = S.last_from.borrow().iter().find(|e| e.0 == pid).map(|e| e.1);
            if last.is_some_and(|l| now - l < COOLDOWN - 5.0) { return; }
            incoming.retain(|m| m.from != pid);
            incoming.push(Incoming { from: pid, msg, parts: vec![None; total] });
        }
        let Some(at) = incoming.iter().position(|m| m.from == pid && m.msg == msg) else { return };
        incoming[at].parts[index] = Some(part[6..].to_vec());
        if incoming[at].parts.iter().any(Option::is_none) { return; }
        incoming.remove(at).parts.into_iter().flatten().flatten().collect::<Vec<u8>>()
    };
    let mut last = S.last_from.borrow_mut();
    last.retain(|e| e.0 != pid);
    last.push((pid, now));
    drop(last);
    play_voice(&decode(&all));
}
/// The voice comes out of the radio: with hiss before and after, quieter the further away one stands.
pub fn play_voice(pcm: &[f32]) {
    let vol = frame::me().map_or(1.0, |m| (1.15 - (m.at - SPOT).magnitude() / 14.0).clamp(0.0, 1.0));
    if vol <= 0.05 || pcm.is_empty() { return; }
    let pad = RATE as usize / 5;
    let mut noise = Noise::new(pcm.len() as u32);
    let out: Vec<f32> = (0..pcm.len() + 2 * pad).map(|i| {
        let n = noise.signed();
        let s = if i >= pad && i < pad + pcm.len() { pcm[i - pad] * 0.9 + n * 0.035 } else { n * 0.2 };
        (s * 1.3).clamp(-0.8, 0.8)
    }).collect();
    const UP: usize = 4;
    let play: Vec<f32> = (0..out.len() * UP).map(|i| {
        let a = i / UP;
        let b = (a + 1).min(out.len() - 1);
        out[a] + (out[b] - out[a]) * (i % UP) as f32 / UP as f32
    }).collect();
    let manager = SoundManager::instance();
    S.voices.borrow_mut().retain(|c| {
        let clip = c.get();
        if !clip.alive() { return false; }
        if manager.alive() && manager.SoundIsPlaying(clip) { return true; }
        if manager.alive() { manager.StopSound(clip); }
        UObject::Destroy(clip);
        false
    });
    let clip = common::assets::clip("hollowmere_radio_voice", &Pcm { samples: play, channels: 1, rate: RATE * UP as u32 });
    S.voices.borrow_mut().push(Gc::new(clip));
    common::assets::play(clip, vol);
    info!("[Halloween/Villa] radio voice: {:.1} s at volume {vol:.2}", pcm.len() as f32 / RATE as f32);
}

// ---------------------------------------------------------------------------------------------- sound maths

fn mono(x: &[f32], channels: usize) -> Vec<f32> { x.chunks_exact(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect() }
fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to { return x.to_vec(); }
    let n = (x.len() as u64 * to as u64 / from as u64) as usize;
    let step = from as f64 / to as f64;
    let win = (step as usize).max(1);
    (0..n).map(|i| {
        let a = (i as f64 * step) as usize;
        let part = &x[a.min(x.len())..(a + win).min(x.len())];
        if part.is_empty() { 0.0 } else { part.iter().sum::<f32>() / part.len() as f32 }
    }).collect()
}
fn normalize(mut x: Vec<f32>) -> Vec<f32> {
    let peak = x.iter().fold(0.0f32, |p, v| p.max(v.abs()));
    if peak < 0.01 { return x; }
    let g = (0.9 / peak).min(8.0);
    for v in &mut x { *v *= g; }
    x
}
const STEP: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118,
    130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166,
    1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845,
    8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];
pub fn encode(pcm: &[f32]) -> Vec<u8> {
    let mut out = vec![0u8; pcm.len().div_ceil(2)];
    let (mut pred, mut index) = (0i32, 0i32);
    for (i, v) in pcm.iter().enumerate() {
        let sample = ((v * 32767.0) as i32).clamp(-32768, 32767);
        let mut step = STEP[index as usize];
        let mut diff = sample - pred;
        let mut code = 0;
        if diff < 0 { code = 8; diff = -diff; }
        let mut delta = step >> 3;
        if diff >= step { code |= 4; diff -= step; delta += step; }
        step >>= 1;
        if diff >= step { code |= 2; diff -= step; delta += step; }
        step >>= 1;
        if diff >= step { code |= 1; delta += step; }
        pred = if code & 8 != 0 { pred - delta } else { pred + delta }.clamp(-32768, 32767);
        index = (index + INDEX[code as usize]).clamp(0, 88);
        if i & 1 == 0 { out[i >> 1] = code as u8; } else { out[i >> 1] |= (code as u8) << 4; }
    }
    out
}
pub fn decode(data: &[u8]) -> Vec<f32> {
    let (mut pred, mut index) = (0i32, 0i32);
    (0..data.len() * 2).map(|i| {
        let code = if i & 1 == 0 { data[i >> 1] & 0x0F } else { data[i >> 1] >> 4 } as i32;
        let step = STEP[index as usize];
        let mut delta = step >> 3;
        if code & 4 != 0 { delta += step; }
        if code & 2 != 0 { delta += step >> 1; }
        if code & 1 != 0 { delta += step >> 2; }
        pred = if code & 8 != 0 { pred - delta } else { pred + delta }.clamp(-32768, 32767);
        index = (index + INDEX[code as usize]).clamp(0, 88);
        pred as f32 / 32768.0
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The check of the C# self-test: a sine survives the codec.
    #[test]
    fn codec_keeps_the_voice() {
        let x: Vec<f32> = (0..RATE as usize).map(|i| {
            let t = i as f32 / RATE as f32;
            0.6 * (2.0 * core::f32::consts::PI * 220.0 * t).sin() * (core::f32::consts::PI * i as f32 / RATE as f32).sin() + 0.2 * (2.0 * core::f32::consts::PI * 660.0 * t).sin()
        }).collect();
        let data = encode(&x);
        assert_eq!(data.len(), RATE as usize / 2);
        let y = decode(&data);
        let (sig, err) = x.iter().zip(&y).fold((0.0f64, 0.0f64), |(s, e), (a, b)| (s + (*a as f64).powi(2), e + ((*a - *b) as f64).powi(2)));
        assert!(10.0 * (sig / err.max(1e-9)).log10() > 20.0);
    }
    #[test]
    fn parts_carry_all() {
        let data: Vec<u8> = (0..2000u32).map(|i| i as u8).collect();
        let parts = split(3, 0x0102, &data);
        assert_eq!(parts.len(), 3);
        assert_eq!(&parts[0][..6], [3, 0x02, 0x01, 0, 3, 0]);
        assert_eq!(parts.iter().flat_map(|p| p[6..].to_vec()).collect::<Vec<u8>>(), data);
    }
}
