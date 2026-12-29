//! What a costume looks like in this frame. Runs for every hat on the screen, so a hat that is not ours is left after one look.
use super::{frames, made_from, Costume, Special};
use crate::prelude::*;
use std::collections::BTreeMap;
use std::rc::Rc;
use tor::{Camouflager, Chameleon, Helpers};

const FPS: f32 = 10.0;
/// So long after the last step he still walks: the speed of others comes in pieces.
const STOP_GRACE: f32 = 0.18;
const ACCENT: &str = "SeasonAccent";
/// What stands in `plain` while there is something to do.
const BUSY: usize = usize::MAX;

/// What we know about one place for a hat: on a player, in a menu, in a meeting.
pub struct Worn {
    pub hat: Gc<HatParent>,
    front: Gc<SpriteRenderer>, back: Gc<SpriteRenderer>,
    player: Held<PlayerControl>, layer: Held<CosmeticsLayer>, again: Cell<f32>,
    /// The hat that is not ours and was cleaned up after.
    plain: Cell<usize>,
    accent: Held<SpriteRenderer>, looked: Cell<bool>, mirrored: Cell<Option<Mirror>>,
    held_bob: Cell<bool>, legs_out: Cell<bool>,
    walk_from: Cell<Option<f32>>, land_from: Cell<Option<f32>>, moved_at: Cell<f32>,
    pub(super) hidden: RefCell<super::body::Hidden>,
    special: Cell<Option<&'static dyn Special>>,
}
/// What the accent has copied from the hat.
#[derive(Clone, Copy, PartialEq)]
struct Mirror { flip: bool, mask: i32, sorting: i32, order: i32, layer: i32, tint: Color }
static WORN: MainCell<RefCell<BTreeMap<usize, Rc<Worn>>>> = MainCell::new(RefCell::new(BTreeMap::new()));
/// Somebody wore a costume of ours in this session. Until then there is nothing to clean up anywhere.
static EVER: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));

fn worn_of(hat: HatParent) -> Rc<Worn> {
    let key = hat.ptr() as usize;
    if let Some(w) = WORN.borrow().get(&key) { return w.clone(); }
    if WORN.borrow().len() >= 256 { tidy(); }
    let w = Rc::new(Worn {
        hat: Gc::new(hat), front: Gc::new(hat.FrontLayer()), back: Gc::new(hat.BackLayer()), player: Held::new(PlayerControl::NULL), layer: Held::new(CosmeticsLayer::NULL), again: Cell::new(-1.0),
        plain: Cell::new(BUSY), accent: Held::new(SpriteRenderer::NULL), looked: Cell::new(false), mirrored: Cell::new(None), held_bob: Cell::new(false), legs_out: Cell::new(false),
        walk_from: Cell::new(None), land_from: Cell::new(None), moved_at: Cell::new(f32::MIN), hidden: RefCell::new(Vec::new()), special: Cell::new(None),
    });
    WORN.borrow_mut().insert(key, w.clone());
    w
}
/// Forgets the hats that are gone.
pub(super) fn tidy() { WORN.borrow_mut().retain(|_, w| w.hat.alive()); }
/// New hats of ours: look at everything once more.
pub(super) fn look_again() { for w in WORN.borrow().values() { w.plain.set(BUSY); } }
/// Everything as it was without us, until the next frame.
pub(super) fn undress() {
    let l: Vec<Rc<Worn>> = WORN.borrow().values().cloned().collect();
    for w in l { w.leave(); super::body::show(&w); }
}

impl Worn {
    pub fn front(&self) -> Option<SpriteRenderer> { self.front.live() }
    pub fn back(&self) -> Option<SpriteRenderer> { self.back.live() }
    fn look_up(&self) {
        // nobody: it may still be put on somebody
        if engine::time() < self.again.get() || self.layer.get().alive() && self.player.get().alive() { return; }
        let up = |t| self.hat.GetComponentInParent(t, true).ptr();
        self.player.set(PlayerControl::from_ptr(up(il2::obj::type_of::<PlayerControl>())));
        self.layer.set(CosmeticsLayer::from_ptr(up(il2::obj::type_of::<CosmeticsLayer>())));
        self.again.set(engine::time() + 2.0);
    }
    /// Whose head it is on. None in menus and meetings.
    pub fn player(&self) -> Option<PlayerControl> { self.look_up(); self.player.get().live() }
    pub fn layer(&self) -> Option<CosmeticsLayer> { self.look_up(); self.layer.get().live() }
    fn leave(&self) { if let Some(s) = self.special.take() { s.leaves(self); } }
    fn has(&self, s: &'static dyn Special) {
        if self.special.get().is_some_and(|old| core::ptr::addr_eq(old, s)) { return; }
        self.leave();
        self.special.set(Some(s));
    }

