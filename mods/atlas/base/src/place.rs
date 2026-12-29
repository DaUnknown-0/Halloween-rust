//! The map that stands: its data, its objects in the world, and who lives on it.
//! ```ignore
//! pub static DUSK: Feature = Feature::new("dusk", |d| d.key == "wald", built, gone).sees(|_| S.dark.get());
//! every_frame! { TICK @4; while { DUSK.live() } { .. } }
//! ```
use crate::map::Def;
use game::*;
use il2::prelude::*;
use std::rc::Rc;

pub const SHIP: i32 = 9;
pub const SHADOW: i32 = 10;
pub const EFFECTS: i32 = 11;
pub const SHORT: i32 = 12;
pub const UI: i32 = 5;
pub const NO_RAYCAST: i32 = 2;
pub const FLOOR_Z: f32 = 9.0;

struct State {
    def: RefCell<Option<Rc<Def>>>, ship: Held<ShipStatus>, building: Cell<bool>, root: Held<GameObject>, world: Held<GameObject>, masking: Held<Material>, owned: RefCell<Vec<Gc<UObject>>>, feet: Cell<f32>,
    features: RefCell<Vec<&'static Feature>>,
}
static S: MainCell<State> = MainCell::new(State {
    def: RefCell::new(None), ship: Held::new(ShipStatus::NULL), building: Cell::new(false), root: Held::new(GameObject::NULL), world: Held::new(GameObject::NULL), masking: Held::new(Material::NULL), owned: RefCell::new(Vec::new()),
    feet: Cell::new(f32::NAN), features: RefCell::new(Vec::new()),
});

/// Does one of our maps stand? Two loads and a comparison.
#[inline]
pub fn active() -> bool { S.ship.get().alive() }
pub fn building() -> bool { S.building.get() }
/// The map that stands, or is being built, or stood last. An empty one before the first.
pub fn map() -> Rc<Def> { S.def.borrow_mut().get_or_insert_with(Default::default).clone() }
pub fn is(key: &str) -> bool { active() && S.def.borrow().as_ref().is_some_and(|d| d.key == key) }
/// Everything that stands still: floor, walls, props. Coordinates of the map.
pub fn root() -> GameObject { S.root.get() }
/// Everything that moves: `Atlas_World`. In the scale of the ship, set `position`, not `localPosition`.
pub fn world() -> GameObject { S.world.get() }
pub(crate) fn set_world(o: GameObject) { S.world.set(o) }
pub(crate) fn set_root(o: GameObject) { S.root.set(o) }
pub(crate) fn begin(d: Rc<Def>) { *S.def.borrow_mut() = Some(d); S.building.set(true); common::atlas::begins(); }
pub(crate) fn end(ship: ShipStatus) { S.building.set(false); S.ship.set(ship); if ship.is_null() { common::atlas::gone(); } else { common::atlas::stand(&map().key); } }
pub(crate) fn preview(d: Rc<Def>) { *S.def.borrow_mut() = Some(d); }

