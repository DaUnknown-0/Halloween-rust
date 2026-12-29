//! The moving pictures of a costume. Two threads read, unpack and shrink them, the first picture of every costume with its colour before everything
//! else, so nothing stands around grey (the wardrobe asks for dozens at once); the main thread only hands them to the graphics card.
use super::Costume;
use crate::dxt::{self, Packed};
use crate::prelude::*;
use common::store::Place;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

const IDLE: usize = 16;
const WALK: usize = 12;
const LONGEST_WALK: usize = 96;
const THREADS: usize = 2;
/// Milliseconds per frame on the main thread.
const BUDGET: f32 = 2.0;

pub type Strip = Rc<[Held<Sprite>]>;
/// Empty until somebody wears it; a picture is null until it has arrived.
#[derive(Default)]
pub struct Strips {
    tried: bool, moved: bool, coloured: bool,
    pub idle: Option<Strip>, pub idle_acc: Option<Strip>, pub walk: Option<Strip>, pub walk_acc: Option<Strip>, pub climb_acc: Option<Strip>, pub body: Option<Strip>, pub body_acc: Option<Strip>,
}
impl Strips {
    fn all(self) -> impl Iterator<Item = Strip> { [self.idle, self.idle_acc, self.walk, self.walk_acc, self.climb_acc, self.body, self.body_acc].into_iter().flatten() }
    /// The picture of the loop that may be shown at this time: the first one until the wanted one is here with its colour.
    pub fn idle_at(&self, i: usize) -> Option<(Sprite, usize)> {
        let l = self.idle.as_ref()?;
        let i = i % l.len();
        let here = l[i].get().alive() && (!self.coloured || at(&self.idle_acc, i).is_some());
        let i = if here { i } else { 0 };
        l[i].get().live().map(|s| (s, i))
    }
    /// Nothing may show them any more.
    pub fn release(self) { for s in self.all() { S.open.borrow_mut().retain(|_, o| !Rc::ptr_eq(&o.0, &s)); for s in s.iter() { drop_picture(s.take()); } } }
    /// Pictures that are here, and all that will be.
    pub fn count(&self) -> (usize, usize) { [&self.idle, &self.idle_acc, &self.walk, &self.walk_acc, &self.climb_acc, &self.body, &self.body_acc].into_iter().flatten().fold((0, 0), |(n, all), s| (n + s.iter().filter(|s| s.get().alive()).count(), all + s.len())) }
}
pub fn drop_picture(s: Sprite) { if let Some(s) = s.live() { let t = s.texture(); UObject::Destroy(s); if t.alive() { UObject::Destroy(t); } } }
pub fn at(s: &Option<Strip>, i: usize) -> Option<Sprite> { s.as_ref()?.get(i)?.get().live() }

/// A picture on the head: the middle of the 450 wide figure lies at 53 % and the neck at 57.5 %, also when there is more room at the sides.
pub fn place(w: f32, h: f32) -> (Vector2, f32) {
    let base = w.min(h * (450.0 / 562.0));
    (v2(((w - base) * 0.5 + 0.53 * base) / w, 0.575), base * 0.375)
}
/// The same right now, for the ones The Other Roles shows.
pub fn picture(of: &Season, file: &str) -> Sprite {
    let Some(d) = of.read(file) else { return Sprite::NULL };
    match crate::png::decode(&d) { Ok(p) => sprite(&dxt::pack(&p)), Err(e) => { of.warn(format!("[Costumes] {file}: {e}")); Sprite::NULL } }
}
fn sprite(p: &Packed) -> Sprite {
    let (w, h) = (p.width as f32, p.height as f32);
    let Some(t) = game::blocks::upload(p.width as i32, p.height as i32, true, TextureFormat::DXT5, &p.data) else { return Sprite::NULL };
    keep(t);
    let (pivot, ppu) = place(w, h);
    let s = crate::art::cut(t, Rect::new(0.0, 0.0, w, h), pivot, ppu);
    keep(s);
    s
}

