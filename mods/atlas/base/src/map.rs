//! One map as data: everything a `map.json` says (docs/MAP_FILE.md of the C# version, format 1). Reading is forgiving like there: what is
//! missing has its default, a name of the game that does not exist fails the map.
use game::{SystemTypes, TaskTypes};
use il2::prelude::*;
use kit::Json;

macro_rules! names { ($f:ident $back:ident -> $t:ident: $($n:ident)*) => {
    /// The name in any case, or the number.
    pub fn $f(name: &str) -> Option<$t> {
        static ALL: &[(&str, $t)] = &[$((stringify!($n), $t::$n)),*];
        ALL.iter().find(|e| e.0.eq_ignore_ascii_case(name)).map(|e| e.1).or_else(|| name.parse().ok().map($t))
    }
    /// `Enum.ToString()` of C#: other mods look for these.
    pub fn $back(v: $t) -> String { [$((stringify!($n), $t::$n)),*].iter().find(|e| e.1 == v).map_or_else(|| v.0.to_string(), |e| e.0.into()) }
}; }
names! { system system_name -> SystemTypes: Hallway Storage Cafeteria Reactor UpperEngine Nav Admin Electrical LifeSupp Shields MedBay Security Weapons LowerEngine Comms ShipTasks Doors Sabotage
    Decontamination Launchpad LockerRoom Laboratory Balcony Office Greenhouse Dropship Decontamination2 Outside Specimens BoilerRoom VaultRoom Cockpit Armory Kitchen ViewingDeck
    HallOfPortraits CargoBay Ventilation Showers Engine Brig MeetingRoom Records Lounge GapRoom MainHall Medical Decontamination3 Zipline MiningPit FishingDock RecRoom Lookout Beach
    Highlands Jungle SleepingQuarters MushroomMixupSabotage HeliSabotage }
names! { task task_name -> TaskTypes: SubmitScan PrimeShields FuelEngines ChartCourse StartReactor SwipeCard ClearAsteroids UploadData InspectSample EmptyChute EmptyGarbage AlignEngineOutput
    FixWiring CalibrateDistributor DivertPower UnlockManifolds ResetReactor FixLights CleanO2Filter FixComms RestoreOxy StabilizeSteering AssembleArtifact SortSamples MeasureWeather
    EnterIdCode BuyBeverage ProcessData RunDiagnostics WaterPlants MonitorOxygen StoreArtifacts FillCanisters FixWeatherNode InsertKeys ResetSeismic ScanBoardingPass OpenWaterways
    ReplaceWaterJug RepairDrill AlignTelescope RecordTemperature RebootWifi PolishRuby ResetBreakers Decontaminate MakeBurger UnlockSafe SortRecords PutAwayPistols FixShower CleanToilet
    DressMannequin PickUpTowels RewindTapes StartFans DevelopPhotos GetBiggolSword PutAwayRifles StopCharles VentCleaning None BuildSandcastle CatchFish CollectShells LiftWeights
    RoastMarshmallow TestFrisbee CollectSamples CollectVegetables HoistSupplies MineOres PolishGem ReplaceParts HelpCritter CrankGenerator FixAntenna TuneRadio MushroomMixupSabotage
    ExtractFuel MonitorMushroom PlayVideogame }

pub type Poly = Vec<Vector2>;
/// A few dozen pairs in the order of the file: searching is faster than hashing, and the order stays.
#[derive(Clone, Debug)]
pub struct Table<K, V>(pub Vec<(K, V)>);
impl<K, V> Default for Table<K, V> { fn default() -> Self { Table(Vec::new()) } }
impl<K: PartialEq, V> Table<K, V> {
    pub fn get<Q: ?Sized>(&self, k: &Q) -> Option<&V> where K: PartialEq<Q> { self.0.iter().find(|e| e.0 == *k).map(|e| &e.1) }
    pub fn has<Q: ?Sized>(&self, k: &Q) -> bool where K: PartialEq<Q> { self.get(k).is_some() }
    pub fn iter(&self) -> std::slice::Iter<'_, (K, V)> { self.0.iter() }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn len(&self) -> usize { self.0.len() }
}

