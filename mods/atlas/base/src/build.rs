//! Turns the Skeld into one of our maps: keeps its consoles, vents, doors and cameras, throws everything else away and puts them into the new rooms.
use crate::map::{mid, Def, Poly};
use crate::place::{self, child, move_to, SHADOW, SHIP, SHORT};
use crate::{art, blocks, choice, doors, foreign, mini, props, rooms, state, vents};
use game::*;
use il2::prelude::*;
use std::rc::Rc;

pub fn wanted(ship: ShipStatus) -> bool { ship.alive() && crate::on() && is_skeld(ship) && choice::selected().is_some() }
pub fn is_skeld(ship: ShipStatus) -> bool { ship.alive() && ship.Type() == ShipStatus_MapType::Ship && ship.name().to_string().starts_with("SkeldShip") }

patch! { AWAKE = ShipStatus::M_Awake, (this: ShipStatus); postfix {
    choice::fresh();
    if !wanted(this) { return; }
    if let Some(d) = choice::selected() { spawn(this, &d); place::preview(d); }
} }
patch! { START = ShipStatus::M_Start, (this: ShipStatus); postfix {
    if !wanted(this) || place::active() { return; }
    let Some(d) = choice::selected() else { return };
    let from = engine::real_time();
    place::begin(d.clone());
    let r = guard(|| build(this, d.clone()));
    place::end(if r.is_ok() { this } else { ShipStatus::NULL });
    match r {
        Ok(()) => { place::publish(Some(&d)); info!("[Atlas/Timing] {}: build {:.0} ms", d.key, (engine::real_time() - from) * 1000.0); }
        Err(e) => error!("[Atlas/Museum] build failed: {e}"),
    }
} }
fn spawn(ship: ShipStatus, d: &Def) { ship.set_InitialSpawnCenter(d.spawn); ship.set_MeetingSpawnCenter(d.spawn); ship.set_MeetingSpawnCenter2(d.spawn); ship.set_SpawnRadius(d.spawn_radius); }

/// A material of the ship whose name begins like this.
fn material(ship: ShipStatus, name: &str) -> Material { ship.all_in_children::<SpriteRenderer>(true).iter().map(|r| r.sharedMaterial()).find(|m| m.alive() && m.name().to_string().starts_with(name)).unwrap_or(Material::NULL) }
/// Out of sight, for what the ship still asks for.
pub const NOWHERE: Vector2 = v2(0.0, -300.0);

pub enum Kind { Task(Console), System(SystemConsole), Map(MapConsole) }
impl Kind {
    fn image(&self) -> SpriteRenderer { match self { Kind::Task(c) => c.Image(), Kind::System(c) => c.Image(), Kind::Map(c) => c.Image() } }
    fn set_image(&self, r: SpriteRenderer) { match self { Kind::Task(c) => c.set_Image(r), Kind::System(c) => c.set_Image(r), Kind::Map(c) => c.set_Image(r) } }
    fn object(&self) -> GameObject { match self { Kind::Task(c) => c.gameObject(), Kind::System(c) => c.gameObject(), Kind::Map(c) => c.gameObject() } }
}