    // ---- the parts in the colour of the player: a picture in front of the hat that copies everything from it

    fn hide_accent(&self) {
        if let Some(a) = self.accent.get().live() { if a.enabled() { a.set_enabled(false); } return; }
        // a figure that was copied from a player brings the copy of his accent along
        if self.looked.replace(true) { return; }
        if let Some(a) = self.front().and_then(find_accent) { a.set_enabled(false); self.accent.set(a); self.mirrored.set(None); }
    }
    fn show_accent(&self, s: Sprite) {
        let Some(front) = self.front() else { return };
        let a = self.accent.get().live().unwrap_or_else(|| {
            let a = find_accent(front).unwrap_or_else(|| {
                let go = GameObject::named(ACCENT);
                go.set_layer(front.gameObject().layer());
                go.transform().SetParent_Transform_Boolean(front.transform(), false);
                go.transform().set_localPosition(v3(0.0, 0.0, -0.0002));
                go.add::<SpriteRenderer>()
            });
            self.accent.set(a);
            self.mirrored.set(None);
            a
        });
        if !a.sprite().same(s) { a.set_sprite(s); }
        if !a.sharedMaterial().same(front.sharedMaterial()) { a.set_sharedMaterial(front.sharedMaterial()); }
        let of = usize::try_from(self.hat.matProperties().ColorId).ok().and_then(|i| Palette::PlayerColors().slice().get(i).copied()).map_or(Color::WHITE, Color::from);
        let is = Mirror { flip: front.flipX(), mask: front.maskInteraction().0, sorting: front.sortingLayerID(), order: front.sortingOrder(), layer: front.gameObject().layer(), tint: of.alpha(front.color().a) };
        let had = self.mirrored.replace(Some(is));
        let new = |same: fn(&Mirror, &Mirror) -> bool| had.is_none_or(|h| !same(&h, &is));
        if new(|a, b| a.flip == b.flip) { a.set_flipX(is.flip); }
        if new(|a, b| a.mask == b.mask) { a.set_maskInteraction(SpriteMaskInteraction(is.mask)); }
        if new(|a, b| a.sorting == b.sorting) { a.set_sortingLayerID(is.sorting); }
        if new(|a, b| a.order == b.order) { a.set_sortingOrder(is.order); }
        if new(|a, b| a.layer == b.layer) { a.gameObject().set_layer(is.layer); }
        if new(|a, b| a.tint == b.tint) { a.set_color(is.tint); }
        if !a.enabled() { a.set_enabled(true); }
    }

    // ---- bobbing

    fn sync(&self) -> Option<SpriteAnimNodeSync> { self.hat.SpriteSyncNode().live().or_else(|| self.hat.gameObject().get::<SpriteAnimNodeSync>().live()) }
    fn hold_bob(&self) {
        let Some(s) = self.sync() else { return };
        let alive = self.player().filter(|p| now::data(*p).is_some_and(|d| !d.IsDead()) && !p.onLadder());
        match alive {
            Some(p) => if s.enabled() && !self.walks(p) { s.set_enabled(false); self.held_bob.set(true); },
            None => if !s.enabled() { s.set_enabled(true); self.held_bob.set(false); },
        }
    }
    fn free_bob(&self) { if self.held_bob.replace(false) { if let Some(s) = self.sync() { s.set_enabled(true); } } }
    /// The pictures are drawn for a hat on the head (node 0), the game moves the front layer alone.
    fn follow_head(&self) {
        if let Some(s) = self.sync() { if s.NodeId() != 0 { s.set_NodeId(0); } }
        let (Some(front), Some(back)) = (self.front(), self.back()) else { return };
        if !back.enabled() { return; }
        let t = back.transform();
        let (a, b) = (engine::local_position(front.transform().obj()), engine::local_position(t.obj()));
        if (b.x - a.x).abs() > 0.0005 || (b.y - a.y).abs() > 0.0005 { t.set_localPosition(a.with_z(b.z)); }
    }
    fn leave_legs_out(&self, out: bool) {
        if self.legs_out.replace(out) == out { return; }
        if let Some(b) = self.back() { b.transform().set_localScale(if out { Vector3::ZERO } else { Vector3::ONE }); }
    }

    // ---- walking by its own clock

