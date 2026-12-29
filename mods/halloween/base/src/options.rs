//! Every option of the mod in the lobby settings, in the order of the C# version. Those of Hollowmere stand in `hw-hollowmere`, those of
//! Ravenhollow are made by `ravenhollow()` when the map registers: without Unknown's Atlas there are none.
//! `options::xenomorph::RATE.sel()`, `.bool()`, `.num()`.
use crate::prelude::*;
use tor::CustomOptionHolder;

macro_rules! opts { ($($(#[$m:meta])* $v:vis mod $n:ident { $($o:ident),* $(,)? })*) => { $($(#[$m])* $v mod $n { use common::opt::Opt; $(pub static $o: Opt = Opt::new();)* })* } }
opts! {
    /// `ANIMS` switches all costume scenes, `scene(key)` one of them.
    pub mod costumes { ANIMS }
    pub mod xenomorph { RATE, MIN_PLAYERS, DURATION, COOLDOWN, KILL_COOLDOWN, SPEED, VENTS, EXCLUDE_JACKAL }
    pub mod banshee { RATE, COOLDOWN, SCREAMS, REVEAL }
    pub mod cobweb { ON, COOLDOWN, HOLD, PER_IMPOSTOR }
    pub mod cold_spot { ON, PER_GHOST, CHILL }
    pub mod masquerade { ON, SAME_COLOR }
    pub mod look { ON, GHOSTS, SPELL }
    pub mod scaredy { RATE, MARK, COOLDOWN }
    pub mod mirrors { ON, FOG, ATLAS }
    pub mod parade { ON, DURATION, COOLDOWN, USES }
    pub mod haunted_killer { ON, RANGE, SOUND }
    pub mod tasks { SKINS, HAUNTED }
    pub mod titles { ON }
    pub mod outbreak { ON, PER_ZOMBIE, ROUND_TIME, INFECT_COOLDOWN, SPEED, TURN_TIME, VENTS }
    pub mod survivor { ON, SURVIVORS, DEAD_TASKS, ESCAPE_TIME, FREEZE, SPEED }
    pub mod ravenhollow { FOG, MIASMA, KNELL }
}
/// Costumes that have a scene of their own, in the order of their numbers: 1970 to 1979, then 1944 on (`HalloweenCostumes.Costumes`). New ones go to the end.
pub const SCENES: [(&str, &str); 13] = [("freddy", "Freddy"), ("jason", "Jason"), ("xeno", "Xenomorph"), ("ghostface", "Ghostface"), ("thing", "Thing"), ("predator", "Predator"), ("sadako", "Sadako"),
    ("spider", "Spider"), ("pumpkin", "Pumpkin Head"), ("reaper", "Reaper"), ("vampire", "Vampire"), ("medusa", "Medusa"), ("angel", "Weeping Angel")];
static SCENE: [Opt; SCENES.len()] = [const { Opt::new() }; SCENES.len()];
/// The host wants the scene of this costume. One without a number of its own (online costumes) goes with `ANIMS`.
pub fn scene(key: &str) -> bool { costumes::ANIMS.bool() && SCENES.iter().position(|s| s.0 == key).is_none_or(|i| SCENE[i].bool()) }

/// "20s" is 20.
pub fn seconds(o: &Opt, values: &[f32]) -> f32 { values[(o.sel().max(0) as usize).min(values.len() - 1)] }
pub const REVEAL: [f32; 6] = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0];
pub const COBWEB_COOLDOWN: [f32; 4] = [20.0, 30.0, 45.0, 60.0];
pub const COBWEB_HOLD: [f32; 4] = [2.0, 3.0, 4.0, 5.0];
pub const SCAREDY_MARK: [f32; 6] = [2.0, 3.0, 4.0, 5.0, 6.0, 8.0];
pub const SCAREDY_COOLDOWN: [f32; 6] = [0.0, 5.0, 10.0, 15.0, 20.0, 30.0];
pub const MIRROR_FOG: [f32; 4] = [0.0, 5.0, 10.0, 15.0];
pub const PARADE_DURATION: [f32; 4] = [20.0, 25.0, 30.0, 40.0];
pub const PARADE_COOLDOWN: [f32; 6] = [30.0, 45.0, 60.0, 90.0, 120.0, 180.0];

fn head(heading: &'static str) -> With<'static> { With { header: true, heading, ..With::NONE } }
fn under(p: &'static Opt) -> With<'static> { With { parent: Some(p.opt()), ..With::NONE } }
/// A list whose usual value is not the first one. The C# version wrote it once into the settings of players who still had the first; so does this one.
fn list(o: &Opt, id: i32, k: Kind, name: &str, values: &[&str], usual: usize, w: With) {
    o.choice_from(id, k, name, values, usual, w);
    let done = host::Setting::<bool>::bind("OptionDefaults", &id.to_string(), false, "Internal: the default of this option has been written once.");
    if done.get() { return; }
    let entry = o.opt().entry();
    if entry.is("BepInEx.Configuration.ConfigEntry{int}") && thunk!("get|BepInEx.Configuration.ConfigEntry{int}|Value" => i32, &entry => &Managed) == 0 {
        thunk!("set|BepInEx.Configuration.ConfigEntry{int}|Value" => (), &entry => &Managed, usual as i32 => i32);
        o.opt().set_selection(usual as i32);
    }
    done.set(true);
}

pub(crate) fn create() {
    let (general, impostor, neutral, crew, modifier) = (Kind::General, Kind::Impostor, Kind::Neutral, Kind::Crewmate, Kind::Modifier);
    let rates = CustomOptionHolder::rates();
    {
        use banshee::*;
        RATE.choice_list(1983, crew, "Banshee", &rates, With::HEADER);
        COOLDOWN.number(1984, crew, "Banshee Scream Cooldown", 30.0, 10.0, 90.0, 2.5, under(&RATE));
        SCREAMS.number(1985, crew, "Banshee Number Of Screams", 2.0, 1.0, 10.0, 1.0, under(&RATE));
        list(&REVEAL, 1986, crew, "Banshee Scream Reveals For", &["1s", "1.5s", "2s", "2.5s", "3s", "4s"], 2, under(&RATE));
    }
    {
        use cobweb::*;
        ON.on_off(2172, impostor, "Cobweb Trap", false, head("Cobweb Trap"));
        list(&COOLDOWN, 2173, impostor, "Cobweb Cooldown", &["20s", "30s", "45s", "60s"], 1, under(&ON));
        list(&HOLD, 2174, impostor, "Cobweb Holds For", &["2s", "3s", "4s", "5s"], 1, under(&ON));
        list(&PER_IMPOSTOR, 2175, impostor, "Cobwebs Per Impostor", &["1", "2", "3"], 1, under(&ON));
    }
    {
        use cold_spot::*;
        ON.on_off(2190, general, "Ghost Cold Spots", false, head("Ghost Cold Spots"));
        list(&PER_GHOST, 2191, general, "Cold Spots Per Ghost", &["1", "2", "3"], 1, under(&ON));
        CHILL.choice(2192, general, "Cold Spot Chill", &["Breath Only", "Breath + Slow"], under(&ON));
    }
    costumes::ANIMS.on_off(1793, general, "Halloween Costume Kill Animations", true, head("Unknown's Halloween"));
    for (i, (_, name)) in SCENES.iter().enumerate() {
        SCENE[i].on_off(if i < 10 { 1970 + i as i32 } else { 1934 + i as i32 }, general, &format!("Kill Animation: {name}"), true, under(&costumes::ANIMS));
    }
    masquerade::ON.on_off(1980, general, "Masquerade Ball", false, head("Masquerade Ball"));
    masquerade::SAME_COLOR.on_off(1981, general, "Masquerade: Same Color For All", true, under(&masquerade::ON));
    look::ON.on_off(2100, general, "Halloween Look (Meeting, End Screen)", true, head("Halloween Look"));
    look::GHOSTS.on_off(2101, general, "Costume Ghosts", true, With::NONE);
    look::SPELL.on_off(2102, general, "Guesser Spell Sound", true, With::NONE);
    {
        use scaredy::*;
        RATE.choice_list(2060, modifier, "Scaredy-Cat", &rates, With::HEADER);
        list(&MARK, 2061, modifier, "Scaredy-Cat Mark Shows For", &["2s", "3s", "4s", "5s", "6s", "8s"], 2, under(&RATE));
        list(&COOLDOWN, 2062, modifier, "Scaredy-Cat Scream Cooldown", &["0s", "5s", "10s", "15s", "20s", "30s"], 2, under(&RATE));
    }
    {
        use mirrors::*;
        ON.on_off(2065, general, "Haunted Mirrors", false, head("Haunted Mirrors"));
        list(&FOG, 2066, general, "Mirrors Fog After A Reflection", &["Off", "5s", "10s", "15s"], 2, under(&ON));
        ATLAS.on_off(2067, general, "Haunted Mirrors On Atlas Maps", true, under(&ON));
    }
    {
        use parade::*;
        ON.on_off(2070, impostor, "Phantom Parade", false, head("Phantom Parade"));
        list(&DURATION, 2071, impostor, "Phantom Parade Duration", &["20s", "25s", "30s", "40s"], 2, under(&ON));
        list(&COOLDOWN, 2072, impostor, "Phantom Parade Cooldown", &["30s", "45s", "60s", "90s", "120s", "180s"], 2, under(&ON));
        USES.choice(2073, impostor, "Phantom Parade Uses Per Game", &["1", "2", "3", "Unlimited"], under(&ON));
    }
    {
        use haunted_killer::*;
        ON.on_off(2074, general, "Haunted Killers", false, head("Haunted Killers"));
        list(&RANGE, 2075, general, "Haunt Range", &["1m", "1.5m", "2m", "2.5m", "3m"], 1, under(&ON));
        SOUND.on_off(2076, general, "Haunt Sound", true, under(&ON));
    }
    tasks::SKINS.on_off(2140, general, "Halloween Tasks", true, head("Halloween Tasks"));
    tasks::HAUNTED.choice(2141, general, "Haunted Tasks", &["Off", "10%", "20%", "30%"], With::NONE);
    titles::ON.on_off(2120, general, "Halloween Titles Of The Evening", true, head("Halloween Titles"));
    {
        use xenomorph::*;
        RATE.choice_list(1785, neutral, "Xenomorph", &rates, With::HEADER);
        MIN_PLAYERS.number(1786, neutral, "Xenomorph Minimum Players To Spawn", 7.0, 4.0, 15.0, 1.0, under(&RATE));
        DURATION.number(1787, neutral, "Transformation Duration", 20.0, 5.0, 60.0, 2.5, under(&RATE));
        COOLDOWN.number(1788, neutral, "Transformation Cooldown", 30.0, 10.0, 90.0, 2.5, under(&RATE));
        KILL_COOLDOWN.number(1789, neutral, "Xenomorph Kill Cooldown", 10.0, 2.5, 45.0, 2.5, under(&RATE));
        SPEED.choice(1790, neutral, "Xenomorph Speed While Transformed", &["1x", "1.1x", "1.2x", "1.3x", "1.4x", "1.5x"], under(&RATE));
        VENTS.on_off(1791, neutral, "Xenomorph Can Use Vents While Transformed", true, under(&RATE));
        EXCLUDE_JACKAL.on_off(1792, neutral, "Jackal And Xenomorph Exclude Each Other", true, under(&RATE));
    }
    {
        use outbreak::*;
        ON.on_off(2040, general, "Zombie Outbreak", false, head("Zombie Outbreak"));
        PER_ZOMBIE.number(2041, general, "Players Per Start Zombie", 6.0, 4.0, 10.0, 1.0, under(&ON));
        ROUND_TIME.choice_from(2042, general, "Zombie Outbreak Round Time", &["2 min", "3 min", "4 min", "5 min", "6 min", "8 min"], 2, under(&ON));
        INFECT_COOLDOWN.choice_from(2043, general, "Infect Cooldown", &["5s", "10s", "15s", "20s", "25s", "30s"], 2, under(&ON));
        SPEED.choice_from(2044, general, "Zombie Speed", &["70%", "75%", "80%", "85%", "90%", "95%", "100%"], 3, under(&ON));
        TURN_TIME.choice_from(2045, general, "Time Until A Bitten Player Turns", &["1s", "2s", "3s", "4s", "5s"], 2, under(&ON));
        VENTS.on_off(2046, general, "Zombies Can Use Vents", false, under(&ON));
    }
    {
        use survivor::*;
        ON.on_off(2050, general, "Sole Survivor", false, head("Sole Survivor"));
        SURVIVORS.choice_from(2051, general, "Sole Survivor: Last Survivors", &["1", "1-2"], 1, under(&ON));
        DEAD_TASKS.choice_from(2052, general, "Sole Survivor: Dead Crew Tasks Needed", &["Not Counted", "50%", "75%", "100%"], 1, under(&ON));
        ESCAPE_TIME.choice_from(2053, general, "Sole Survivor: Escape Time", &["30s", "45s", "60s", "90s", "120s"], 2, under(&ON));
        FREEZE.choice_from(2054, general, "Sole Survivor: Killer Freeze", &["3s", "5s", "8s", "10s"], 1, under(&ON));
        SPEED.choice_from(2055, general, "Sole Survivor: Survivor Speed", &["100%", "110%", "120%", "130%"], 1, under(&ON));
    }
}
/// For `hw-maps`, once, right before it registers the map: after the options of Hollowmere.
pub fn ravenhollow() {
    use ravenhollow::*;
    FOG.choice(1990, Kind::General, "Ravenhollow Fog", &["Light", "Thick", "Off"], head("Ravenhollow Cemetery"));
    MIASMA.choice(1991, Kind::General, "Miasma Vision", &["75%", "60%", "90%", "Off"], With::NONE);
    KNELL.on_off(1992, Kind::General, "Death Knell Dims Vision", true, With::NONE);
}