/// One thing that lives on some of the maps.
pub struct Feature { pub name: &'static str, on: fn(&Def) -> bool, built: fn(), gone: fn(), sight: Option<fn(Vector2) -> f32>, live: MainCell<Cell<bool>> }
impl Feature {
    /// `built` is called when a map it belongs to stands (`place::map()`, `place::world()`), `gone` when that map goes. The objects below `world()` go by themselves.
    pub const fn new(name: &'static str, on: fn(&Def) -> bool, built: fn(), gone: fn()) -> Self { Feature { name, on, built, gone, sight: None, live: MainCell::new(Cell::new(false)) } }
    /// How far one sees at a place because of it: 1 as always, 0.5 half as far.
    pub const fn sees(mut self, f: fn(Vector2) -> f32) -> Self { self.sight = Some(f); self }
    #[inline]
    pub fn live(&self) -> bool { self.live.get() && active() }
}
pub fn add(f: &'static Feature) { S.features.borrow_mut().push(f) }
fn each(mut f: impl FnMut(&'static Feature)) { let mut i = 0; loop { let Some(x) = S.features.borrow().get(i).copied() else { return }; f(x); i += 1; } }
pub(crate) fn features_built() {
    let d = map();
    each(|f| if (f.on)(&d) { f.live.set(true); if let Err(e) = guard(f.built) { error!("[Atlas/World] {}: {e}", f.name); } });
}
patch! { SIGHT = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (radius: f32); while { active() } postfix {
    let mut at = None;
    each(|f| if let Some(s) = f.sight.filter(|_| f.live.get()) { radius *= s(*at.get_or_insert_with(|| common::now::me().map_or(Vector2::ZERO, |m| m.GetTruePosition()))); });
} }
patch! { GONE = ShipStatus::M_OnDestroy, (this: ShipStatus); postfix {
    // nothing of ours stood; another copy of this may have built it
    if S.ship.get().is_null() || !S.ship.get().same(this) { return; }
    clear();
} }
pub(crate) fn clear() {
    each(|f| if f.live.replace(false) { if let Err(e) = guard(f.gone) { warning!("[Atlas/World] {} going: {e}", f.name); } });
    S.ship.set(ShipStatus::NULL);
    S.root.set(GameObject::NULL);
    S.world.set(GameObject::NULL);
    for o in S.owned.take() { if o.alive() { UObject::Destroy(o.get()); } }
    crate::build::gone();
    crate::art::release_tasks();
    common::atlas::gone();
    publish(None);
}
/// What other mods ask: `UnknownsAtlas.ActiveMap` and `UnknownsAtlas.ActiveMapName`.
pub(crate) fn publish(d: Option<&Def>) {
    for (key, v) in [("UnknownsAtlas.ActiveMapName", d.map(|d| if d.name.is_empty() { &d.key } else { &d.name })), ("UnknownsAtlas.ActiveMap", d.map(|d| &d.key))] { il2::host::set_data(key, &v.map_or(Managed::NULL, |v| Managed::text(v))); }
}

// Nightfall has a package for every shape of a map, and wants to load it when the host chooses it.
il2::on_load! { if crate::lead::here() { common::maps::slot::shape.set(Some(|chosen| shape(chosen).or_else(|| common::atlas::guests::all().iter().find_map(|g| g.shape(chosen))))); } }
pub(crate) fn shape(chosen: bool) -> Option<common::maps::Shape> {
    let d = if chosen { crate::choice::selected() } else { active().then(map) }?;
    Some(common::maps::Shape { key: d.key.to_lowercase(), width: d.max.x - d.min.x, stairs: !d.stairs.is_empty() })
}

/// Goes with the round.
pub fn keep<T: Is<UObject> + Copy>(o: T) -> T { let u: UObject = o.up(); if u.alive() { game::keep(u); S.owned.borrow_mut().push(Gc::new(u)); } o }
pub fn child(parent: GameObject, name: &str, layer: i32) -> GameObject {
    let go = GameObject::named(name);
    go.set_layer(layer);
    go.transform().SetParent_Transform_Boolean(parent.transform(), false);
    go
}
/// A sprite in the world, at a place of the map.
pub fn sprite(parent: GameObject, name: &str, layer: i32, s: Sprite, at: Vector3) -> SpriteRenderer {
    let go = child(parent, name, layer);
    go.transform().set_position(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    r
}
/// Undoes the scale of the parent.
pub fn unscale(t: Transform, of: Transform) { let s = of.lossyScale(); let one = |v: f32| if v.abs() < 0.0001 { 1.0 } else { 1.0 / v }; t.set_localScale(v3(one(s.x), one(s.y), 1.0)); }
pub(crate) fn set_masking(m: Material) { S.masking.set(m) }
pub fn masking() -> Material { S.masking.get() }
/// Hidden behind the shadows of the walls, like the floor of the Skeld.
pub fn mask(r: SpriteRenderer) { if masking().alive() && r.alive() { r.set_sharedMaterial(masking()); } }

/// From the place of a player to his feet.
pub fn feet() -> f32 {
    let f = S.feet.get();
    if !f.is_nan() { return f; }
    let Some(p) = common::now::me() else { return 0.3636 };
    let f = Some(p.transform().position().y - p.GetTruePosition().y).filter(|f| (0.0..=1.0).contains(f)).unwrap_or(0.3636);
    S.feet.set(f);
    f
}
/// The depth of something that stands on this line, so that players walk in front of and behind it.
pub fn depth(y: f32) -> f32 { (y + feet()) / 1000.0 }
pub fn move_to(t: Transform, p: Vector2) { t.set_position(v3(p.x, p.y, t.position().z)); }
/// Nothing between the two that stops a player: walls, closed doors.
pub fn clear_line(a: Vector2, b: Vector2) -> bool { !PhysicsHelpers::AnythingBetween(a, b, 1 << SHIP, false) }
/// Nothing between the two that stops the light.
pub fn in_view(a: Vector2, b: Vector2) -> bool { !PhysicsHelpers::AnythingBetween(a, b, Constants::ShadowMask(), false) }