#[derive(Clone, Debug)]
pub struct Room { pub key: String, pub name: String, pub room: SystemTypes, pub area: Poly }
/// A piece of the sheet `atlas`, in pixels from the bottom left.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cut { pub atlas: i32, pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
#[derive(Clone, Copy, Debug)]
pub struct Tile { pub index: i32, pub at: Vector2, pub w: i32, pub h: i32 }
#[derive(Clone, Debug)]
pub struct Prop { pub kind: String, pub cut: Cut, pub at: Vector2, pub base: f32, pub foot: (f32, f32) }
#[derive(Clone, Copy, Debug)]
pub struct Block { pub cut: Cut, pub pivot: Vector2 }
#[derive(Clone, Debug)]
pub struct Foreign { pub task: TaskTypes, pub ship: i32, pub console: String, pub room: SystemTypes }
#[derive(Clone, Debug)]
pub struct Stair { pub a: Vector2, pub b: Vector2, pub label_a: String, pub label_b: String }
#[derive(Clone, Debug)]
pub struct Door { pub label: String, pub at: Vector2, pub length: f32, pub group: SystemTypes, pub see_through: bool }
#[derive(Clone, Copy, Debug)]
pub struct Label { pub at: Vector2, pub half: Vector2 }
#[derive(Clone, Copy, Debug)]
pub struct Tree { pub at: Vector2, pub horizontal: bool, pub len: f32 }
#[derive(Clone, Debug)]
pub struct Scroll { pub file: String, pub ppm: f32, pub y: (f32, f32), pub width: f32, pub parallax: f32 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FxKind { Flash, Puff, Burst, Lamps }
/// What everybody sees in the world when somebody finishes this task.
#[derive(Clone, Debug)]
pub struct TaskFx { pub kind: FxKind, pub art: String, pub count: i32, pub scale: f32, pub time: f32, pub spread: f32, pub shift: Vector2, pub color: Color }
/// The sabotages of the maps: where the button on the map is, where one has to go.
#[derive(Clone, Debug)] pub struct Ticket { pub seconds: f32, pub button: Vector2, pub stations: Vec<Vector2> }
#[derive(Clone, Copy, Debug)] pub struct Runaway { pub seconds: f32, pub button: Vector2, pub brake: Vector2, pub handbrake: Vector2 }
#[derive(Clone, Debug)] pub struct Smoke { pub seconds: f32, pub button: Vector2, pub source: Vector2, pub hatches: Vec<Vector2> }

/// The life of Amberhive: the pit with its turning bridge, the honey floods, the slide, how many pictures its machines have.
#[derive(Clone, Debug)]
pub struct Hive {
    pub pit: Vector2, pub radius: f32, pub width: f32, pub length: f32, pub open: f32, pub turn: f32, pub warning: f32,
    pub zones: Vec<Poly>, pub first: f32, pub gap: (f32, f32), pub flood_warning: f32, pub rise: f32, pub hold: f32, pub drain: f32, pub slow: f32,
    /// Top, bottom, where one stands up.
    pub chute: Option<[Vector2; 3]>, pub moving: Table<String, i32>,
}
fn hive(j: &Json) -> Option<Hive> {
    if j.map().is_empty() { return None; }
    let (n, chute) = (|k: &str, or: f32| num(j, k, or), points(&j["chute"]));
    Some(Hive {
        pit: point(&j["pit"]), radius: j["pit"].list().get(2).map_or(2.55, |r| r.num() as f32), width: n("bridgeWidth", 1.7), length: n("bridgeLength", 6.4), open: n("openSeconds", 22.0), turn: n("turnSeconds", 2.5), warning: n("bridgeWarning", 3.0),
        zones: polys(j, "floodZones"), first: n("floodFirst", 40.0), gap: (n("floodGapMin", 45.0), n("floodGapMax", 65.0)), flood_warning: n("floodWarning", 2.5), rise: n("floodRise", 2.0), hold: n("floodHold", 10.0), drain: n("floodDrain", 2.5), slow: n("floodSlow", 0.7),
        chute: chute.get(..3).map(|c| [c[0], c[1], c[2]]), moving: Table(j["anim"].map().iter().map(|(k, v)| (k.clone(), v.int() as i32)).collect()),
    })
}

#[derive(Clone, Default, Debug)]
pub struct Def {
    pub key: String, pub name: String,
    /// Beginning of the names of its pictures: `<prefix>_floor_3.atx`.
    pub prefix: String,
    pub minimap: Option<String>,
    /// Museum, forest and carnival: weather and task effects are part of Atlas and not listed in the file.
    pub built_in: bool,
    /// Which part of Atlas brings this map to life ("train"), asked in `Feature::on`.
    pub world: String,
    pub min: Vector2, pub max: Vector2,
    pub walls: Vec<Poly>, pub shadow_walls: Vec<Poly>, pub opaque: Vec<Poly>, pub glass: Vec<Poly>, pub halls: Vec<Poly>,
    /// For every entry of `opaque`.
    pub casts: Vec<bool>,
    pub rooms: Vec<Room>,
    pub floor_ppm: f32, pub floor: Vec<Tile>, pub prop_ppm: f32, pub props: Vec<Prop>,
    pub blocks: Table<String, Block>, pub no_fade: Vec<String>,
    pub consoles: Table<String, Vector2>, pub footprints: Table<String, Vec<f32>>, pub foreign: Vec<Foreign>,
    pub button: Vector2, pub cameras_at: Vector2, pub admin: Vector2, pub laptop: Vector2, pub spawn: Vector2, pub spawn_radius: f32, pub dummies: Vector2,
    pub stairs: Vec<Stair>, pub vents: Table<i32, Vector2>, pub vent_rings: Vec<Vec<i32>>, pub vent_bridges: Vec<Vec<i32>>,
    pub doors_v: Vec<Door>, pub doors_h: Vec<Door>, pub cameras: Vec<Vector2>, pub views: Table<i32, Vector2>, pub camera_color: Color, pub camera_zoom: f32,
    pub map_buttons: Table<SystemTypes, Vector2>, pub labels: Vec<Label>, pub light: (f32, f32), pub trees: Vec<Tree>,
    pub task_names: Table<TaskTypes, String>, pub games: Table<TaskTypes, String>, pub task_art: Table<String, String>, pub task_text: Table<String, String>, pub task_fx: Table<TaskTypes, TaskFx>,
    pub ticket: Option<Ticket>, pub runaway: Option<Runaway>, pub smoke: Option<Smoke>, pub scroll: Vec<Scroll>, pub hive: Option<Hive>,
    /// Number of a prop to the height at which its upper part lies in front of everybody. Not in the file, the map sets it itself.
    pub tops: Table<usize, f32>,
}

const FORMAT: i64 = 1;
fn num(j: &Json, k: &str, or: f32) -> f32 { if let Json::Num(n) = &j[k] { *n as f32 } else { or } }
fn int(j: &Json, k: &str) -> i32 { j[k].int() as i32 }
fn flag(j: &Json, k: &str, or: bool) -> bool { if let Json::Bool(b) = j[k] { b } else { or } }
fn text(j: &Json, k: &str) -> String { j[k].str().to_string() }
fn point(j: &Json) -> Vector2 { let l = j.list(); if l.len() < 2 { Vector2::ZERO } else { v2(l[0].num() as f32, l[1].num() as f32) } }
fn points(j: &Json) -> Poly { j.list().iter().map(point).collect() }
fn polys(j: &Json, k: &str) -> Vec<Poly> { j[k].list().iter().map(points).collect() }
fn numbers(j: &Json) -> Vec<i32> { j.list().iter().map(|n| n.int() as i32).collect() }
fn cut(j: &Json) -> Cut { Cut { atlas: int(j, "atlas"), x: int(j, "x"), y: int(j, "y"), w: int(j, "w"), h: int(j, "h") } }
fn doors(j: &Json, k: &str) -> Result<Vec<Door>, String> {
    j[k].list().iter().map(|e| Ok(Door { label: text(e, "label"), at: v2(num(e, "x", 0.0), num(e, "y", 0.0)), length: num(e, "length", 0.0), group: need(system, e["group"].str())?, see_through: flag(e, "seeThrough", true) })).collect()
}
fn need<T>(f: fn(&str) -> Option<T>, name: &str) -> Result<T, String> { f(name).ok_or_else(|| format!("'{name}' is no name of the game")) }
fn table<K, V>(j: &Json, key: impl Fn(&str) -> Result<K, String>, value: impl Fn(&Json) -> V) -> Result<Table<K, V>, String> {
    Ok(Table(j.map().iter().map(|(k, v)| Ok((key(k)?, value(v)))).collect::<Result<_, String>>()?))
}
fn own(s: &str) -> Result<String, String> { Ok(s.to_string()) }
fn number(s: &str) -> Result<i32, String> { s.parse().map_err(|_| format!("'{s}' is no number")) }
/// `#RRGGBB` or `#RRGGBBAA`.
pub fn hex(s: &str) -> Option<Color> {
    let s = s.trim().strip_prefix('#')?;
    if !matches!(s.len(), 6 | 8) { return None; }
    let v = u32::from_str_radix(s, 16).ok()?;
    let v = if s.len() == 6 { v << 8 | 0xFF } else { v };
    let part = |n: u32| (v >> n & 0xFF) as f32 / 255.0;
    Some(Color::new(part(24), part(16), part(8), part(0)))
}
fn effects(j: &Json, map: &str) -> Table<TaskTypes, TaskFx> {
    let one = |name: &str, e: &Json| -> Result<(TaskTypes, TaskFx), String> {
        let task = task(name).filter(|_| name.parse::<i32>().is_err()).ok_or("unknown task type")?;
        let kind = e["kind"].text().unwrap_or("flash").trim().to_lowercase();
        let kind = match &*kind { "flash" => FxKind::Flash, "puff" => FxKind::Puff, "burst" => FxKind::Burst, "lamps" => FxKind::Lamps, _ => return Err(format!("unknown kind '{kind}'")) };
        let art = e["art"].str().trim().to_string();
        if art.is_empty() { return Err("no \"art\"".into()); }
        let (scale, time) = (num(e, "scale", 1.0), num(e, "time", 1.2));
        Ok((task, TaskFx {
            kind, art, count: if e.has("count") { int(e, "count").clamp(1, 32) } else { 1 }, scale: if scale > 0.0 { scale } else { 1.0 }, time: if time > 0.05 { time } else { 1.2 },
            spread: num(e, "spread", 1.0), shift: v2(num(e, "dx", 0.0), num(e, "dy", 0.8)), color: hex(e["color"].str()).unwrap_or(Color::WHITE),
        }))
    };
    Table(j["taskFx"].map().iter().filter_map(|(k, v)| one(k, v).map_err(|e| warning!("[Atlas/MapFile] {map}: taskFx '{k}': {e}, entry skipped")).ok()).collect())
}

impl Def {
    pub fn read(j: &Json) -> Result<Def, String> {
        if let Json::Num(f) = j["format"] { if f as i64 > FORMAT { return Err(format!("map format {f} is newer than this Atlas ({FORMAT})")); } }
        let key = text(j, "key");
        if key.is_empty() { return Err("map without \"key\"".into()); }
        let at = |k: &str| point(&j[k]);
        let opaque = polys(j, "opaque");
        let mut casts: Vec<bool> = j["opaqueCastsShadow"].list().iter().map(Json::bool).collect();
        if casts.len() != opaque.len() { casts = vec![true; opaque.len()]; }
        let color = j["cameraColor"].list();
        let c = |i: usize, or: f32| color.get(i).map_or(or, |n| n.num() as f32);
        let label = |e: &Json, k: &str| e[k].text().unwrap_or("STAIRS").to_string();
        let (ticket, runaway, smoke) = (&j["ticket"], &j["runaway"], &j["smoke"]);
        Ok(Def {
            name: j["displayName"].text().unwrap_or(&key).into(), prefix: j["resourcePrefix"].text().unwrap_or(&key).into(), minimap: j["minimapFile"].text().map(Into::into),
            built_in: flag(j, "builtInEffects", false), world: text(j, "world").to_lowercase(),
            min: v2(num(j, "minX", 0.0), num(j, "minY", 0.0)), max: v2(num(j, "maxX", 0.0), num(j, "maxY", 0.0)),
            walls: polys(j, "walls"), shadow_walls: polys(j, "shadowWalls"), glass: polys(j, "glass"), halls: polys(j, "hallways"), opaque, casts,
            rooms: j["rooms"].list().iter().map(|e| Ok(Room { key: text(e, "key"), name: text(e, "name"), room: need(system, e["room"].str())?, area: points(&e["area"]) })).collect::<Result<_, String>>()?,
            floor_ppm: num(j, "floorPixelsPerMeter", 0.0),
            floor: j["floorTiles"].list().iter().map(|e| Tile { index: int(e, "index"), at: v2(num(e, "x", 0.0), num(e, "y", 0.0)), w: int(e, "w"), h: int(e, "h") }).collect(),
            prop_ppm: num(j, "propPixelsPerMeter", 0.0),
            props: j["props"].list().iter().map(|e| Prop { kind: text(e, "kind"), cut: cut(e), at: v2(num(e, "worldX", 0.0), num(e, "worldY", 0.0)), base: num(e, "baseY", 0.0), foot: (num(e, "footX0", 0.0), num(e, "footX1", 0.0)) }).collect(),
            blocks: Table(j["consoleSprites"].list().iter().map(|e| (text(e, "key"), Block { cut: cut(e), pivot: v2(num(e, "pivotX", 0.0), num(e, "pivotY", 0.0)) })).collect()),
            no_fade: j["noFadeKinds"].list().iter().map(|e| e.str().into()).collect(),
            consoles: table(&j["consoles"], own, point)?, footprints: table(&j["consoleFootprints"], own, |v| v.list().iter().map(|n| n.num() as f32).collect())?,
            foreign: j["foreignTasks"].list().iter().map(|e| Ok(Foreign { task: need(task, e["type"].str())?, ship: int(e, "ship"), console: text(e, "console"), room: need(system, e["room"].str())? })).collect::<Result<_, String>>()?,
            button: at("emergencyButton"), cameras_at: at("surveillanceConsole"), admin: at("adminTable"), laptop: at("freeplayLaptop"), spawn: at("spawn"), spawn_radius: num(j, "spawnRadius", 0.0),
            dummies: if j["dummyRadius"].list().is_empty() { v2(3.6, 3.6) } else { at("dummyRadius") },
            stairs: j["stairs"].list().iter().map(|e| Stair { a: point(&e["a"]), b: point(&e["b"]), label_a: label(e, "labelA"), label_b: label(e, "labelB") }).collect(),
            vents: table(&j["vents"], number, point)?, vent_rings: j["ventNetworks"].list().iter().map(numbers).collect(), vent_bridges: j["ventBridges"].list().iter().map(numbers).collect(),
            doors_v: doors(j, "verticalDoors")?, doors_h: doors(j, "horizontalDoors")?, cameras: points(&j["cameras"]), views: table(&j["cameraViews"], number, point)?,
            camera_color: if color.is_empty() { Color::BLACK } else { Color::new(c(0, 0.0), c(1, 0.0), c(2, 0.0), c(3, 1.0)) }, camera_zoom: 1.0,
            map_buttons: table(&j["mapButtons"], |k| need(system, k), point)?,
            labels: j["mapLabels"].list().iter().map(|e| Label { at: v2(num(e, "x", 0.0), num(e, "y", 0.0)), half: v2(num(e, "halfW", 0.0), num(e, "halfH", 0.0)) }).collect(),
            light: (num(j, "minLight", 1.0), num(j, "maxLight", 5.0)),
            trees: j["treeSpots"].list().iter().map(|e| Tree { at: v2(num(e, "x", 0.0), num(e, "y", 0.0)), horizontal: flag(e, "horizontal", true), len: num(e, "len", 0.0) }).collect(),
            task_names: table(&j["taskNames"], |k| need(task, k), |v| v.str().to_string())?, games: table(&j["customTasks"], |k| need(task, k), |v| v.str().to_string())?,
            task_art: table(&j["taskArt"], own, |v| v.str().to_string())?, task_text: table(&j["taskText"], own, |v| v.str().to_string())?, task_fx: effects(j, &key),
            ticket: (!ticket.map().is_empty()).then(|| Ticket { seconds: num(ticket, "seconds", 60.0), button: point(&ticket["button"]), stations: points(&ticket["stations"]) }).filter(|t| !t.stations.is_empty()),
            runaway: (!runaway.map().is_empty()).then(|| Runaway { seconds: num(runaway, "seconds", 45.0), button: point(&runaway["button"]), brake: point(&runaway["brake"]), handbrake: point(&runaway["handbrake"]) }).filter(|r| r.seconds > 0.0),
            smoke: (!smoke.map().is_empty()).then(|| Smoke { seconds: num(smoke, "seconds", 60.0), button: point(&smoke["button"]), source: point(&smoke["source"]), hatches: points(&smoke["hatches"]) }).filter(|s| !s.hatches.is_empty()),
            scroll: j["scroll"].list().iter().map(|e| Scroll { file: text(e, "file"), ppm: num(e, "ppm", 128.0), y: (num(e, "y0", 0.0), num(e, "y1", 0.0)), width: num(e, "width_m", 0.0), parallax: num(e, "parallax", 1.0) }).filter(|s| !s.file.is_empty()).collect(),
            hive: hive(&j["hive"]), tops: Table::default(), key,
        })
    }
    /// The middle of the first room of this kind.
    pub fn center(&self, room: SystemTypes) -> Option<Vector2> { self.rooms.iter().find(|r| r.room == room).map(|r| mid(&r.area)) }
    pub fn size(&self) -> Vector2 { self.max - self.min }
}
pub fn mid(area: &[Vector2]) -> Vector2 { area.iter().fold(Vector2::ZERO, |a, b| a + *b) / area.len().max(1) as f32 }
pub fn inside(area: &[Vector2], p: Vector2) -> bool {
    let mut j = area.len().wrapping_sub(1);
    let mut hit = false;
    for i in 0..area.len() {
        let (a, b) = (area[i], area[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { hit = !hit; }
        j = i;
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;
    fn load(gz: &[u8]) -> Def { Def::read(&Json::parse(&String::from_utf8(kit::zip::gunzip(gz).unwrap()).unwrap()).unwrap()).unwrap() }
    #[test]
    fn the_maps_of_atlas_can_be_read() {
        for (key, gz) in [("museum", crate::asset!("maps/museum.json.gz")), ("wald", crate::asset!("maps/wald.json.gz")), ("park", crate::asset!("maps/park.json.gz")), ("train", crate::asset!("maps/train.json.gz")),
            ("amberhive", crate::asset!("maps/amberhive_1f.json.gz")), ("amberhive", crate::asset!("maps/amberhive_2f.json.gz"))] {
            let d = load(gz);
            assert_eq!(d.key, key);
            assert!(d.rooms.len() >= 14 && d.props.len() >= 17, "{key}: {} rooms, {} props", d.rooms.len(), d.props.len());
            assert_eq!(d.casts.len(), d.opaque.len());
            assert!(d.floor_ppm > 0.0 && d.prop_ppm > 0.0 && d.size().x > 10.0);
            assert!(d.rooms.iter().any(|r| r.room == SystemTypes::Reactor) && d.center(SystemTypes::Reactor).is_some());
        }
    }
    #[test]
    fn what_moves_in_the_amberhive() {
        let of = |gz: &[u8]| load(gz).hive.unwrap();
        let (one, two) = (of(crate::asset!("maps/amberhive_1f.json.gz")), of(crate::asset!("maps/amberhive_2f.json.gz")));
        assert!(one.chute.is_none() && two.chute.is_some_and(|c| c[0].y > 20.0 && c[2].y < 20.0));
        assert_eq!((one.zones.len(), one.pit, one.radius), (two.zones.len(), two.pit, two.radius));
        assert!(one.zones.len() > 1 && one.zones.iter().all(|z| z.len() > 2) && one.moving.iter().any(|m| m.0 == "nectar_press" && m.1 > 1));
        assert!(load(crate::asset!("maps/train.json.gz")).hive.is_none());
    }
    #[test]
    fn what_is_missing_has_its_default() {
        let d = Def::read(&Json::parse(r##"{"key":"x","opaque":[[[0,0],[1,0],[1,1]]],"taskFx":{"FixWiring":{"art":"a.png","color":"#FF0000"},"Nope":{"art":"b"},"SwipeCard":{"kind":"x","art":"b"}}}"##).unwrap()).unwrap();
        assert_eq!((d.name.as_str(), d.prefix.as_str(), d.casts.as_slice(), d.dummies.x, d.light, d.camera_zoom), ("x", "x", &[true][..], 3.6, (1.0, 5.0), 1.0));
        assert_eq!(d.task_fx.len(), 1);
        assert_eq!(d.task_fx.iter().next().unwrap().1.color, Color::RED);
        assert!(Def::read(&Json::parse(r#"{"key":"x","format":2}"#).unwrap()).is_err());
        assert!(Def::read(&Json::parse(r#"{"key":"x","rooms":[{"room":"Nowhere"}]}"#).unwrap()).is_err());
        assert!(Def::read(&Json::parse("{}").unwrap()).is_err());
    }
    #[test]
    fn a_point_lies_inside() { let q = [v2(0.0, 0.0), v2(2.0, 0.0), v2(2.0, 2.0), v2(0.0, 2.0)]; assert!(inside(&q, v2(1.0, 1.0)) && !inside(&q, v2(3.0, 1.0))); assert_eq!(mid(&q).x, 1.0); }
}