fn build(ship: ShipStatus, d: Rc<Def>) {
    info!("[Atlas/Museum] BEGIN BUILD over '{}' (MapScale={:.3})", ship.name(), ship.MapScale());
    spawn(ship, &d);
    let transforms = |l: Vec<Component>| l.into_iter().map(|c| c.transform()).collect::<Vec<_>>();
    let consoles: Vec<Console> = ship.all_in_children::<Console>(true).iter().filter(|c| !c.get::<Vent>().alive()).collect();
    let mut all: Vec<(Kind, bool)> = consoles.iter().map(|c| Kind::Task(*c)).chain(ship.all_in_children::<SystemConsole>(true).iter().map(Kind::System)).chain(ship.all_in_children::<MapConsole>(true).iter().map(Kind::Map)).map(|k| (k, false)).collect();
    // the picture of some consoles is a part of the wall behind them
    for (k, bare) in &mut all { let i = k.image(); *bare = !(i.alive() && i.transform().IsChildOf(k.object().transform())); }
    let vent_list: Vec<Vent> = ship.all_in_children::<Vent>(true).iter().collect();
    let door_list: Vec<OpenableDoor> = ship.all_in_children::<OpenableDoor>(true).iter().collect();
    let cameras: Vec<SurvCamera> = ship.all_in_children::<SurvCamera>(true).iter().collect();
    let mut keep: Vec<Transform> = all.iter().map(|(k, _)| k.object().transform()).collect();
    keep.extend(transforms(vent_list.iter().filter(|v| d.vents.has(&v.Id())).map(|v| v.up()).collect()));
    keep.extend(transforms(door_list.iter().map(|v| v.up()).collect()));
    keep.extend(transforms(cameras.iter().map(|v| v.up()).collect()));
    keep.extend(ship.DummyLocations().iter());
    place::set_masking(material(ship, "MaskingShader"));
    let plain = material(ship, "Sprites-Default");
    let outline = all.iter().find(|(k, bare)| matches!(k, Kind::Task(_)) && !bare).map_or(Material::NULL, |(k, _)| k.image().sharedMaterial());
    let keys: Vec<String> = consoles.iter().map(|c| format!("{}/{}/{}", c.Room(), c.name(), c.ConsoleId())).collect();
    let mut parked: Vec<Component> = vec![ship.WeaponsImage().up()];
    parked.extend(ship.ShieldsImages().iter().map(|s| -> Component { s.up() }));
    parked.extend::<[Component; 4]>([ship.ShieldBorder().up(), ship.Hatch().up(), ship.HatchParticles().up(), ship.MedScanner().up()]);
    let parked: Vec<Transform> = parked.into_iter().filter(|c| c.alive()).map(|c| c.transform()).collect();
    keep.extend(parked.iter().copied());
    keep.retain(|t| t.alive());

    // whatever hangs below something else that is kept goes with it
    let known: std::collections::BTreeSet<usize> = keep.iter().map(|t| t.0 as usize).collect();
    let me = ship.transform();
    let hangs = |t: Transform| { let mut p = t.parent(); while p.alive() && !p.same(me) { if known.contains(&(p.0 as usize)) { return true; } p = p.parent(); } false };
    let mut roots: Vec<Transform> = Vec::new();
    for t in &keep { if !roots.iter().any(|r| r.same(*t)) && !hangs(*t) { roots.push(*t); } }
    let root_set: std::collections::BTreeSet<usize> = roots.iter().map(|t| t.0 as usize).collect();
    for t in &roots { t.SetParent_Transform_Boolean(me, true); }
    silence(ship);
    let mut wiped = 0;
    for i in (0..me.childCount()).rev() { let c = me.GetChild(i); if !root_set.contains(&(c.0 as usize)) { UObject::DestroyImmediate(c.gameObject()); wiped += 1; } }
    info!("[Atlas/Museum] kept {} root object(s), wiped {wiped}", roots.len());
    silence_rest();

    let root = child(ship.gameObject(), "Atlas_Museum", 0);
    let s = me.lossyScale();
    root.transform().set_localScale(v3(1.0 / s.x, 1.0 / s.y, 1.0 / s.z));
    root.transform().set_position(Vector3::ZERO);
    place::set_root(root);
    floor(root, &d);
    let casters = walls(root, &d);
    props::build(root, &d);
    props::unmask(&d, &casters, plain);
    build_rooms(ship, root, &d);

    let (mut placed, mut unplaced) = (0, 0);
    let mut names = keys.iter();
    for (k, bare) in &all {
        let o = k.object();
        let key = match k {
            Kind::Task(c) => {
                let key = names.next().cloned().unwrap_or_default();
                let Some(at) = d.consoles.get(key.as_str()) else { warning!("[Atlas/Museum] console without museum slot: {key} - parked"); move_to(o.transform(), NOWHERE); unplaced += 1; continue };
                move_to(o.transform(), *at);
                c.set_checkWalls(false);
                blocks::wall_check(&d, &key, *c);
                c.set_onlySameRoom(false);
                c.set_onlyFromBelow(false);
                placed += 1;
                key
            }
            Kind::System(c) => {
                let (at, key) = if c.same(ship.EmergencyButton()) { (d.button, "EmergencyButton") } else if c.FreeplayOnly() { (d.laptop, "FreeplayLaptop") } else { (d.cameras_at, "SurveillanceConsole") };
                move_to(o.transform(), at);
                c.set_onlyFromBelow(false);
                key.into()
            }
            Kind::Map(_) => { move_to(o.transform(), d.admin); "AdminTable".into() }
        };
        blocks::stand(o.transform());
        blocks::soften(o);
        let area = |r: SpriteRenderer| { let b = r.bounds().extents; b.x * b.y * 4.0 };
        let tiny = matches!(k, Kind::Task(_)) && (key == "Reactor/LowerHandConsole/1" || k.image().live().is_some_and(|i| area(i) < 0.05));
        if tiny && k.image().alive() { k.image().set_enabled(false); }
        if *bare || tiny { k.set_image(blocks::marker(o, outline)); }
        let old = k.image();
        let (kept, which) = (Gc::new(o), match k { Kind::Task(_) => 0, Kind::System(_) => 1, Kind::Map(_) => 2 });
        let late = move |r: SpriteRenderer| match which { 0 => kept.get().get::<Console>().set_Image(r), 1 => kept.get().get::<SystemConsole>().set_Image(r), _ => kept.get().get::<MapConsole>().set_Image(r) };
        k.set_image(blocks::apply(o, &key, old, outline, Some(Box::new(late))));
    }
    if let Err(e) = guard(|| rooms::apply(ship, &consoles, &keys)) { error!("[Atlas/Museum] console rooms: {e}"); }
    let scanner = ship.MedScanner();
    for t in &parked {
        if scanner.alive() && t.same(scanner.transform()) { continue; }
        move_to(*t, NOWHERE);
        for r in t.all_in_children::<Renderer>(true).iter() { r.set_enabled(false); }
    }
    vents::place(ship, &d, &vent_list);
    doors::place(&d, &door_list);
    doors::cameras(ship, &d, &cameras);
    let n = ship.DummyLocations().len();
    for (i, t) in ship.DummyLocations().iter().enumerate().filter(|(_, t)| t.alive()) { let a = core::f32::consts::TAU * i as f32 / n.max(1) as f32; move_to(t, d.spawn + v2(a.cos() * d.dummies.x, a.sin() * d.dummies.y)); }
    ship.set_AllConsoles(Arr::refs(&ship.AllConsoles().iter().filter(|c| c.alive()).collect::<Vec<_>>()));
    ship.set_AllCameras(Arr::refs(&ship.AllCameras().iter().filter(|c| c.alive()).collect::<Vec<_>>()));
    if let Err(e) = guard(|| foreign::build(ship, outline)) { error!("[Atlas/Museum] foreign tasks: {e}"); }
    ship.set_CameraColor(d.camera_color);
    place::set_world(child(ship.gameObject(), "Atlas_World", 0));
    // from here on the map counts as standing: features ask for it
    place::end(ship);
    place::features_built();
    mini::build(ship, &d);
    Physics2D::SyncTransforms();
    info!("[Atlas/Museum] BUILD DONE: consoles {placed} placed/{unplaced} parked, props {}, rooms {}", d.props.len(), ship.AllRooms().len());
}
pub(crate) fn gone() { LATE.borrow_mut().clear(); props::gone(); vents::gone(); doors::gone(); blocks::gone(); rooms::gone(); state::gone(); foreign::gone(); crate::marks::gone(); }

