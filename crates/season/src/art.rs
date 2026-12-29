//! Pictures of the two mods, by the name they have in the packages ("hw2026.omens.bell.png", "hats.hw_x_icon.png"). Kept for the whole session.
//! ```ignore
//! let s = SEASON.sprite("hw2026.omens.bell.png", 1.2, v2(0.5, 0.5));      // 1.2 units wide; null while the package is not here
//! let t = SEASON.texture("hw2026.omens.bell.png");
//! SEASON.embed(&[("hats.hw_x_icon.png", include_bytes!("../res/x.png"))]);  // files that travel inside the DLL, same names
//! let d = SEASON.read("omens.map.json");                                   // any file: package first, then the DLL
//! ```
use crate::prelude::*;
use std::borrow::Cow;
use std::collections::BTreeMap;

pub(crate) struct State { inside: RefCell<BTreeMap<&'static str, &'static [u8]>>, tex: RefCell<BTreeMap<String, Gc<Texture2D>>>, sprites: RefCell<BTreeMap<String, Gc<Sprite>>>, bad: RefCell<Vec<String>> }
impl State { pub(crate) const fn new() -> MainCell<State> { MainCell::new(State { inside: RefCell::new(BTreeMap::new()), tex: RefCell::new(BTreeMap::new()), sprites: RefCell::new(BTreeMap::new()), bad: RefCell::new(Vec::new()) }) } }

pub fn fit(t: Texture2D, wrap: TextureWrapMode) { t.set_wrapMode(wrap); t.set_filterMode(FilterMode::Bilinear); }
/// A png or jpg as it is, its pixels still readable. The caller owns it.
pub fn decode(data: &[u8]) -> Option<Texture2D> {
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::ARGB32, false);
    if ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(data), false) { fit(t, TextureWrapMode::Clamp); return Some(t); }
    UObject::Destroy(t);
    None
}
/// A part of a picture, counted from the lower left. The caller owns it.
pub fn cut(t: Texture2D, at: Rect, pivot: Vector2, ppu: f32) -> Sprite { Sprite::Create_Texture2D_Rect_Vector2_Single_UInt32_SpriteMeshType(t, at, pivot, ppu.max(0.01), 0, SpriteMeshType::FullRect) }
pub fn whole(t: Texture2D) -> Rect { Rect::new(0.0, 0.0, t.width() as f32, t.height() as f32) }

impl Season {
    /// Files that are part of the DLL.
    pub fn embed(&self, files: &[(&'static str, &'static [u8])]) { self.art.inside.borrow_mut().extend(files.iter().copied()); }
    pub fn read(&self, file: &str) -> Option<Cow<'static, [u8]>> {
        if let Some(b) = self.is.store.read(file) { return Some(Cow::Owned(b)); }
        self.art.inside.borrow().get(file).map(|b| Cow::Borrowed(*b))
    }
    pub(crate) fn inside(&self, file: &str) -> Option<&'static [u8]> { self.art.inside.borrow().get(file).copied() }
    pub fn has(&self, file: &str) -> bool { self.art.inside.borrow().contains_key(file) || self.is.store.exists(file) }
    /// Not here yet, but its package is still coming. False when nobody will ever bring it.
    pub fn coming(&self, file: &str) -> bool { !self.has(file) && self.is.store.pending(file) }
    /// Its pixels cannot be read any more; `decode(&SEASON.read(file)?)` gives a copy that can.
    pub fn texture(&self, file: &str) -> Texture2D {
        if let Some(t) = self.art.tex.borrow().get(file).and_then(|t| t.get().live()) { return t; }
        if self.art.bad.borrow().iter().any(|f| f == file) { return Texture2D::NULL; }
        let Some(data) = self.read(file) else { return Texture2D::NULL };
        let Some(t) = decode(&data) else { self.warn(format!("[Assets] {file} is no picture")); self.art.bad.borrow_mut().push(file.into()); return Texture2D::NULL };
        t.Apply_Boolean_Boolean(false, true);
        keep(t);
        self.art.tex.borrow_mut().insert(file.into(), Gc::new(t));
        t
    }
    /// `width` units wide.
    pub fn sprite(&self, file: &str, width: f32, pivot: Vector2) -> Sprite { self.made(&format!("{file}@{width:.3}@{:.3},{:.3}", pivot.x, pivot.y), || { let t = self.texture(file).live()?; Some(cut(t, whole(t), pivot, t.width() as f32 / width.max(0.01))) }) }
    /// The same with pixels per unit.
    pub fn sprite_ppu(&self, file: &str, ppu: f32, pivot: Vector2) -> Sprite { self.made(&format!("{file}#{ppu:.3}@{:.3},{:.3}", pivot.x, pivot.y), || { let t = self.texture(file).live()?; Some(cut(t, whole(t), pivot, ppu)) }) }
    /// A sprite under a name of one's own, made once: drawn ones, parts of a sheet.
    pub fn made(&self, key: &str, make: impl FnOnce() -> Option<Sprite>) -> Sprite {
        if let Some(s) = self.art.sprites.borrow().get(key).and_then(|s| s.get().live()) { return s; }
        let Some(s) = make().and_then(|s| s.live()) else { return Sprite::NULL };
        keep(s);
        self.art.sprites.borrow_mut().insert(key.into(), Gc::new(s));
        s
    }
    /// Lets go of every picture whose name begins like this, for big ones that only one round needs. Nothing may show them any more.
    pub fn let_go(&self, prefix: &str) -> usize {
        self.art.sprites.borrow_mut().retain(|k, s| { let gone = k.starts_with(prefix); if gone { if let Some(s) = s.get().live() { UObject::Destroy(s); } } !gone });
        let mut n = 0;
        self.art.tex.borrow_mut().retain(|k, t| { let gone = k.starts_with(prefix); if gone { if let Some(t) = t.get().live() { UObject::Destroy(t); n += 1; } } !gone });
        n
    }
}
il2::on_test! {
    // pic <Halloween|ColdCase> <file>: is it here, how big
    "pic" => |a| {
        let (Some(of), Some(file)) = (a.first(), a.get(1)) else { return "?".into() };
        let Some(s) = crate::all().into_iter().find(|s| s.is.short.replace(' ', "") == *of) else { return "no such mod".into() };
        s.texture(file).live().map_or_else(|| format!("missing, coming {}", s.coming(file)), |t| format!("{}x{}", t.width(), t.height()))
    };
}
