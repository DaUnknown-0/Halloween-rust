//! Pictures of the maps, tasks and buttons. Big ones come as `.atx`: blocks the graphics card reads as they are, unpacked on another thread and
//! handed over without a copy in main memory. Everything of a map goes when another one is chosen or the lobby is left (`release`).
//! ```ignore
//! let s = art::task("task_dust.png", 100.0, v2(0.5, 0.5));       // a picture of a task, of this map or of Atlas
//! let s = art::own("sab_smoke.png", Size::Wide(2.0), Look::SOFT); // kept for the whole session
//! ```
use crate::map::Def;
use crate::maps::{self, Files, Reader};
use game::*;
use il2::prelude::*;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::thread::JoinHandle;

/// How many pixels of a 4x4 block one can stand on: opacity 170 or more.
pub struct Mask { pub w: i32, pub h: i32, solid: Vec<u8> }
impl Mask {
    /// 0..=16, 0 outside
    pub fn at(&self, x: i32, y: i32) -> u8 { if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.solid[(y * self.w + x) as usize] } }
    pub fn new(w: i32, h: i32, solid: Vec<u8>) -> Mask { assert_eq!(solid.len(), (w * h) as usize); Mask { w, h, solid } }
    fn of_pixels(px: &[Color32], w: i32, h: i32) -> Mask {
        let (bw, bh) = ((w + 3) / 4, (h + 3) / 4);
        let mut solid = vec![0; (bw * bh) as usize];
        for (i, p) in px.iter().enumerate() { if p.a >= 170 { let i = i as i32; solid[(i / w / 4 * bw + i % w / 4) as usize] += 1; } }
        Mask { w: bw, h: bh, solid }
    }
    fn of_blocks(p: &Packed) -> Mask {
        let (w, h) = ((p.w + 3) / 4, (p.h + 3) / 4);
        let count = |b: &[u8]| -> u8 {
            if p.format == TextureFormat::DXT1 {
                let (c0, c1) = (u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]]));
                let index = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
                return if c0 > c1 { 16 } else { (0..16).filter(|k| index >> (2 * k) & 3 != 3).count() as u8 };
            }
            let (a0, a1) = (b[0] as u32, b[1] as u32);
            let mut a = [a0, a1, 0, 0, 0, 0, 0, 255];
            if a0 > a1 { for k in 2..8 { a[k] = ((8 - k as u32) * a0 + (k as u32 - 1) * a1) / 7; } } else { for k in 2..6 { a[k] = ((6 - k as u32) * a0 + (k as u32 - 1) * a1) / 5; } }
            let bits = b[2..8].iter().rev().fold(0u64, |n, x| n << 8 | *x as u64);
            (0..16).filter(|k| a[(bits >> (3 * k) & 7) as usize] >= 170).count() as u8
        };
        Mask { w, h, solid: p.data.chunks_exact(p.block()).take((w * h) as usize).map(count).collect() }
    }
}

