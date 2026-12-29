//! Settings: what the host decides stands in the settings of The Other Roles, the rest in the config of this player. Without The Other Roles
//! the config decides everything, for everybody on his own.
use common::opt::{Kind, Opt, With};
use game::*;
use il2::prelude::*;

crate::shared! {
    pub CONSOLE_STATES: bool = ("Tasks", "ConsoleStates", true, "On Atlas maps, show the state of your own task consoles in the world: a soft sparkle where your next step waits, a yellow badge while a task still needs the console, a green check once it is done. Only you see it.");
    pub MAP_ICONS: bool = ("Tasks", "MapIcons", true, "On Atlas maps, mark your own tasks on the overview map with a small symbol for the kind of task instead of the plain yellow marker. Tasks with several steps also show the number of the next step. Only you see it.");
    SCANNER_HERE: bool = ("MapExtras", "MuseumScanner", false, "Without The Other Roles only: a security arch in the Vesper Museum flashes red when someone walks through it shortly after a kill. With The Other Roles the host option 1731 decides.");
    LANTERNS_HERE: bool = ("MapExtras", "ForestLanterns", false, "Without The Other Roles only: oil lanterns along the Forest Station paths. Anyone can light one, impostors can snuff it out; standing in its light lets you see further. With The Other Roles the host option 1732 decides.");
    pub FIREWORKS: bool = ("MapExtras", "ParkFireworks", true, "Host only: fireworks over Moonlight Carnival every 70 to 110 s. Each burst lights up the night and briefly widens everyone's vision.");
    pub BIRDS: bool = ("MapExtras", "ForestBirds", true, "On Forest Station, small flocks of birds sit along the forest paths and fly up above the trees when someone walks past. Flying birds can be seen from anywhere on your screen, even in the dark.");
    CRISES_HERE: bool = ("VanillaCrises", "Enabled", false, "Extra sabotages on the vanilla maps (Skeld, Polus, Airship). With The Other Roles installed this is a HOST setting in the TOR settings (General tab, 'Atlas: Extra Sabotages'); this entry is only the fallback.");
    FLOORS_HERE: i32 = ("Amberhive", "Floors", 0, "Amberhive: 0 = one floor, 1 = two floors (the Crown). With The Other Roles installed this is a HOST setting (General tab, 'Amberhive Floors'); this entry is only the fallback.");
    POLLEN_HERE: bool = ("Amberhive", "PollenTrails", false, "Pollen trails without The Other Roles. With The Other Roles, the host option is used.");
    INTRO_HERE: i32 = ("Cinematics", "IntroMode", 0, "Map intro without The Other Roles: 0 = once per evening, 1 = every round, 2 = off. With The Other Roles the host option 1728 decides.");
    pub SOUND: bool = ("Amberhive Sound", "Enabled", true, "Play the quiet ambience on Amberhive.");
    pub SOUND_VOLUME: i32 = ("Amberhive Sound", "Volume", 60, "Volume of the Amberhive ambience in percent.") in "0;100";
}

