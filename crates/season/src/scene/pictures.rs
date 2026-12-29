//! The pictures of a kill scene: up to twelve layers of 1280x800, 15 to 24 times a second. Threads read and unpack them a few frames ahead of the
//! one that is shown, the main thread only hands them to the graphics card. One that is late is left out, the old one stays until the next.
use crate::png::Crop;
use crate::prelude::*;
use common::store::Place;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};

const AHEAD: i32 = 4;
const THREADS: usize = 3;
/// The stage is so many units of the hud wide.
pub const STAGE: f32 = 9.44;

/// Unpacked, until it is a texture.
struct Picture { width: u32, height: u32, crop: Option<Crop>, rgba: Mutex<Vec<u8>>, nothing: bool, dark: bool }
struct Job { frame: i32, layer: usize, place: Place }
#[derive(Default)]
struct Work { jobs: VecDeque<Job>, seen: i32, done: BTreeMap<(i32, usize), Arc<Picture>>, known: HashMap<u64, Weak<Picture>>, first: usize, stop: bool }
struct Shared { work: Mutex<Work>, more: Condvar }
impl Shared { fn lock(&self) -> MutexGuard<'_, Work> { self.work.lock().unwrap_or_else(|e| e.into_inner()) } }

/// What a layer shows: a sprite, and how large it has to be.
pub struct Shown { pub sprite: Sprite, pub scale: f32 }
pub struct Film { shared: Arc<Shared>, made: RefCell<HashMap<usize, (Arc<Picture>, Gc<Sprite>, f32)>>, on: RefCell<Vec<(i32, usize)>>, pub stats: Cell<Stats> }
#[derive(Clone, Copy, Default)]
pub struct Stats { pub pictures: u32, pub ms: f32, pub slowest: f32 }

impl Film {
    /// `file(frame, layer)` names a picture, None when the scene has no such layer.
    pub fn new(of: &Season, frames: i32, layers: usize, file: impl Fn(i32, usize) -> Option<String>) -> Film {
        let shelf = of.store().shelf();
        let jobs: VecDeque<Job> = (0..frames).flat_map(|f| (0..layers).map(move |l| (f, l))).filter_map(|(frame, layer)| Some(Job { frame, layer, place: shelf.place(&file(frame, layer)?)? })).collect();
        let first = jobs.iter().filter(|j| j.frame == 0).count();
        let shared = Arc::new(Shared { work: Mutex::new(Work { jobs, first, ..Default::default() }), more: Condvar::new() });
        for _ in 0..THREADS { let s = shared.clone(); std::thread::spawn(move || work(&s)); }
        Film { shared, made: RefCell::default(), on: RefCell::new(vec![(-1, 0); layers]), stats: Cell::default() }
    }
    /// Everything of the first frame is here.
    pub fn begins(&self) -> bool { self.shared.lock().first == 0 }
    /// Calls `show` for every layer that has a new picture by this frame.
    pub fn show(&self, frame: i32, show: impl Fn(usize, Shown)) {
        let new: Vec<_> = {
            let mut w = self.shared.lock();
            if frame > w.seen { w.seen = frame; self.shared.more.notify_all(); }
            let later = w.done.split_off(&(frame + 1, 0));
            core::mem::replace(&mut w.done, later).into_iter().collect()
        };
        if new.is_empty() { return; }
        let begin = engine::real_time();
        // the newest of every layer, the ones in between were too late
        let mut last: BTreeMap<usize, (i32, Arc<Picture>)> = BTreeMap::new();
        for ((f, l), p) in new { if self.on.borrow()[l].0 < f { last.insert(l, (f, p)); } }
        for (l, (f, p)) in last {
            let key = Arc::as_ptr(&p) as usize;
            let old = self.on.borrow_mut().get_mut(l).map(|o| core::mem::replace(o, (f, key)));
            if old.is_some_and(|o| o.0 >= 0 && o.1 == key) { continue; }
            let known = self.made.borrow().get(&key).map(|m| (m.1.get(), m.2));
            let (sprite, scale) = known.unwrap_or_else(|| { let (s, scale) = upload(&p); self.made.borrow_mut().insert(key, (p, Gc::new(s), scale)); (s, scale) });
            show(l, Shown { sprite, scale });
        }
        self.forget();
        let ms = (engine::real_time() - begin) * 1000.0;
        let s = self.stats.get();
        self.stats.set(Stats { pictures: s.pictures, ms: s.ms + ms, slowest: s.slowest.max(ms) });
    }
    /// Textures that are not on the screen and do not come again soon. Asked under the lock: only there a thread takes a known picture again.
    fn forget(&self) {
        let _w = self.shared.lock();
        let (on, stats) = (self.on.borrow(), self.stats.get());
        let mut n = 0;
        self.made.borrow_mut().retain(|key, (p, s, _)| {
            let keep = on.iter().any(|o| o.0 >= 0 && o.1 == *key) || Arc::strong_count(p) > 1;
            if !keep { crate::wear::frames::drop_picture(s.get()); n += 1; }
            keep
        });
        self.stats.set(Stats { pictures: stats.pictures + n, ..stats });
    }
}
impl Drop for Film {
    fn drop(&mut self) {
        let mut w = self.shared.lock();
        w.stop = true;
        w.jobs.clear();
        w.done.clear();
        drop(w);
        self.shared.more.notify_all();
        for (_, (_, s, _)) in self.made.take() { crate::wear::frames::drop_picture(s.get()); }
    }
}
fn upload(p: &Picture) -> (Sprite, f32) {
    let (w, h) = (p.width as f32, p.height as f32);
    if p.nothing { return (Sprite::NULL, 1.0); }
    let rgba = core::mem::take(&mut *p.rgba.lock().unwrap_or_else(|e| e.into_inner()));
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(p.width as i32, p.height as i32, TextureFormat::RGBA32, false);
    t.set_wrapMode(TextureWrapMode::Clamp);
    t.LoadRawTextureData_IntPtr_Int32(rgba.as_ptr() as usize, rgba.len() as i32);
    t.Apply_Boolean_Boolean(false, true);
    keep(t);
    let (pivot, stage) = on_stage(w, h, p.crop);
    let s = crate::art::cut(t, crate::art::whole(t), pivot, 100.0);
    keep(s);
    (s, STAGE * 100.0 / stage * if p.dark { 12.0 } else { 1.0 })
}
/// Pivot that puts a cut out picture where it was on the stage, and the width of the stage.
fn on_stage(w: f32, h: f32, crop: Option<Crop>) -> (Vector2, f32) {
    let Some(c) = crop else { return (v2(0.5, 0.5), w) };
    let (sw, sh) = (c.stage_w as f32, c.stage_h as f32);
    (v2((sw * 0.5 - c.x as f32) / w, (sh * 0.5 - (sh - c.y as f32 - h)) / h), sw)
}
/// Nearly black at nine places: the lights are out, the picture has to cover wide screens as well.
fn is_dark(rgba: &[u8], w: usize, h: usize) -> bool {
    w >= 3 && h >= 3 && (0..9).all(|i| { let o = ((h * (2 * (i / 3) + 1) / 6) * w + w * (2 * (i % 3) + 1) / 6) * 4; rgba[o + 3] >= 250 && rgba[o..o + 3].iter().all(|c| *c <= 24) })
}
fn unpack(png: &[u8]) -> Option<Picture> {
    let p = crate::png::decode(png).ok()?;
    let nothing = p.width < 2 || p.height < 2 || p.rgba.chunks_exact(4).all(|c| c[3] == 0);
    Some(Picture { width: p.width as u32, height: p.height as u32, crop: p.crop, dark: is_dark(&p.rgba, p.width as usize, p.height as usize), nothing, rgba: Mutex::new(if nothing { Vec::new() } else { p.rgba }) })
}
fn work(s: &Shared) {
    use std::hash::Hasher;
    let mut w = s.lock();
    loop {
        if w.stop { return; }
        // too late for these: straight to the one that is shown
        while w.jobs.front().is_some_and(|j| j.frame < w.seen) { w.jobs.pop_front(); }
        let Some(next) = w.jobs.front().map(|j| j.frame) else { return };
        if next > w.seen + AHEAD { w = s.more.wait(w).unwrap_or_else(|e| e.into_inner()); continue; }
        let Some(j) = w.jobs.pop_front() else { return };
        drop(w);
        let png = j.place.read().unwrap_or_default();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        h.write(&png);
        let key = h.finish();
        w = s.lock();
        let mut p = w.known.get(&key).and_then(Weak::upgrade);
        if p.is_none() && !w.stop {
            drop(w);
            let made = std::panic::catch_unwind(|| unpack(&png)).ok().flatten();
            w = s.lock();
            // another thread was as fast with the same picture
            p = w.known.get(&key).and_then(Weak::upgrade).or_else(|| made.map(Arc::new));
        }
        if j.frame == 0 { w.first = w.first.saturating_sub(1); }
        if let Some(p) = p.filter(|_| !w.stop) { w.known.insert(key, Arc::downgrade(&p)); w.done.insert((j.frame, j.layer), p); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cut_out_pictures_stay_where_they_were() {
        assert_eq!(on_stage(1280.0, 800.0, None).0, v2(0.5, 0.5));
        // 100x50 at the upper left corner: the middle of the stage lies 640 to the right and 400 below the upper edge
        let (p, w) = on_stage(100.0, 50.0, Some(Crop { stage_w: 1280, stage_h: 800, x: 0, y: 0 }));
        assert!((p.x - 6.4).abs() < 1e-4 && (p.y - (400.0 - 750.0) / 50.0).abs() < 1e-4 && w == 1280.0);
    }
    #[test]
    fn lights_out() {
        let mut p = [10u8, 10, 10, 255].repeat(9 * 9);
        assert!(is_dark(&p, 9, 9));
        p[(4 * 9 + 4) * 4] = 200;
        assert!(!is_dark(&p, 9, 9));
    }
}
