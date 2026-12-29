//! Where somebody stands: the room, its name, how high the figure is above its feet.
use crate::prelude::*;

/// A layer at world position 0 and scale 1. All three axes as in C#: atlas `place::unscale` keeps z, which shifts the depth of its children.
pub fn unit_layer(of: GameObject, name: &str, layer: i32) -> GameObject {
    let go = atlas_base::place::child(of, name, layer);
    let s = of.transform().lossyScale();
    let one = |v: f32| if v.abs() < 0.0001 { 1.0 } else { 1.0 / v };
    go.transform().set_localScale(v3(one(s.x), one(s.y), one(s.z)));
    go.transform().set_position(Vector3::ZERO);
    go
}
/// A real room before the hallway around it, never the outside.
pub fn room_at(at: Vector2) -> Option<PlainShipRoom> {
    let mut hall = None;
    for r in ShipStatus::Instance().live()?.AllRooms().iter() {
        if !r.alive() || !r.roomArea().alive() || r.RoomId() == SystemTypes::Outside || !r.roomArea().OverlapPoint(at) { continue; }
        if r.RoomId() != SystemTypes::Hallway { return Some(r); }
        hall = hall.or(Some(r));
    }
    hall
}
/// In the language of the game. 255: no room.
pub fn room_name(room: u8) -> Option<String> {
    if room == u8::MAX { return None; }
    let r = SystemTypes(room as _);
    if r == SystemTypes::Hallway { return Some(say("einem Gang", "a hallway").into()); }
    let t = guard(|| TranslationController::InstanceRaw().live().map(|t| t.GetString(r).to_string())).ok().flatten().filter(|t| !t.is_empty());
    Some(t.unwrap_or_else(|| format!("{r:?}")))
}
/// From the feet to the middle of the figure.
pub fn feet_offset(p: PlayerControl) -> f32 { let f = p.transform().position().y - p.GetTruePosition().y; if (-0.1..=1.0).contains(&f) { f } else { 0.36 } }
/// A round or Freeplay is on, with a player of ours in it.
pub fn in_round() -> bool { (now::started() || now::free_play()) && now::ship() && now::me().is_some() }

/// Key of the map of Atlas the host has chosen in the lobby, or the one that stands: its packages are loaded first. "" when it is none of Atlas.
pub fn asked_map() -> String {
    static LAST: MainCell<RefCell<(f32, String)>> = MainCell::new(RefCell::new((-9.0, String::new())));
    static THEIRS: MainCell<Cell<Option<bool>>> = MainCell::new(Cell::new(None));
    let t = engine::real_time();
    if (t - LAST.borrow().0).abs() < 1.0 { return LAST.borrow().1.clone(); }
    let key = common::maps::shape(true).map(|s| s.key).or_else(|| {
        // Atlas in C#
        if il2::own::active() || host::api().is_none() { return None; }
        let ask = || { let s = thunk!("sget|UnknownsAtlas.AtlasMaps|RequestedKey" => Str); if s.is_null() { String::new() } else { s.to_string() } };
        match THEIRS.get() { Some(false) => None, _ => { let k = guard(ask).ok(); THEIRS.set(Some(k.is_some())); k } }
    }).unwrap_or_default().to_lowercase();
    *LAST.borrow_mut() = (t, key.clone());
    key
}

/// Which map of the game this eject belongs to: "skeld", "mira", "polus", "airship", "fungle". None: Submerged and others with a controller of their own.
pub fn eject_kind(e: ExileController) -> Option<&'static str> {
    if e.is::<AirshipExileController>() { Some("airship") } else if e.is::<PbExileController>() { Some("polus") } else if e.is::<MiraExileController>() { Some("mira") } else if e.is::<FungleExileController>() { Some("fungle") } else if e.is::<SkeldExileController>() { Some("skeld") } else { None }
}
/// Of the side of the Impostors, dead or alive.
pub fn impostor(p: PlayerControl) -> bool { now::data(p).and_then(|d| d.Role().live()).is_some_and(|r| r.IsImpostor()) }
