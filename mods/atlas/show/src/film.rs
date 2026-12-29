//! What a film is made of: a package with one jpg for every picture, the sound in two languages, and `meta.json` with the lines. The pictures are
//! unpacked on a thread of their own, a few ahead of the one that is shown.
use crate::jpeg::{self, Picture};
use atlas_base::prelude::*;
use common::assets;
use il2::task;
use ::kit::Json;
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

/// Finds a file of the film by its name: `meta.json`, `audio_en.pcm`, `audio_de.pcm`, `f0000.jpg`. It is read on another thread.
pub type Files = Rc<dyn Fn(&str) -> Option<maps::Reader>>;

/// "HWP1", number of files, for each the length of its name (u16), the name, its place (i64) and length (i32).
fn index(f: &mut impl std::io::Read, size: u64) -> Option<BTreeMap<String, (u64, usize)>> {
    fn take<const N: usize>(f: &mut impl std::io::Read) -> Option<[u8; N]> { let mut b = [0; N]; f.read_exact(&mut b).ok().map(|()| b) }
    if &take::<4>(f)? != b"HWP1" { return None; }
    (0..i32::from_le_bytes(take(f)?)).map(|_| {
        let mut name = vec![0; u16::from_le_bytes(take(f)?) as usize];
        f.read_exact(&mut name).ok()?;
        let (at, len) = (u64::from_le_bytes(take(f)?), u32::from_le_bytes(take(f)?));
        (at.checked_add(len as u64)? <= size).then_some((String::from_utf8(name).ok()?, (at, len as usize)))
    }).collect()
}
/// A film that lies in one file.
pub fn pack(path: &Path) -> Option<Files> {
    let f = std::fs::File::open(path).ok()?;
    let size = f.metadata().ok()?.len();
    let index = index(&mut std::io::BufReader::new(f), size)?;
    let path: Arc<Path> = path.into();
    Some(Rc::new(move |name| {
        let ((at, len), path) = (*index.get(name)?, path.clone());
        Some(Box::new(move || {
            use std::io::{Read, Seek, SeekFrom};
            let (mut f, mut b) = (std::fs::File::open(path).ok()?, vec![0; len]);
            f.seek(SeekFrom::Start(at)).and_then(|_| f.read_exact(&mut b)).ok().map(|()| b)
        }))
    }))
}

/// Who says what and when, in English and in German.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Line { pub who: [String; 2], pub says: [String; 2], pub from: [f32; 2], pub to: [f32; 2] }
impl Line {
    /// What stands below the picture.
    pub fn text(&self, german: bool) -> String {
        let who = if german && !self.who[1].is_empty() { &self.who[1] } else { &self.who[0] };
        format!("{}{}", if who.is_empty() { String::new() } else { format!("<color=#E8B04A>{who}:</color> ") }, self.says[german as usize])
    }
}
pub fn line_at(l: &[Line], german: bool, t: f32) -> Option<usize> { let i = german as usize; l.iter().position(|l| t >= l.from[i] && t <= l.to[i]) }
#[derive(Debug)]
pub struct Meta { pub fps: f32, pub frames: usize, pub rate: u32, pub lines: Vec<Line> }
impl Meta {
    fn parse(text: &str) -> Result<Meta, String> {
        let j = Json::parse(text)?;
        let n = |j: &Json, k: &str| if j.has(k) { Ok(j[k].num() as f32) } else { Err(format!("no {k}")) };
        let s = |j: &Json, k: &str| j[k].str().to_string();
        let frames = n(&j, "frames")?;
        if !(1.0..100_000.0).contains(&frames) { return Err("no pictures".into()); }
        let lines = j["subs"].list().iter().map(|l| Ok(Line { who: [s(l, "speaker"), s(l, "speaker_de")], says: [s(l, "en"), s(l, "de")], from: [n(l, "s_en")?, n(l, "s_de")?], to: [n(l, "e_en")?, n(l, "e_de")?] })).collect::<Result<_, String>>()?;
        Ok(Meta { fps: n(&j, "fps")?.max(1.0), frames: frames as usize, rate: if j.has("audio_rate") { j["audio_rate"].int() as u32 } else { 24000 }, lines })
    }
    fn read(files: &Files) -> Option<Meta> {
        let d = files("meta.json").and_then(|r| r())?;
        Meta::parse(&String::from_utf8_lossy(&d)).map_err(|e| warning!("[Atlas/Cinematic] meta.json unreadable: {e}")).ok()
    }
    pub fn seconds(&self) -> f32 { self.frames as f32 / self.fps }
}