struct Packed { w: i32, h: i32, mips: i32, format: TextureFormat, data: Vec<u8> }
impl Packed {
    fn block(&self) -> usize { if self.format == TextureFormat::DXT1 { 8 } else { 16 } }
    fn size(&self) -> usize { (0..self.mips).map(|i| { let part = |n: i32| (((n >> i).max(1) + 3) / 4) as usize; part(self.w) * part(self.h) * self.block() }).sum() }
    /// "ATX1", format, 1, width at 8, height, mips, length unpacked, checksum; then deflate.
    fn read(d: &[u8]) -> Option<Packed> {
        let n = |at: usize| Some(i32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
        let format = TextureFormat(*d.get(4)? as i32);
        if &d[..4] != b"ATX1" || *d.get(5)? != 1 || !(format == TextureFormat::DXT1 || format == TextureFormat::DXT5) { return None; }
        let mut p = Packed { w: n(8)?, h: n(12)?, mips: n(16)?, format, data: Vec::new() };
        if !(1..=16384).contains(&p.w) || !(1..=16384).contains(&p.h) || !(1..=15).contains(&p.mips) || p.size() != n(20)? as usize { return None; }
        p.data = kit::zip::inflate(d.get(28..)?, p.size()).ok()?;
        Some(p)
    }
    fn upload(self) -> Texture2D {
        let t = Texture2D::new_Int32_Int32_TextureFormat_Int32_Boolean(self.w, self.h, self.format, self.mips, false);
        t.LoadRawTextureData_IntPtr_Int32(self.data.as_ptr() as usize, self.data.len() as i32);
        t.Apply_Boolean_Boolean(false, true);
        t
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Of { Atlas, Map, Task }
struct Row { tex: Gc<Texture2D>, mask: Option<Rc<Mask>>, of: Of }
struct State {
    rows: RefCell<BTreeMap<String, Row>>, sprites: RefCell<BTreeMap<String, (Gc<Sprite>, Of)>>, ahead: RefCell<BTreeMap<String, JoinHandle<Option<Packed>>>>,
    told: RefCell<Vec<String>>, marker: Held<Sprite>,
}
static S: MainCell<State> = MainCell::new(State { rows: RefCell::new(BTreeMap::new()), sprites: RefCell::new(BTreeMap::new()), ahead: RefCell::new(BTreeMap::new()), told: RefCell::new(Vec::new()), marker: Held::new(Sprite::NULL) });

/// The files of the map that is being played, or chosen; those of Atlas when there is none.
fn files() -> Rc<dyn Files> { crate::choice::entry().map_or_else(maps::own, |e| e.files.clone()) }
fn stem(file: &str) -> &str { file.rsplit_once('.').map_or(file, |s| s.0) }
fn loaded(name: &str) -> Option<Texture2D> { S.rows.borrow().get(name).and_then(|r| r.tex.get().live()) }
fn put(name: &str, tex: Texture2D, mask: Option<Mask>, of: Of) -> Texture2D {
    keep(tex);
    S.rows.borrow_mut().insert(name.into(), Row { tex: Gc::new(tex), mask: mask.map(Rc::new), of });
    tex
}
fn dress(t: Texture2D, wrap: TextureWrapMode, filter: FilterMode) { t.set_wrapMode(wrap); t.set_filterMode(filter); }
/// A png or jpg, still readable.
fn decode(data: &[u8], mips: bool) -> Option<Texture2D> {
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::ARGB32, mips);
    if ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(data), false) { return Some(t); }
    UObject::Destroy(t);
    None
}
fn shrink(t: Texture2D) { t.Compress(false); t.Apply_Boolean_Boolean(false, true); }
fn once(name: &str) -> bool { let mut l = S.told.borrow_mut(); let new = !l.iter().any(|n| n == name); if new { l.push(name.into()); } new }

fn start(name: &str, r: Reader) { S.ahead.borrow_mut().insert(name.into(), std::thread::spawn(move || Packed::read(&r()?))); }
/// Begins to unpack a picture of a map. False when there is nothing to unpack (a plain png, or not here yet).
pub fn prepare(name: &str) -> bool {
    let name = stem(name);
    if loaded(name).is_some() || S.ahead.borrow().contains_key(name) { return true; }
    let Some(r) = files().open(&format!("{name}.atx")).filter(|_| crate::live::image(name).is_none()) else { return false };
    start(name, r);
    true
}
/// `picture` would not have to wait.
pub fn prepared(name: &str) -> bool { S.ahead.borrow().get(stem(name)).is_none_or(|j| j.is_finished()) }
pub fn is_loaded(name: &str) -> bool { loaded(stem(name)).is_some() }
/// There, in the DLL, on the disk, or at least coming.
pub fn exists(file: &str) -> bool { let (f, s) = (files(), stem(file)); [&format!("{s}.atx"), file].iter().any(|n| f.open(n).is_some() || f.waiting(n)) }

/// A picture of the map that is being played, `museum_floor_3`, with mips and in blocks. NULL while it is not here.
pub fn picture(file: &str) -> Texture2D {
    let name = stem(file);
    if let Some(t) = loaded(name) { return t; }
    let wants_mask = name.contains("_consoles_");
    let plain = |data: &[u8]| {
        let t = decode(data, true)?;
        let mask = wants_mask.then(|| Mask::of_pixels(t.GetPixels32().slice(), t.width(), t.height()));
        shrink(t);
        Some((t, mask))
    };
    let ahead = S.ahead.borrow_mut().remove(name);
    let f = files();
    let packed = || ahead.and_then(|j| j.join().ok().flatten()).or_else(|| f.open(&format!("{name}.atx")).and_then(|r| Packed::read(&r()?))).map(|p| { let mask = wants_mask.then(|| Mask::of_blocks(&p)); (p.upload(), mask) });
    let made = crate::live::image(name).and_then(|d| plain(&d)).or_else(packed).or_else(|| ["png", "jpg"].iter().find_map(|x| f.open(&format!("{name}.{x}"))).and_then(|r| plain(&r()?)));
    let Some((t, mask)) = made else {
        if once(name) { if f.waiting(&format!("{name}.atx")) { warning!("[Atlas] {name} not downloaded yet, filled in when it arrives"); } else { error!("[Atlas] picture missing: {name}"); } }
        return Texture2D::NULL;
    };
    dress(t, TextureWrapMode::Clamp, FilterMode::Trilinear);
    put(name, t, mask, Of::Map)
}
pub fn mask(name: &str) -> Option<Rc<Mask>> { S.rows.borrow().get(stem(name)).and_then(|r| r.mask.clone()) }
pub fn floor_name(d: &Def, i: i32) -> String { format!("{}_floor_{i}", d.prefix) }
pub fn props_name(d: &Def, i: i32) -> String { format!("{}_props_{i}", d.prefix) }
pub fn consoles_name(d: &Def, i: i32) -> String { format!("{}_consoles_{i}", d.prefix) }

/// A part of a picture as a sprite nobody but the caller knows. It has to be destroyed (`place::keep` does it with the round).
pub fn cut(t: Texture2D, at: Rect, pivot: Vector2, ppu: f32) -> Sprite { Sprite::Create_Texture2D_Rect_Vector2_Single_UInt32_SpriteMeshType(t, at, pivot, ppu, 0, SpriteMeshType::FullRect) }
pub fn whole(t: Texture2D) -> Rect { Rect::new(0.0, 0.0, t.width() as f32, t.height() as f32) }
fn sprite(key: String, of: Of, make: impl FnOnce() -> Sprite) -> Sprite {
    if let Some(s) = S.sprites.borrow().get(&key).and_then(|s| s.0.get().live()) { return s; }
    let s = make();
    if s.alive() { keep(s); S.sprites.borrow_mut().insert(key, (Gc::new(s), of)); }
    s
}
pub fn floor(d: &Def, i: i32) -> Sprite {
    let name = floor_name(d, i);
    sprite(name.clone(), Of::Map, || picture(&name).live().map_or(Sprite::NULL, |t| cut(t, whole(t), Vector2::ZERO, d.floor_ppm)))
}
/// The overview of a map, `width` units wide.
pub fn overview(d: &Def, width: f32) -> Sprite {
    let file = d.minimap.clone().unwrap_or_else(|| format!("{}_minimap.png", d.prefix));
    sprite(format!("{file}@{width:.3}"), Of::Map, || {
        let Some(t) = crate::live::image(stem(&file)).map(|d| d.to_vec()).or_else(|| files().open(&file).and_then(|r| r())).and_then(|x| decode(&x, false)) else { error!("[Atlas] picture missing: {file}"); return Sprite::NULL };
        dress(t, TextureWrapMode::Clamp, FilterMode::Bilinear);
        t.Apply_Boolean_Boolean(false, true);
        put(&file, t, None, Of::Map);
        Sprite::Create_Texture2D_Rect_Vector2_Single(t, whole(t), v2(0.5, 0.5), t.width() as f32 / width)
    })
}
/// The texture of a task picture: sharp, without mips. Of this map if it has one, else of Atlas.
pub fn task_texture(file: &str) -> Texture2D {
    if let Some(t) = loaded(file) { return t; }
    let f = files();
    let data = crate::live::image(stem(file)).map(|d| d.to_vec()).or_else(|| f.open(file).or_else(|| maps::own().open(file)).and_then(|r| r()));
    let Some(t) = data.and_then(|x| decode(&x, false)) else {
        if once(file) { if f.waiting(file) { warning!("[Atlas] {file} not downloaded yet, shown when it arrives"); } else { error!("[Atlas] picture missing: {file}"); } }
        return Texture2D::NULL;
    };
    dress(t, TextureWrapMode::Clamp, FilterMode::Bilinear);
    t.Apply_Boolean_Boolean(false, true);
    put(file, t, None, Of::Task)
}
pub fn task(file: &str, ppu: f32, pivot: Vector2) -> Sprite {
    sprite(format!("{file}@{ppu:.1}@{:.3},{:.3}", pivot.x, pivot.y), Of::Task, || task_texture(file).live().map_or(Sprite::NULL, |t| cut(t, whole(t), pivot, ppu)))
}
/// Is there such a picture for a task, here and now?
pub fn has_task(file: &str) -> bool { loaded(file).is_some() || files().open(file).is_some() || maps::own().open(file).is_some() }
/// Has Atlas itself such a picture?
pub fn exists_own(file: &str) -> bool { maps::own().open(file).is_some() }
/// The pixels of a task picture, for games that scratch or wipe. The texture belongs to the caller.
pub fn task_copy(file: &str) -> Texture2D { files().open(file).or_else(|| maps::own().open(file)).and_then(|r| r()).and_then(|x| decode(&x, false)).inspect(|t| keep(*t)).unwrap_or(Texture2D::NULL) }

/// The button or the icon of a map, `width` units wide. Kept for the whole session.
pub fn button(e: &maps::Entry, file: &str, width: f32) -> Sprite {
    sprite(format!("{}:{file}@{width:.3}", e.key), Of::Atlas, || {
        let name = format!("{}:{file}", e.key);
        let t = loaded(&name).or_else(|| { let t = e.files.open(file).and_then(|r| r()).and_then(|x| decode(&x, true))?; dress(t, TextureWrapMode::Clamp, FilterMode::Trilinear); t.Apply_Boolean_Boolean(false, true); Some(put(&name, t, None, Of::Atlas)) });
        let Some(t) = t else { error!("[Atlas] picture missing: {file}"); return Sprite::NULL };
        cut(t, whole(t), v2(0.5, 0.5), t.width() as f32 / width.max(0.01))
    })
}
/// How a picture of Atlas is kept: with mips, repeated, in blocks, with the colour thrown away (only the opacity counts).
#[derive(Clone, Copy, Default)]
pub struct Look { pub mips: bool, pub repeat: bool, pub blocks: bool, pub white: bool }
impl Look { pub const PLAIN: Look = Look { mips: false, repeat: false, blocks: false, white: false }; pub const SOFT: Look = Look { mips: true, ..Look::PLAIN }; }
/// A picture of Atlas that stays for the session: weather, lamps, signs.
pub fn own_texture(file: &str, look: Look) -> Texture2D {
    let name = format!("own:{file}");
    if let Some(t) = loaded(&name) { return t; }
    let f = maps::own();
    let Some(t) = f.open(file).and_then(|r| r()).and_then(|x| decode(&x, look.mips)) else {
        if once(&name) { if f.waiting(file) { warning!("[Atlas] {file} not downloaded yet, shown when it arrives"); } else { error!("[Atlas] picture missing: {file}"); } }
        return Texture2D::NULL;
    };
    dress(t, if look.repeat { TextureWrapMode::Repeat } else { TextureWrapMode::Clamp }, if look.mips { FilterMode::Trilinear } else { FilterMode::Bilinear });
    if look.white { let px: Vec<Color32> = t.GetPixels32().iter().map(|p| Color32 { r: 255, g: 255, b: 255, a: p.a }).collect(); t.SetPixels32(colors32(&px)); }
    if look.blocks { shrink(t); } else { t.Apply_Boolean_Boolean(look.mips, true); }
    put(&name, t, None, Of::Atlas)
}
/// The same as a sprite, `width` units wide, held in the middle.
pub fn own(file: &str, width: f32, look: Look) -> Sprite {
    sprite(format!("own:{file}@{width:.3}"), Of::Atlas, || own_texture(file, look).live().map_or(Sprite::NULL, |t| cut(t, whole(t), v2(0.5, 0.5), t.width() as f32 / width.max(0.01))))
}
/// Stands where a console of the game has no picture of its own.
pub fn marker() -> Sprite {
    if let Some(s) = S.marker.get().live() { return s; }
    let inside = |x: f32, y: f32, l: f32, r: f32, b: f32, t: f32| x >= l && x < r && y >= b && y < t;
    let t = common::ui::paint_colors(48, 48, |x, y| {
        let y = 48.0 - y;
        let c = |r: u8, g: u8, b: u8| Color::rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        if inside(x, y, 11.0, 37.0, 16.0, 31.0) { c(207, 144, 54) } else if inside(x, y, 4.0, 44.0, 4.0, 38.0) { c(74, 82, 94) } else if inside(x, y, 1.0, 47.0, 1.0, 41.0) { c(13, 15, 18) } else { Color::CLEAR }
    });
    t.set_filterMode(FilterMode::Point);
    keep(t);
    let s = cut(t, whole(t), v2(0.5, 0.3), 48.0 / 0.6);
    keep(s);
    S.marker.set(s);
    s
}

fn throw(gone: impl Fn(&str, Of) -> bool) -> usize {
    S.sprites.borrow_mut().retain(|k, (s, of)| { let g = gone(k, *of); if g && s.get().alive() { UObject::Destroy(s.get()); } !g });
    let mut n = 0;
    S.rows.borrow_mut().retain(|k, r| { let g = gone(k, r.of); if g && r.tex.get().alive() { UObject::Destroy(r.tex.get()); n += 1; } !g });
    n
}
/// Everything of the map and its tasks.
pub fn release() {
    S.ahead.borrow_mut().clear();
    let n = throw(|_, of| of != Of::Atlas);
    if n > 0 { info!("[Atlas] released {n} texture(s) of the map."); }
}
/// Those of the map that was chosen before.
pub fn release_others(prefix: &str) { let n = throw(|k, of| of == Of::Task || (of == Of::Map && !k.strip_prefix(prefix).is_some_and(|r| r.starts_with('_')))); if n > 0 { info!("[Atlas] released {n} texture(s) of the map before."); } }
/// The pictures of the tasks: nobody opens one between two rounds.
pub fn release_tasks() { throw(|_, of| of == Of::Task); }
/// A corrected picture arrived: the next one who asks gets that.
pub fn forget(name: &str) { let name = stem(name); throw(|k, _| k == name || k.strip_prefix(name).is_some_and(|r| r.starts_with('@') || r.starts_with('.'))); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_say_what_is_solid() {
        // DXT5: first block opaque, second empty, third half (indices 0 and 1 in turns)
        let half = 0o1010101010101010u64;
        let mut data = vec![255, 0]; data.extend(&0u64.to_le_bytes()[..6]); data.extend([0; 8]);
        data.extend([0, 0]); data.extend(&0u64.to_le_bytes()[..6]); data.extend([0; 8]);
        data.extend([255, 0]); data.extend(&half.to_le_bytes()[..6]); data.extend([0; 8]);
        let p = Packed { w: 12, h: 4, mips: 1, format: TextureFormat::DXT5, data };
        assert_eq!(p.size(), 48);
        let m = Mask::of_blocks(&p);
        assert_eq!([m.at(0, 0), m.at(1, 0), m.at(2, 0), m.at(3, 0), m.at(0, -1)], [16, 0, 8, 0, 0]);
        assert_eq!(Packed { w: 8, h: 8, mips: 4, format: TextureFormat::DXT1, data: vec![] }.size(), (4 + 1 + 1 + 1) * 8);
    }
    #[test]
    fn a_picture_that_is_none() { assert!(Packed::read(b"").is_none() && Packed::read(&[0; 40]).is_none()); assert_eq!((stem("a.b.png"), stem("x")), ("a.b", "x")); }
}