/// An extra sabotage on the maps of the game. Its number in the messages is its place in `CRISES`, beginning with 1.
pub struct Crisis { pub key: &'static str, pub title: &'static str, pub map: &'static str, pub replaces: &'static str, here: &'static crate::lead::Shared<String>, opt: Opt }
macro_rules! crises { ($($n:ident $key:literal $title:literal $map:literal $replaces:literal;)*) => {
    crate::shared! { $($n: String = ("VanillaCrises", $key, "Extra", concat!($title, " on ", $map, ": Extra, Replace (", $replaces, ") or Off."));)* }
    pub static CRISES: [Crisis; 7] = [$(Crisis { key: $key, title: $title, map: $map, replaces: $replaces, here: &$n, opt: Opt::new() }),*];
}; }
crises! {
    ENGINE "SkeldEngineFailure" "Engine Failure" "Skeld" "Reactor";
    METEORS "SkeldMeteorShower" "Meteor Shower" "Skeld" "Reactor";
    BLIZZARD "PolusBlizzard" "Blizzard" "Polus" "Seismic";
    LAVA "PolusLavaFlood" "Lava Flood" "Polus" "Seismic";
    TURBULENCE "AirshipTurbulence" "Turbulence" "Airship" "Crash Course";
    BLACKOUT "FlashlightBlackout" "Blackout" "all maps" "Lights";
    COMMS "CommsChaos" "Comms Chaos" "all maps" "Comms";
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Extra, Replace, Off }

static HEADER: Opt = Opt::new();
static INTRO: Opt = Opt::new();
static FLOORS: Opt = Opt::new();
static POLLEN: Opt = Opt::new();
static SCANNER: Opt = Opt::new();
static LANTERNS: Opt = Opt::new();

fn index(o: &Opt, here: impl Fn() -> i32) -> i32 { if o.created() { o.sel() } else { here() } }
/// What an option of Atlas says: `=name` is how a guest asks.
macro_rules! chosen { ($($n:ident $name:literal $o:ident $here:expr;)*) => {
    $(fn $n() -> i32 { if crate::lead::here() { index(&$o, || $here) } else { common::atlas::setting($name).and_then(|s| s.parse().ok()).unwrap_or(0) } })*
    il2::on_load! { if crate::lead::here() { $(crate::lead::tell($name, || $n().to_string());)* } }
}; }
chosen! {
    intro_index "=intro" INTRO INTRO_HERE.get(); floors_index "=floors" FLOORS FLOORS_HERE.get(); pollen_index "=pollen" POLLEN POLLEN_HERE.get() as i32;
    scanner_index "=scanner" SCANNER SCANNER_HERE.get() as i32; lanterns_index "=lanterns" LANTERNS LANTERNS_HERE.get() as i32;
}
/// Of the vanilla maps, asked by the crises.
pub fn crises_on() -> bool { index(&HEADER, || CRISES_HERE.get() as i32) == 1 }
/// `n`: number of the crisis, beginning with 1.
pub fn crisis(n: u8) -> Mode {
    let Some(c) = (n as usize).checked_sub(1).and_then(|i| CRISES.get(i)) else { return Mode::Off };
    match index(&c.opt, || match c.here.get().as_str() { "Replace" => 1, "Off" => 2, _ => 0 }) { 0 => Mode::Extra, 1 => Mode::Replace, _ => Mode::Off }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Intro { OncePerEvening, EveryRound, Off }
pub fn intro() -> Intro { match intro_index() { 0 => Intro::OncePerEvening, 1 => Intro::EveryRound, _ => Intro::Off } }
/// 0 one floor, 1 two.
pub fn amberhive_floors() -> i32 { floors_index().clamp(0, 1) }
pub fn pollen() -> bool { pollen_index() == 1 }
pub fn scanner() -> bool { scanner_index() == 1 }
pub fn lanterns() -> bool { lanterns_index() == 1 }

/// Is The Other Roles here?
pub fn there() -> bool { guard(|| tor::CustomOption::options()).is_ok() }
pub(crate) fn create() {
    if !there() { return; }
    const ON: &[&str] = &["Off", "On"];
    let head = With::HEADER;
    HEADER.choice(1720, Kind::General, "Atlas: Extra Sabotages On Vanilla Maps", ON, head);
    for (i, c) in CRISES.iter().enumerate() { c.opt.choice(1721 + i as i32, Kind::General, &format!("{} ({})", c.title, c.map), &["Extra", &format!("Replaces {}", c.replaces), "Off"], With { parent: Some(HEADER.opt()), ..With::NONE }); }
    INTRO.choice(1728, Kind::General, "Atlas: Map Intro", &["Once Per Evening", "Every Round", "Off"], head);
    FLOORS.choice(1729, Kind::General, "Amberhive Floors", &["1 Floor", "2 Floors"], head);
    POLLEN.choice(1730, Kind::General, "Amberhive Pollen Trails", ON, With::NONE);
    SCANNER.choice(1731, Kind::General, "Museum Security Scanner", ON, head);
    LANTERNS.choice(1732, Kind::General, "Forest Lanterns", ON, head);
}
// Behind the options of all other mods, however late those are made.
patch! { MENU = MainMenuManager::M_Start, (this: MainMenuManager); when { HEADER.created() } postfix {
    static DONE: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
    if DONE.replace(true) { return; }
    let list = tor::CustomOption::options();
    let order = [&HEADER].into_iter().chain(CRISES.iter().map(|c| &c.opt)).chain([&INTRO, &FLOORS, &POLLEN, &SCANNER, &LANTERNS]);
    for o in order.filter(|o| o.created()) {
        if list.remove(&o.opt()) { list.add(&o.opt()); }
    }
} }

il2::on_test! {
    // `do tormods atlas_option 1731 [n]`: chooses, and says what the mod reads and whether The Other Roles has it in its list
    "atlas_option" => |a| {
        let n = |i: usize| a.get(i).and_then(|v| v.parse::<i32>().ok());
        let Some(o) = n(0).and_then(common::opt::by_id) else { return format!("not created, there {}", there()) };
        if let Some(v) = n(1) { o.opt().set_selection(v); }
        let l = tor::CustomOption::options();
        format!("{}, listed {} of {}", o.sel(), (0..l.len()).filter(|i| l.get(*i).id() == o.id()).count(), l.len())
    };
}