// ---------------------------------------------------------------------------------------------- the sounds of the Skeld

fn stop(c: AudioClip) { if let (Some(m), true) = (SoundManager::Instance().live(), c.alive()) { let _ = guard(|| m.StopSound(c)); } }
fn silence(ship: ShipStatus) {
    let Some(m) = SoundManager::Instance().live() else { return };
    for s in UObject::find_all::<SoundStarter>(true).iter().filter(|s| s.alive()) {
        if !s.Name().is_null() && !s.Name().is_empty() { m.StopNamedSound(s.Name()); }
        stop(s.SoundToPlay());
        s.set_enabled(false);
    }
    for a in ship.all_in_children::<AmbientSoundPlayer>(true).iter() { stop(a.AmbientSound()); }
    for a in ship.all_in_children::<TagAmbientSoundPlayer>(true).iter() { stop(a.AmbientSound()); }
}
/// What plays outside of the ship.
fn silence_rest() {
    for a in UObject::find_all::<AmbientSoundPlayer>(true).iter().filter(|a| a.alive()) { stop(a.AmbientSound()); UObject::Destroy(a); }
    for a in UObject::find_all::<TagAmbientSoundPlayer>(true).iter().filter(|a| a.alive()) { stop(a.AmbientSound()); UObject::Destroy(a); }
}

// ---------------------------------------------------------------------------------------------- floor, walls, rooms