    fn walks(&self, p: PlayerControl) -> bool {
        if p.onLadder() || p.inVent() || p.inMovingPlat() { self.moved_at.set(f32::MIN); return false; }
        let now = engine::time();
        if speed(p).is_some_and(|v| v.magnitude().powi(2) > 0.01) { self.moved_at.set(now); return true; }
        now - self.moved_at.get() < STOP_GRACE
    }
    /// The picture of the walk now, None while he stands.
    fn own_step(&self, p: PlayerControl, fps: f32, intro: i32, n: usize) -> Option<usize> {
        let now = engine::time();
        let frames = |since: f32| ((now - since) * fps).floor() as i32;
        let intro = intro.clamp(0, n as i32 - 1);
        if self.walks(p) {
            // he had not landed yet: from there up again
            let from = self.walk_from.get().unwrap_or_else(|| now - self.land_from.get().map_or(0.0, |l| (intro - 1 - frames(l)).max(0) as f32 / fps));
            self.walk_from.set(Some(from));
            self.land_from.set(None);
            let k = frames(from).max(0);
            return Some(if k < intro { k } else { intro + (k - intro) % (n as i32 - intro) } as usize);
        }
        if self.walk_from.take().is_some() && intro > 0 { self.land_from.set(Some(now)); }
        let k = frames(self.land_from.get()?);
        if k < intro { return Some((intro - 1 - k) as usize); }
        self.land_from.set(None);
        None
    }
}
fn find_accent(front: SpriteRenderer) -> Option<SpriteRenderer> {
    let t = front.transform();
    let mut found = None;
    for i in (0..t.childCount()).rev() {
        let c = t.GetChild(i);
        if !c.alive() || !c.name().is(ACCENT) { continue; }
        match c.get::<SpriteRenderer>().live() { Some(r) if found.is_none() => found = Some(r), _ => UObject::Destroy(c.gameObject()) }
    }
    found
}
fn speed(p: PlayerControl) -> Option<Vector2> { Some(p.MyPhysics().live()?.body().live()?.velocity()) }
/// The picture of the walk that belongs to the run animation of the game, None while it does not run.
pub fn game_step(p: PlayerControl, n: usize) -> Option<usize> {
    let a = p.MyPhysics().live()?.Animations().live()?;
    if !a.IsPlayingRunAnimation() { return None; }
    let t = match a.Animator().live().and_then(|a| a.m_animator().live()) { Some(m) => m.GetCurrentAnimatorStateInfo(0).m_NormalizedTime, None => engine::time() * FPS / n as f32 };
    Some((((t - t.floor()) * n as f32) as usize).min(n - 1))
}

patch! { MOVE = HatParent::M_LateUpdate, (this: HatParent); when { super::any() } postfix {
    let hat = this.Hat();
    let c = made_from(hat);
    if c.is_none() && !EVER.get() { return; }
    let w = worn_of(this);
    if w.plain.get() == hat.ptr() as usize { return; }
    w.plain.set(BUSY);
    let accent = match c { Some(c) => step(c, &w), None => { w.leave(); super::body::show(&w); w.free_bob(); w.leave_legs_out(false); None } };
    match accent { Some(s) => w.show_accent(s), None => w.hide_accent() }
    if c.is_none() { w.plain.set(hat.ptr() as usize); }
} }
/// Sets the pictures. The answer is the accent.
fn step(c: &'static Costume, w: &Worn) -> Option<Sprite> {
    EVER.set(true);
    c.seen.set(true);
    let look = c.look.get();
    if let Some(s) = c.special {
        w.has(s);
        if s.draws(w) { return None; }
    } else { w.leave(); }
    super::body::step(w, look.bodyless);
    if !look.no_bob { w.free_bob(); }
    w.follow_head();
    if look.no_bob { w.hold_bob(); }
    let front = w.front().filter(|f| f.enabled())?;
    let shown = front.sprite();
    if !shown.alive() { return None; }
    if w.back().is_none_or(|b| !b.enabled()) {
        // on a ladder The Other Roles shows one picture from behind
        if let Some(s) = c.special { s.leaves(w); }
        return frames::at(&c.strips.borrow().climb_acc, 0).filter(|_| w.player().is_some_and(|p| p.onLadder()));
    }
    let player = w.player();
    // the wardrobe keeps all its hats going, also those that are scrolled away
    if player.is_none() && !front.isVisible() { return None; }
    frames::still(c);
    if player.is_some() { frames::moving(c); }
    let set = |s: Sprite| if !s.same(shown) { front.set_sprite(s) };
    let strips = c.strips.borrow();
    let time = engine::time();
    if let Some(s) = c.special {
        let stands = |p: &PlayerControl| now::data(*p).is_some_and(|d| !d.IsDead()) && !p.inVent() && !p.onLadder() && !p.inMovingPlat();
        if let Some(b) = &strips.body {
            let i = (time * FPS) as usize % b.len();
            if let (Some(p), Some(picture)) = (player.filter(stands), b[i].get().live()) {
                set(picture);
                if s.moves(w, p) { return frames::at(&strips.body_acc, i); }
            }
        }
        s.leaves(w);
    }
    let walk = strips.walk.as_ref().filter(|_| !look.no_bob).and_then(|l| {
        let p = player?;
        let i = if look.still_walk { w.own_step(p, look.walk_fps, look.walk_intro, l.len()) } else { game_step(p, l.len()) }?;
        l[i].get().live().map(|s| (s, i))
    });
    w.leave_legs_out(walk.is_some() && look.legs);
    if let Some((s, i)) = walk { set(s); return frames::at(&strips.walk_acc, i); }
    let (s, i) = strips.idle_at((time * look.idle_fps) as usize)?;
    set(s);
    frames::at(&strips.idle_acc, i)
}