/// A picture ready for the screen, or one that only the engine can unpack.
pub enum Shot { Dots(Picture), Jpg(Vec<u8>) }
const AHEAD: usize = 5;
#[derive(Default)]
struct Ready { want: usize, shots: VecDeque<(usize, Shot)>, spare: Vec<Vec<u8>>, stop: bool }
#[derive(Default)]
struct Belt { ready: Mutex<Ready>, changed: Condvar }
impl Belt {
    fn lock(&self) -> MutexGuard<'_, Ready> { self.ready.lock().unwrap_or_else(PoisonError::into_inner) }
    /// On the thread of its own. Leaves out what is too late already.
    fn run(&self, mut files: Vec<Option<maps::Reader>>) {
        let mut next = 0;
        loop {
            let into = {
                let mut r = self.lock();
                loop {
                    if r.stop { return; }
                    if r.shots.len() < AHEAD { break; }
                    r = self.changed.wait(r).unwrap_or_else(PoisonError::into_inner);
                }
                next = next.max(r.want);
                r.spare.pop().unwrap_or_default()
            };
            let Some(f) = files.get_mut(next) else { return };
            let shot = f.take().and_then(|f| f()).map(|d| match jpeg::read(&d, into) { Some(p) => Shot::Dots(p), None => Shot::Jpg(d) });
            if let Some(s) = shot { self.lock().shots.push_back((next, s)); }
            next += 1;
        }
    }
}
pub struct Film { pub meta: Meta, belt: Arc<Belt>, sound: RefCell<Gc<AudioClip>>, silent: Cell<bool> }
impl Film {
    /// Begins to unpack at once. The sound is there a moment later.
    pub fn new(key: &str, files: &Files, german: bool) -> Option<Rc<Film>> {
        let meta = Meta::read(files)?;
        let film = Rc::new(Film { belt: Arc::default(), sound: RefCell::default(), silent: Cell::new(false), meta });
        let (belt, l) = (film.belt.clone(), (0..film.meta.frames).map(|i| files(&format!("f{i:04}.jpg"))).collect());
        if let Err(e) = std::thread::Builder::new().name("atlas film".into()).spawn(move || belt.run(l)) { warning!("[Atlas/Cinematic] no thread: {e}"); return None; }
        let names = if german { ["audio_de.pcm", "audio_en.pcm"] } else { ["audio_en.pcm", "audio_de.pcm"] };
        let (sound, rate, name) = (names.map(|n| files(n)), film.meta.rate, format!("atlas_cine_{key}"));
        let of = Rc::downgrade(&film);
        task::spawn(async move {
            let pcm = ::kit::work(move || {
                let d = sound.into_iter().flatten().find_map(|f| f()).filter(|d| d.len() >= 4)?;
                Some(::kit::sound::Pcm { samples: d.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect(), channels: 1, rate })
            }).await.ok().flatten();
            let Some(f) = of.upgrade() else { return };
            match pcm { Some(p) => *f.sound.borrow_mut() = Gc::new(assets::clip(&name, &p)), None => { f.silent.set(true); warning!("[Atlas/Cinematic] the film has no sound"); } }
        });
        Some(film)
    }
    pub fn sound(&self) -> Option<AudioClip> { self.sound.borrow().get().live() }
    /// The first picture and the sound are there.
    pub fn ready(&self) -> bool { !self.belt.lock().shots.is_empty() && (self.silent.get() || self.sound().is_some()) }
    /// The newest picture up to this one, if it is another than the last time.
    pub fn take(&self, want: usize) -> Option<Shot> {
        let mut r = self.belt.lock();
        r.want = want;
        let mut last = None;
        while r.shots.front().is_some_and(|s| s.0 <= want) { if let Some(Shot::Dots(p)) = core::mem::replace(&mut last, r.shots.pop_front().map(|s| s.1)) { r.spare.push(p.dots); } }
        drop(r);
        if last.is_some() { self.belt.changed.notify_one(); }
        last
    }
    /// The memory of a picture that was shown, for a next one.
    pub fn give(&self, dots: Vec<u8>) { let mut r = self.belt.lock(); if r.spare.len() < 2 { r.spare.push(dots); } }
}
impl Drop for Film {
    fn drop(&mut self) {
        self.belt.lock().stop = true;
        self.belt.changed.notify_all();
        if let Some(c) = self.sound() { UObject::Destroy(c); }
    }
}