fn floor(root: GameObject, d: &Rc<Def>) {
    let parent = child(root, "Atlas_Floor", SHIP);
    let mut n = 0;
    for t in &d.floor {
        let go = child(parent, &format!("Tile_{}", t.index), SHIP);
        go.transform().set_localPosition(v3(t.at.x, t.at.y, place::FLOOR_Z));
        let r = go.add::<SpriteRenderer>();
        let s = art::floor(d, t.index);
        r.set_sprite(s);
        r.set_sortingOrder(-1000);
        place::mask(r);
        if s.alive() { n += 1; continue; }
        let (r, d, i) = (Gc::new(r), d.clone(), t.index);
        later(art::floor_name(&d.clone(), i), move || if r.alive() { r.set_sprite(art::floor(&d, i)) });
    }
    info!("[Atlas/Museum] floor: {n}/{} tiles", d.floor.len());
}
fn ring(p: &Poly) -> Arr<Vector2> { let mut l = p.clone(); l.push(p[0]); vectors2(&l) }
fn edge(parent: GameObject, name: String, layer: i32, points: Arr<Vector2>) -> GameObject { let o = child(parent, &name, layer); o.add::<EdgeCollider2D>().set_points(points); o }
/// Which of `opaque` throw a shadow.
fn walls(root: GameObject, d: &Def) -> Vec<bool> {
    let below = |name: &str, layer: i32| { let o = child(root, name, layer); o.transform().set_localPosition(v3(0.0, 0.0, 8.0)); o };
    let w = below("Atlas_Walls", SHIP);
    for (i, p) in d.walls.iter().enumerate() { edge(w, format!("Wall_{i}"), SHIP, ring(p)); }
    for (i, p) in d.shadow_walls.iter().enumerate() { edge(w, format!("WallShadow_{i}"), SHADOW, ring(p)); }
    let o = below("Atlas_Opaque", SHIP);
    for (i, p) in d.opaque.iter().enumerate() {
        edge(o, format!("Opaque_{i}"), SHIP, ring(p));
        if d.casts[i] { edge(o, format!("OpaqueShadow_{i}"), SHADOW, ring(p)); }
    }
    let g = below("Atlas_Glass", SHORT);
    for (i, p) in d.glass.iter().enumerate() { child(g, &format!("Glass_{i}"), SHORT).add::<PolygonCollider2D>().set_points(vectors2(p)); }
    d.casts.clone()
}
fn build_rooms(ship: ShipStatus, root: GameObject, d: &Def) {
    let parent = child(root, "Atlas_Rooms", place::NO_RAYCAST);
    let make = |name: String, room: SystemTypes, area: &Poly| {
        let c = mid(area);
        let go = child(parent, &name, place::NO_RAYCAST);
        go.transform().set_localPosition(c.xy0());
        let col = go.add::<PolygonCollider2D>();
        col.set_isTrigger(true);
        col.set_points(vectors2(&area.iter().map(|p| *p - c).collect::<Vec<_>>()));
        let r = go.add::<PlainShipRoom>();
        r.set_RoomId(room);
        r.set_roomArea(col.up());
        r
    };
    let mut all: Vec<PlainShipRoom> = Vec::new();
    let mut first: Vec<(SystemTypes, PlainShipRoom)> = Vec::new();
    for r in &d.rooms { let o = make(format!("Room_{}", r.key), r.room, &r.area); all.push(o); if !first.iter().any(|f| f.0 == r.room) { first.push((r.room, o)); } }
    for (i, h) in d.halls.iter().enumerate() { all.push(make(format!("Hallway_{i}"), SystemTypes::Hallway, h)); }
    ship.set_AllRooms(Arr::refs(&all));
    let fast = ship.FastRooms();
    fast.clear();
    for (k, r) in first { fast.set(k, r); }
}

// ---------------------------------------------------------------------------------------------- pictures that arrive later

type Fill = Box<dyn FnOnce()>;
static LATE: MainCell<RefCell<Vec<(String, Fill)>>> = MainCell::new(RefCell::new(Vec::new()));
/// Done as soon as this picture of the map has been downloaded.
pub fn later(name: String, fill: impl FnOnce() + 'static) { LATE.borrow_mut().push((name, Box::new(fill))) }
every_frame! { FILL @16; while { place::active() && !LATE.borrow().is_empty() } {
    let d = place::map();
    if !choice::entry().is_some_and(|e| e.files.all_ready(&format!("{}_", d.prefix))) { return; }
    il2::frame::stay();
    for _ in 0..40 {
        let Some(name) = LATE.borrow().first().map(|l| l.0.clone()) else { break };
        let new = !art::is_loaded(&name);
        if new { art::prepare(&name); if !art::prepared(&name) { return; } }
        let (_, fill) = LATE.borrow_mut().remove(0);
        if let Err(e) = guard(fill) { warning!("[Atlas/Museum] late fill: {e}"); }
        if new { break; }
    }
    if LATE.borrow().is_empty() { info!("[Atlas/Museum] map images arrived after the build: everything filled in"); }
} }