/// The loop, once somebody wears it.
pub fn still(c: &'static Costume) {
    if c.strips.borrow().tried { return; }
    c.strips.borrow_mut().tried = true;
    let shelf = c.home.is.of.store().shelf();
    let find = |part: &str, n: usize| -> Vec<Option<Place>> { (1..=n).map(|i| shelf.place(&c.file(&format!("{part}{i}")))).collect() };
    let idle = leading(find("", IDLE));
    if idle.is_empty() { return c.home.warn(format!("{}: idle frames missing - hat stays static.", c.name)); }
    let n = idle.len();
    let acc = if c.look.get().accent { find("acc_", n) } else { Vec::new() };
    let mut s = c.strips.borrow_mut();
    s.idle = want(idle, 0, 1);
    s.coloured = acc.len() == n && acc.iter().all(Option::is_some);
    if acc.first().is_some_and(Option::is_some) { s.idle_acc = want(acc, 0, 1); }
}
/// The walk, once it is on a player and not in a menu.
pub fn moving(c: &'static Costume) {
    if c.strips.borrow().moved || c.strips.borrow().idle.is_none() { return; }
    c.strips.borrow_mut().moved = true;
    let shelf = c.home.is.of.store().shelf();
    let look = c.look.get();
    let one = |part: &str| shelf.place(&c.file(part));
    let find = |part: &str, n: usize| -> Vec<Option<Place>> { (1..=n).map(|i| one(&format!("{part}{i}"))).collect() };
    let first = |l: Vec<Option<Place>>| if l.first().is_some_and(Option::is_some) { l } else { Vec::new() };
    let walk = if look.still_walk { leading(find("walk_", LONGEST_WALK)) } else { let l = find("walk_", WALK); if l.iter().any(Option::is_some) { l } else { Vec::new() } };
    let walk_acc = if look.accent { first(find("walk_acc_", walk.len())) } else { Vec::new() };
    let climb = if look.accent { first(vec![one("climb_acc")]) } else { Vec::new() };
    let (body, body_acc) = if c.special.is_some() { let b = first(find("body_", IDLE)); let a = if b.is_empty() { Vec::new() } else { first(find("body_acc_", IDLE)) }; (b, a) } else { (Vec::new(), Vec::new()) };
    let mut s = c.strips.borrow_mut();
    s.walk = want(walk, 2, 2);
    s.walk_acc = want(walk_acc, 2, 2);
    s.climb_acc = want(climb, 2, 2);
    s.body = want(body, 1, 1);
    s.body_acc = want(body_acc, 1, 1);
}
fn leading(l: Vec<Option<Place>>) -> Vec<Option<Place>> { l.into_iter().take_while(Option::is_some).collect() }

// ---------------------------------------------------------------------------------------------- the threads

/// What is wanted, the most urgent first: how urgent, then in turn.
type Wanted = BTreeMap<(u8, u32), Place>;
#[derive(Default)]
struct Shared { wanted: Wanted, done: Vec<(u32, Option<Packed>)>, threads: usize }
struct State { shared: RefCell<Option<Arc<Mutex<Shared>>>>, open: RefCell<BTreeMap<u32, (Strip, usize)>>, next: Cell<u32>, shown: Cell<u32>, ms: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { shared: RefCell::new(None), open: RefCell::new(BTreeMap::new()), next: Cell::new(0), shown: Cell::new(0), ms: Cell::new(0.0) });

/// `first` and `rest`: how urgent the first picture is and the others are, 0 before 1.
fn want(files: Vec<Option<Place>>, first: u8, rest: u8) -> Option<Strip> {
    if files.is_empty() { return None; }
    let strip: Strip = files.iter().map(|_| Held::new(Sprite::NULL)).collect::<Vec<_>>().into();
    let shared = S.shared.borrow_mut().get_or_insert_default().clone();
    let mut q = shared.lock().unwrap_or_else(|e| e.into_inner());
    for (i, f) in files.into_iter().enumerate() {
        let Some(f) = f else { continue };
        let id = S.next.replace(S.next.get().wrapping_add(1));
        S.open.borrow_mut().insert(id, (strip.clone(), i));
        q.wanted.insert((if i == 0 { first } else { rest }, id), f);
    }
    while q.threads < THREADS && q.threads < q.wanted.len() { q.threads += 1; let to = shared.clone(); std::thread::spawn(move || work(&to)); }
    UPLOAD.wake();
    Some(strip)
}
fn work(s: &Mutex<Shared>) {
    let lock = || s.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        let next = { let mut q = lock(); let n = q.wanted.pop_first(); if n.is_none() { q.threads -= 1; } n };
        let Some(((_, id), place)) = next else { return };
        let made = std::panic::catch_unwind(|| place.read().and_then(|d| crate::png::decode(&d).ok()).map(|p| dxt::pack(&p))).ok().flatten();
        lock().done.push((id, made));
    }
}
every_frame! { UPLOAD @2; when { crate::any() } while { !S.open.borrow().is_empty() } {
    il2::frame::stay();
    let Some(shared) = S.shared.borrow().clone() else { return };
    let begin = engine::real_time();
    let spent = || (engine::real_time() - begin) * 1000.0;
    while spent() < BUDGET {
        let next = { let mut q = shared.lock().unwrap_or_else(|e| e.into_inner()); if q.done.is_empty() { None } else { Some(q.done.remove(0)) } };
        let Some((id, made)) = next else { break };
        let Some((strip, i)) = S.open.borrow_mut().remove(&id) else { continue };
        if let Some(p) = made { strip[i].set(sprite(&p)); S.shown.set(S.shown.get() + 1); }
    }
    S.ms.set(S.ms.get() + spent());
    if S.open.borrow().is_empty() {
        if let Some(s) = crate::all().first() { s.info(format!("[Costumes] frames loaded: {} pictures, {:.0} ms on the main thread in total", S.shown.take(), S.ms.take())); }
    }
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wide_pictures_keep_the_figure_in_place() {
        let (p, ppu) = place(450.0, 562.0);
        assert!((p.x - 0.53).abs() < 1e-4 && (ppu - 168.75).abs() < 0.01);
        // 75 pixels more on both sides: same figure, same size
        let (p, ppu) = place(600.0, 562.0);
        assert!((p.x * 600.0 - (75.0 + 0.53 * 450.0)).abs() < 0.1 && (ppu - 168.75).abs() < 0.01);
    }
}