// ---------------------------------------------------------------------------------------------- who wears what

/// Everybody looks the same right now (Camouflager, mushrooms).
pub fn camouflaged() -> bool {
    static SEEN: MainCell<Cell<(i32, bool)>> = MainCell::new(Cell::new((-1, false)));
    let f = engine::frame_count();
    if SEEN.get().0 != f { SEEN.set((f, guard(|| Camouflager::camouflageTimer() > 0.0 || Helpers::MushroomSabotageActive()).unwrap_or(false))); }
    SEEN.get().1
}
/// The costume everybody sees on him: what is drawn, not what he chose.
pub fn shown(p: PlayerControl) -> Option<&'static Costume> {
    let hat = p.live()?.cosmetics().live().and_then(|c| c.hat().live()).map_or(HatData::NULL, |h| h.Hat());
    let c = if hat.is_null() { let o = p.CurrentOutfit(); if o.is_null() || o.HatId().is_null() { return None; } super::by_id(&o.HatId().to_string()) } else { made_from(hat) };
    c.filter(|c| !c.extra && !camouflaged())
}
/// The figure that belongs to a renderer or another part of a hat.
pub fn owner_layer(part: impl Is<Component>) -> Option<CosmeticsLayer> { CosmeticsLayer::from_ptr(part.up().GetComponentInParent(il2::obj::type_of::<CosmeticsLayer>(), true).ptr()).live() }

// The body of the game would run below a costume that glides or walks by its own clock: for this one method he stands still.
patch! { STAND = PlayerPhysics::M_HandleAnimation, (this: PlayerPhysics, dead: bool); when { super::any() } while { EVER.get() } state (was: Option<Vector2>);
    prefix {
        if dead || !this.alive() { return Run; }
        let (Some(p), Some(b)) = (this.myPlayer().live(), this.body().live()) else { return Run };
        let hat = p.cosmetics().live().and_then(|c| c.hat().live()).map_or(HatData::NULL, |h| h.Hat());
        if made_from(hat).is_none_or(|c| !c.look.get().still_walk) || p.onLadder() || p.inVent() || p.inMovingPlat() || camouflaged() { return Run; }
        let v = b.velocity();
        // The Other Roles takes the animation for the sign that a Chameleon moves
        if v.magnitude().powi(2) > 0.01 { chameleon_moves(p); }
        b.set_velocity(Vector2::ZERO);
        was = Some(v);
        Run
    }
    postfix {
        let Some(v) = was else { return };
        if let Some(b) = this.body().live() { b.set_velocity(v); }
        if v.x.abs() <= 0.01 { return; }
        if let Some(c) = this.myPlayer().live().and_then(|p| p.cosmetics().live()) { if c.FlipX() != (v.x < 0.0) { c.SetFlipX(v.x < 0.0); } }
    }
}
fn chameleon_moves(p: PlayerControl) {
    let l = Chameleon::chameleon();
    let when = Chameleon::lastMoved();
    if l.is_null() || when.is_null() { return; }
    if l.to_vec().iter().any(|c| c.alive() && c.PlayerId() == p.PlayerId()) { when.set(&p.PlayerId(), &engine::time()); }
}
il2::on_test! {
    // costume <player>: what is drawn on him, picture by picture
    "costume" => |a| {
        let Some(p) = a.first().and_then(|p| p.parse().ok()).and_then(now::player) else { return "no such player".into() };
        let Some(hat) = p.cosmetics().live().and_then(|c| c.hat().live()) else { return "no hat".into() };
        let c = made_from(hat.Hat());
        let w = worn_of(hat);
        let size = |r: Option<SpriteRenderer>| r.filter(|r| r.enabled() && r.sprite().alive()).map_or("-".into(), |r| { let s = r.sprite().rect(); format!("{}x{}@{:.2}", s.width, s.height, r.transform().localScale().x) });
        let strips = c.map_or((0, 0), |c| c.strips.borrow().count());
        format!("{} pictures {}/{} front {} back {} accent {} hidden {} walks {}", c.map_or("none", |c| c.key), strips.0, strips.1, size(w.front()), size(w.back()), size(w.accent.get().live()), w.hidden.borrow().len(), w.walks(p))
    };
}