/// The lines of the films of Atlas itself, for whoever has no film: they stand below a still picture.
pub fn known(key: &str) -> Vec<Line> {
    type Told = (&'static str, &'static str, &'static str, &'static str, f32, f32, f32, f32);
    const TRAIN: &[Told] = &[
        ("Conductor", "Schaffner", "Evening! Ticket, please. ... No ticket? Splendid. Nobody has one.", "Guten Abend! Fahrkarte, bitte. ... Keine Fahrkarte? Prima. Hat keiner.", 1.21, 6.39, 1.21, 6.53),
        ("Conductor", "Schaffner", "All aboard the Polaris Express!", "Alles einsteigen in den Polaris Express!", 6.26, 8.58, 6.4, 9.335),
        ("Conductor", "Schaffner", "Conductor Fenwick. Mind the step, mind the gap, mind... well, everything.", "Schaffner Fenwick. Vorsicht Stufe, Vorsicht Lücke, Vorsicht... na ja, überall.", 13.365, 18.385, 13.365, 18.785),
        ("Conductor", "Schaffner", "The Dining Car. Supper at eight. The cook is new.", "Der Speisewagen. Abendessen um acht. Der Koch ist neu.", 20.097, 23.297, 20.097, 23.887),
        ("Cook", "Koch", "Nobody touches the stew before the tunnel!", "Keiner fasst den Eintopf an vor dem Tunnel!", 23.112, 26.025, 23.702, 26.406),
        ("Conductor", "Schaffner", "The Sleeper Car. Eight bunks, seven passengers.", "Der Schlafwagen. Acht Betten, sieben Fahrgäste.", 27.667, 31.317, 27.667, 31.057),
        ("Conductor", "Schaffner", "Do not ask about the eighth.", "Fragen Sie nicht nach dem achten.", 31.627, 33.352, 31.367, 33.177),
        ("Conductor", "Schaffner", "The Vista Dome. Finest view of the mountains...", "Die Aussichtskuppel. Der schönste Blick auf die Berge...", 34.732, 38.272, 34.732, 38.822),
        ("Conductor", "Schaffner", "... and of whoever stands behind you.", "... und auf den, der hinter Ihnen steht.", 38.362, 40.989, 38.551, 41.299),
        ("Conductor", "Schaffner", "The cab. Driver, how is the pressure?", "Das Führerhaus. Lokführer, wie steht der Druck?", 42.049, 45.449, 42.049, 44.969),
        ("Driver", "Lokführer", "High. Like my nerves.", "Hoch. Wie meine Nerven.", 45.264, 47.824, 44.784, 47.634),
        ("Conductor", "Schaffner", "One rule on this train. Nobody gets off before the tunnel.", "Eine Regel in diesem Zug. Niemand steigt vor dem Tunnel aus.", 48.576, 52.596, 48.576, 53.386),
        ("Conductor", "Schaffner", "... Nobody.", "... Niemand.", 52.686, 53.766, 53.359, 54.469),
    ];
    const HIVE: &[Told] = &[
        ("Keeper", "Keeper", "Welcome to Amberhive. Mind the bees, they were here first.", "Willkommen in Amberhive. Achtet auf die Bienen, die waren zuerst da.", 1.2, 5.56, 1.2, 6.35),
        ("Keeper", "Keeper", "Drone Dock. Arrivals land here. Departures buzz off.", "Das Drone Dock. Hier wird gelandet. Und abgeschwirrt.", 8.6, 13.85, 8.6, 13.85),
        ("Keeper", "Keeper", "Mead Hall. Supper at six. The bell is for emergencies only.", "Die Mead Hall. Essen um sechs. Die Glocke nur im Notfall.", 14.0, 19.63, 14.0, 19.36),
        ("Keeper", "Keeper", "The Honey Well. The bridge turns by itself, so wait for the click.", "Der Honigbrunnen. Die Brücke dreht sich von selbst, also wartet auf das Klicken.", 20.2, 25.13, 20.2, 26.1),
        ("Keeper", "Keeper", "Shortcut from the Crown! Keep your visor shut.", "Abkürzung von der Krone! Visier zu lassen.", 27.4, 30.57, 27.4, 31.24),
        ("Keeper", "Keeper", "Honey flood. If you hear a gurgle, get up on the ledge.", "Honigflut. Wenn es gluckert: rauf auf den Steg.", 31.9, 36.51, 31.9, 35.84),
        ("Keeper", "Keeper", "Presses, cellar... every drop is counted. Mostly.", "Pressen, Keller ... jeder Tropfen wird gezählt. Meistens.", 36.9, 42.87, 36.9, 43.1),
        ("Keeper", "Keeper", "And Her Majesty. Bow low, and never touch the crown.", "Und Ihre Majestät. Tief verbeugen, und die Krone niemals anfassen.", 43.6, 48.73, 43.6, 50.49),
    ];
    let l = match key { "train" => TRAIN, "amberhive" => HIVE, _ => &[] };
    l.iter().map(|l| Line { who: [l.0.into(), l.1.into()], says: [l.2.into(), l.3.into()], from: [l.4, l.6], to: [l.5, l.7] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn package(files: &[(&str, &[u8])]) -> Vec<u8> {
        let head: usize = 8 + files.iter().map(|f| 14 + f.0.len()).sum::<usize>();
        let (mut d, mut at) = (b"HWP1".to_vec(), head);
        d.extend((files.len() as i32).to_le_bytes());
        for (n, b) in files { d.extend((n.len() as u16).to_le_bytes()); d.extend(n.as_bytes()); d.extend((at as i64).to_le_bytes()); d.extend((b.len() as i32).to_le_bytes()); at += b.len(); }
        for (_, b) in files { d.extend(*b); }
        d
    }
    #[test]
    fn packages() {
        let d = package(&[("meta.json", b"{}"), ("f0000.jpg", b"abc")]);
        let i = index(&mut &d[..], d.len() as u64).unwrap();
        assert_eq!((i["meta.json"].1, i["f0000.jpg"]), (2, (d.len() as u64 - 3, 3)));
        assert!(index(&mut &d[..], d.len() as u64 - 1).is_none() && index(&mut &d[..20], 20).is_none() && index(&mut &b"HWP2\0\0\0\0"[..], 8).is_none());
    }
    #[test]
    fn what_a_film_says_about_itself() {
        let m = Meta::parse(r#"{"fps":24,"frames":48,"subs":[{"speaker":"Cook","speaker_de":"Koch","en":"Hot!","de":"Heiß!","s_en":0.5,"e_en":1,"s_de":0.5,"e_de":1.5}]}"#).unwrap();
        assert_eq!((m.seconds(), m.rate, m.lines.len()), (2.0, 24000, 1));
        assert_eq!((line_at(&m.lines, false, 1.2), line_at(&m.lines, true, 1.2), line_at(&m.lines, true, 0.4)), (None, Some(0), None));
        assert_eq!(m.lines[0].text(true), "<color=#E8B04A>Koch:</color> Heiß!");
        assert_eq!(Line { says: ["a".into(), "b".into()], ..Default::default() }.text(false), "a");
        for bad in ["", "{}", r#"{"fps":24,"frames":0}"#, r#"{"fps":24,"frames":3,"subs":[{"en":"x"}]}"#] { assert!(Meta::parse(bad).is_err(), "{bad}"); }
    }
    #[test]
    fn pictures_come_in_order_and_late_ones_are_left_out() {
        let belt = Arc::new(Belt::default());
        let files = (0..20u8).map(|i| Some(Box::new(move || Some(vec![i])) as maps::Reader)).collect();
        let (b, film) = (belt.clone(), Film { meta: Meta { fps: 24.0, frames: 20, rate: 1, lines: Vec::new() }, belt: belt.clone(), sound: RefCell::default(), silent: Cell::new(true) });
        let t = std::thread::spawn(move || b.run(files));
        let shot = |want: usize| loop { if let Some(Shot::Jpg(d)) = film.take(want) { return d[0]; } std::thread::yield_now(); };
        while belt.lock().shots.len() < AHEAD { std::thread::yield_now(); }
        assert!(film.ready());
        assert_eq!((shot(0), shot(2)), (0, 2));
        // far ahead: what lies between is skipped, only what was unpacked already may come first
        assert!(shot(15) <= 15);
        while belt.lock().shots.back().is_none_or(|s| s.0 < 19) { let _ = film.take(15); std::thread::yield_now(); }
        assert_eq!(shot(19), 19);
        belt.lock().stop = true;
        belt.changed.notify_all();
        t.join().unwrap();
        core::mem::forget(film); // the game that would destroy the sound is not here
    }
}
