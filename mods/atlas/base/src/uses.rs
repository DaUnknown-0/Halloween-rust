//! Places in the world where the use button does something of ours. When the player stands at one, the button shows our picture and our word.
//! ```ignore
//! let s = uses::spot(v2(3.0, 4.0), 1.6, "RIDE", "task_ride_button.png", || board());   // goes with the round
//! s.on(free_seats() > 0);          // there or not
//! s.ready(false);                  // there, but grey
//! ```
use crate::{art, frame, place};
use common::now;
use game::*;
use il2::host;
use il2::prelude::*;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub struct Place { at: Cell<Vector2>, radius: Cell<f32>, label: RefCell<String>, icon: Cell<&'static str>, drawn: Cell<Option<fn(f32) -> Sprite>>, first: Cell<bool>, held: Cell<bool>, on: Cell<bool>, ready: Cell<bool>, act: Box<dyn Fn()> }
#[derive(Clone)]
pub struct Spot(Rc<Place>);
impl Spot {
    pub fn on(&self, on: bool) { self.0.on.set(on) }
    pub fn ready(&self, on: bool) { self.0.ready.set(on) }
    pub fn label(&self, l: &str) { if *self.0.label.borrow() != l { *self.0.label.borrow_mut() = l.into(); } }
    pub fn icon(&self, i: &'static str) { self.0.icon.set(i) }
    pub fn go(&self, at: Vector2) { self.0.at.set(at) }
    pub fn radius(&self, r: f32) { self.0.radius.set(r) }
    /// A picture that is drawn and in no file. `f` gets how wide it has to be.
    pub fn drawn(self, f: fn(f32) -> Sprite) -> Spot { self.0.drawn.set(Some(f)); self }
    /// Also when a console of the game is within reach.
    pub fn first(self) -> Spot { self.0.first.set(true); self }
    /// Also while the player cannot move: the way out of a hiding place.
    pub fn held(self) -> Spot { self.0.held.set(true); self }
    /// Before all other places that overlap with it: a repair counts more than the lantern beside it.
    pub fn in_front(self) -> Spot { let mut l = S.all.borrow_mut(); if let Some(i) = l.iter().position(|p| Rc::ptr_eq(p, &self.0)) { let p = l.remove(i); l.insert(0, p); } drop(l); self }
    pub fn remove(&self) { S.all.borrow_mut().retain(|p| !Rc::ptr_eq(p, &self.0)) }
    /// The player could press it now.
    pub fn within(&self) -> bool { self.0.within() }
}
impl Place { fn within(&self) -> bool { self.on.get() && frame::me().is_some_and(|m| (m.at - self.at.get()).sqr_magnitude() < self.radius.get() * self.radius.get()) && (frame::free() || self.held.get() && !frame::meeting()) } }
struct State { all: RefCell<Vec<Rc<Place>>>, now: RefCell<Option<Rc<Place>>>, hooked: Cell<usize>, pet: Cell<bool>, told: RefCell<Vec<Vector2>> }
static S: MainCell<State> = MainCell::new(State { all: RefCell::new(Vec::new()), now: RefCell::new(None), hooked: Cell::new(0), pet: Cell::new(false), told: RefCell::new(Vec::new()) });
static FEATURE: place::Feature = place::Feature::new("use", |_| true, || (), || { S.all.borrow_mut().clear(); leave(); });
pub(crate) fn start() { place::add(&FEATURE) }

/// The first one that was made wins where two overlap.
pub fn spot(at: Vector2, radius: f32, label: &str, icon: &'static str, act: impl Fn() + 'static) -> Spot {
    let p = Rc::new(Place { at: Cell::new(at), radius: Cell::new(radius), label: RefCell::new(label.into()), icon: Cell::new(icon), drawn: Cell::new(None), first: Cell::new(false), held: Cell::new(false), on: Cell::new(true), ready: Cell::new(true), act: Box::new(act) });
    S.all.borrow_mut().push(p.clone());
    Spot(p)
}
/// Host: the sender could have used something here. He walked on while his message travelled.
pub fn host_near(from: PlayerControl, at: Vector2, radius: f32) -> bool { from.alive() && !from.inVent() && common::net::near(from, at, radius, 2.0) }

fn button() -> Option<UseButton> { now::hud()?.UseButton().live() }
// Also on the maps of the game: a crisis there has its stations. Until the button is empty again
every_frame! { AT @4; while { place::active() || !S.all.borrow().is_empty() || !S.told.borrow().is_empty() || S.now.borrow().is_some() } {
    let all = S.all.borrow();
    // cabinets of other mods keep away from these places
    if !all.iter().map(|p| p.at.get()).eq(S.told.borrow().iter().copied()) {
        *S.told.borrow_mut() = all.iter().map(|p| p.at.get()).collect();
        host::set_data("UnknownsAtlas.UseSpots", &host::Managed::text(&S.told.borrow().iter().map(|a| format!("{:.1};{:.1}", a.x, a.y)).collect::<Vec<_>>().join("|")));
    }
    let Some(b) = button() else { return };
    let mut theirs = b.currentTarget().is_null();
    if !theirs { if let Some(m) = frame::me().filter(|m| m.who.closest().is_null() && m.who.CanMove()) { let _ = m; b.SetTarget(IUsable::NULL); theirs = true; } }
    let found = all.iter().find(|p| p.within() && (theirs || p.first.get())).cloned();
    drop(all);
    match found {
        Some(p) => { *S.now.borrow_mut() = Some(p); il2::frame::stay(); dress(b); OURS.store(true, Relaxed); common::atlas::own_button(true); }
        None => leave(),
    }
} }
// The game empties the button again in every physics step: picture, word and colour. While it is ours it stays as it is
static OURS: AtomicBool = AtomicBool::new(false);
patch! { KEEP = UseButton::M_SetTarget, (this: UseButton, target: IUsable); while { OURS.load(Relaxed) } prefix {
    if target.is_null() && this.currentTarget().is_null() && S.hooked.get() == this.0 as usize { Skip } else { Run }
} }
// A pet beside the player: the game would show the pet button instead in every physics step. A click between that step and our next frame went
// nowhere, because the use button was off
patch! { NO_PET = HudManager::M_ToggleUseAndPetButton, (this: HudManager, target: IUsable, normal: bool, pet: bool); while { OURS.load(Relaxed) } prefix {
    if target.is_null() { pet = false; }
    Run
} }
fn dress(b: UseButton) {
    let Some(p) = S.now.borrow().clone() else { return };
    if let Some(pet) = now::hud().and_then(|h| h.PetButton().live()).filter(|p| p.gameObject().activeSelf()) {
        pet.gameObject().SetActive(false);
        if !b.gameObject().activeSelf() { b.gameObject().SetActive(true); }
        S.pet.set(true);
    }
    if S.hooked.replace(b.0 as usize) != b.0 as usize { if let Some(k) = b.get::<PassiveButton>().live() { k.OnClick().AddListener(unity_action(press)); } }
    let g = b.graphic();
    if g.alive() { let s = p.drawn.get().map_or_else(|| icon(p.icon.get(), g), |f| f(width(g))); if s.alive() && !g.sprite().same(s) { g.set_sprite(s); } }
    // full colour or not, as the game leaves it behind
    let ready = p.ready.get();
    if !g.alive() || (g.color().a > 0.99) != ready { if ready { b.SetEnabled(); } else { b.SetDisabled(); } }
    if let Some(t) = b.buttonLabelText().live() { let l = p.label.borrow(); if !t.text().is(&l) { t.set_text(Str::new(&l)); } }
    let typing = || now::hud().is_some_and(|h| h.Chat().live().is_some_and(|c| c.IsOpenOrOpening())) || MapBehaviour::Instance().live().is_some_and(|m| m.IsOpen());
    if ready && Input::GetKeyDown(KeyCode::E) && !typing() { press(); }
}
fn press() { let p = S.now.borrow().clone(); if let Some(p) = p.filter(|p| p.ready.get() && p.within()) { if let Err(e) = guard(|| (p.act)()) { warning!("[Atlas/Use] action: {e}"); } } }
fn leave() {
    if OURS.swap(false, Relaxed) { common::atlas::own_button(false); }
    if S.now.take().is_none() && !S.pet.get() { return; }
    let Some(b) = button() else { return };
    b.SetTarget(IUsable::NULL);
    if S.pet.replace(false) { if let Some(pet) = now::hud().and_then(|h| h.PetButton().live()) { b.gameObject().SetActive(false); pet.gameObject().SetActive(true); } }
}
/// All our pictures are as wide as the one that is on the button at the first time.
fn width(g: SpriteRenderer) -> f32 {
    static WIDTH: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
    if WIDTH.get() == 0.0 { WIDTH.set(if g.sprite().alive() { (g.sprite().bounds().extents.x * 2.0).max(0.2) } else { 1.0 }); }
    WIDTH.get()
}
/// The longer side is as wide as the button: some of our pictures are 110 pixels wide, some 360.
fn icon(file: &'static str, g: SpriteRenderer) -> Sprite {
    static LAST: MainCell<RefCell<Option<(&'static str, Gc<Sprite>)>>> = MainCell::new(RefCell::new(None));
    if let Some(s) = LAST.borrow().as_ref().filter(|l| l.0 == file && l.1.alive()) { return s.1.get(); }
    let (w, mid) = (width(g), v2(0.5, 0.5));
    let find = |file: &str| {
        let s = art::task(file, 256.0 / w, mid);
        if !s.alive() { return s; }
        let e = s.bounds().extents;
        let long = e.x.max(e.y) * 2.0 / w;
        if (long - 1.0).abs() < 0.02 { s } else { art::task(file, 256.0 / w * long, mid) }
    };
    let s = find(file);
    let s = if s.alive() { s } else { find("task_climb_button.png") };
    *LAST.borrow_mut() = Some((file, Gc::new(s)));
    s
}
