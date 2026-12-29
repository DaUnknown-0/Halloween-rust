//! Sabotages of the maps: buttons on the overview, who may start one, pauses. What a sabotage does is told by its `Kind`.
//! ```ignore
//! static REX: Kind = Kind { id: 3, on: |d| d.key == "museum", spot: |_| v2(5.4, -3.0), icon: "task_museum_dino.png", scale: 0.2, own: true, critical: true, start: host_start, active: running, wait: || S.rest.get() };
//! sabotage::add(&REX);
//! ```
use crate::map::Def;
use crate::{art, place, rpc};
use common::now;
use game::*;
use il2::prelude::*;

pub struct Kind {
    /// 1 trees, 2 ride, 3 rex, 5 ticket, 6 runaway, 7 smoke; part of the messages.
    pub id: u8, pub on: fn(&Def) -> bool, pub spot: fn(&Def) -> Vector2, pub icon: &'static str, pub scale: f32,
    /// Has its own pause: that of the sabotages of the game does not count.
    pub own: bool,
    /// While it runs, nothing else can be started.
    pub critical: bool,
    /// Host: begins it and tells everybody. False when it cannot. Afterwards all sabotages of the maps rest for 30 s.
    pub start: fn() -> bool, pub active: fn() -> bool,
    /// Host: seconds until this one can be started again, beside the common pause. Only the rex has that.
    pub wait: fn() -> f32,
}
struct State { kinds: RefCell<Vec<&'static Kind>>, pause: Cell<f32>, told: Cell<f32>, told_rex: Cell<f32>, buttons: RefCell<Vec<(Gc<SpriteRenderer>, u8)>>, systems: RefCell<Vec<(i32, usize, Gc<Obj>)>>, ship: Cell<usize>, elsewhere: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { kinds: RefCell::new(Vec::new()), pause: Cell::new(0.0), told: Cell::new(0.0), told_rex: Cell::new(0.0), buttons: RefCell::new(Vec::new()), systems: RefCell::new(Vec::new()), ship: Cell::new(0), elsewhere: Cell::new(false) });
pub fn add(k: &'static Kind) { S.kinds.borrow_mut().push(k) }
fn here(id: u8) -> Option<&'static Kind> { let d = place::map(); S.kinds.borrow().iter().copied().find(|k| k.id == id && (k.on)(&d)) }
fn any(f: impl Fn(&Kind) -> bool) -> bool { place::active() && S.kinds.borrow().iter().any(|k| f(k) && (k.active)()) }
/// One of the maps that can end the round, or a crisis on a map of the game.
pub(crate) fn running() -> bool { S.elsewhere.get() || any(|k| k.critical) }
/// A crisis on a map of the game begins or ends: the emergency button and the sabotages of the game rest meanwhile.
pub fn elsewhere(on: bool) { S.elsewhere.set(on) }
pub(crate) fn start() {
    crate::place::add(&FEATURE);
    rpc::register(4, |r, from| if rpc::to_host() { host_request(from, r.ReadByte()) });
    rpc::register(16, |r, from| if rpc::from_host(from) { let t = engine::time(); S.told.set(t + r.ReadUInt16() as f32 / 10.0); S.told_rex.set(t + r.ReadUInt16() as f32 / 10.0); });
}
static FEATURE: place::Feature = place::Feature::new("sabotage", |_| true, || (), || { for c in [&S.pause, &S.told, &S.told_rex] { c.set(0.0); } S.buttons.borrow_mut().clear(); });

/// A system of the ship that stands, `system::<SwitchSystem>(SystemTypes::Electrical)`. None when it has none.
pub fn system<T: Typed>(which: SystemTypes) -> Option<T> {
    let ship = ShipStatus::Instance().live()?;
    if S.ship.replace(ship.0 as usize) != ship.0 as usize { S.systems.borrow_mut().clear(); }
    if let Some(s) = S.systems.borrow().iter().find(|s| s.0 == which.0 as i32) { return s.2.get().cast::<T>().some(); }
    let o: Obj = ship.Systems().iter().find(|s| s.0 == which)?.1.up();
    if !place::building() { S.systems.borrow_mut().push((which.0 as i32, 0, Gc::new(o))); }
    o.cast::<T>().some()
}
/// To the ship: a player did something at a console of this system.
pub fn update(which: SystemTypes, amount: u8) { if let Some(s) = ShipStatus::Instance().live() { s.RpcUpdateSystem(which, amount); } }
pub(crate) fn lights_out() -> bool { system::<SwitchSystem>(SystemTypes::Electrical).is_some_and(|s| s.ActualSwitches() != s.ExpectedSwitches()) }
pub(crate) fn critical() -> bool { system::<ReactorSystemType>(SystemTypes::Reactor).is_some_and(|s| s.IsActive()) || system::<LifeSuppSystemType>(SystemTypes::LifeSupp).is_some_and(|s| s.IsActive()) || any(|k| k.critical) }
fn game_busy() -> bool { system::<SabotageSystemType>(SystemTypes::Sabotage).is_some_and(|s| s.AnyActive() || s.Timer() > 0.0) }
/// Host: the sabotages of the game rest at least this long.
pub fn game_pause(seconds: f32) { if let Some(s) = system::<SabotageSystemType>(SystemTypes::Sabotage) { s.set_Timer(s.Timer().max(seconds)); s.set_IsDirty(true); } }
/// Host, in every frame: those of the game cannot begin meanwhile. The others hear of it twice a second.
pub fn hold(seconds: f32) { if system::<SabotageSystemType>(SystemTypes::Sabotage).is_some_and(|s| s.Timer() < seconds - 0.5) { game_pause(seconds); } }
/// Host: the sabotages of the maps rest at least this long.
pub fn pause(seconds: f32) { S.pause.set(S.pause.get().max(engine::time() + seconds)); tell(); }
fn rex() -> f32 { here(3).map_or(0.0, |k| (k.wait)()) }
/// Host: how long the buttons stay grey.
pub fn tell() {
    if !now::am_host() { return; }
    let tenths = |s: f32| (s.max(0.0) * 10.0).ceil().min(65535.0) as u16;
    let (a, b) = (tenths(S.pause.get() - engine::time()), tenths(rex()));
    rpc::send(16, |w| { w.Write_UInt16(a); w.Write_UInt16(b); });
}
/// The local player wants this one.
pub fn request(id: u8) { if now::am_host() { if let Some(me) = now::me() { host_request(me, id) } } else { rpc::send(4, |w| w.Write_Byte(id)) } }
fn host_request(from: PlayerControl, id: u8) {
    if !now::data(from).and_then(|d| d.Role().live()).is_some_and(|r| r.IsImpostor()) { info!("[Atlas/World] sabotage {id} refused: requester is no impostor"); return; }
    let Some(k) = here(id) else { return tell() };
    if engine::time() < S.pause.get() || critical() || (!k.own && game_busy()) { info!("[Atlas/World] sabotage {id} refused: something else runs or rests"); return tell(); }
    if (k.start)() { S.pause.set(engine::time() + 30.0); info!("[Atlas/World] sabotage {id} started"); }
    tell();
}

// ---------------------------------------------------------------------------------------------- buttons on the overview

pub(crate) const BUTTON: &str = "Atlas_Sab_";
pub(crate) fn add_buttons(d: &Def, ov: InfectedOverlay, to_map: &dyn Fn(Vector2) -> Vector2) {
    let Some(model) = ov.rooms().iter().filter(|r| r.alive()).find_map(|r| r.special().live()) else { return };
    let kinds: Vec<&'static Kind> = S.kinds.borrow().iter().copied().filter(|k| (k.on)(d)).collect();
    for k in kinds {
        let r = instantiate(model, ov.transform());
        let t = r.transform();
        r.set_name(Str::new(&format!("{BUTTON}{}", k.id)));
        t.set_position((to_map)((k.spot)(d)).xy0().with_z(model.transform().position().z));
        r.set_sprite(art::task(if art::has_task(k.icon) { k.icon } else { "task_button.png" }, 100.0, v2(0.5, 0.5)));
        t.set_localScale(Vector3::ONE * (k.scale / ov.transform().lossyScale().x.max(0.01)));
        let Some(b) = r.get::<ButtonBehavior>().live() else { continue };
        // one can click the picture and not what the button was before
        let old = r.gameObject().all::<Collider2D>();
        let trigger = old.iter().next().is_some_and(|c| c.isTrigger());
        for c in old.iter() { c.set_enabled(false); }
        if r.sprite().alive() {
            let s = r.sprite().bounds();
            let c = r.gameObject().add::<BoxCollider2D>();
            c.set_size(s.extents.xy() * 1.8);
            c.set_offset(s.center.xy());
            c.set_isTrigger(trigger);
            b.set_colliders(Arr::refs(&[c.up()]));
        }
        b.set_OnClick(Button_ButtonClickedEvent::new());
    }
}
// Every opened overview is a fresh copy, listeners are not copied
patch! { SHOW = MapBehaviour::M_Show, (this: MapBehaviour, o: MapOptions); while { place::active() } postfix {
    S.buttons.borrow_mut().clear();
    let Some(ov) = this.infectedOverlay().live() else { return };
    let t = ov.transform();
    for c in (0..t.childCount()).map(|i| t.GetChild(i)) {
        let Some(id) = c.name().to_string().strip_prefix(BUTTON).and_then(|n| n.parse::<u8>().ok()) else { continue };
        let Some(b) = c.get::<ButtonBehavior>().live() else { continue };
        if let Some(k) = c.get::<BoxCollider2D>().live() { b.set_colliders(Arr::refs(&[k.up()])); }
        b.set_OnClick(Button_ButtonClickedEvent::new());
        b.OnClick().AddListener(unity_action(move || request(id)));
        S.buttons.borrow_mut().push((Gc::new(c.get::<SpriteRenderer>()), id));
    }
} }
// Doors can always be shut on our maps, whatever else runs
patch! { DOORS = InfectedOverlay::M_CanUseDoors, (this: InfectedOverlay) -> (can: bool); while { place::active() } postfix { can = true; } }
patch! { NO_DOORS = InfectedOverlay::M_DoorsPreventingSabotage, (this: InfectedOverlay) -> (prevent: bool); while { place::active() } postfix { prevent = false; } }
every_frame! { TINT @4; while { !S.buttons.borrow().is_empty() && MapBehaviour::Instance().live().is_some_and(|m| m.IsOpen()) } {
    let (t, host) = (engine::time(), now::am_host());
    let rests = t < if host { S.pause.get() } else { S.told.get() } || crate::frame::critical() || game_busy();
    let left = if host { rex() } else { S.told_rex.get() - t };
    let busy = any(|_| true);
    for (r, id) in S.buttons.borrow().iter().filter(|b| b.0.alive()) { r.set_color(if busy { Color::rgb(1.0, 0.4, 0.4) } else if rests || (*id == 3 && left > 0.0) { Color::rgb(0.5, 0.5, 0.5) } else { Color::WHITE }); }
} }

il2::on_test! {
    // `do tormods atlas_sab 3`: presses the button of this sabotage on the open overview
    "atlas_sab" => |a| {
        let id = a.first().and_then(|n| n.parse::<u8>().ok()).unwrap_or(0);
        let r = S.buttons.borrow().iter().find(|b| b.1 == id && b.0.alive()).map(|b| b.0.get());
        let Some(b) = r.and_then(|r| r.get::<ButtonBehavior>().live()) else { return "no button".into() };
        b.OnClick().Invoke();
        "pressed".into()
    };
}
