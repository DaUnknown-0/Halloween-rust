//! The minigames of Hollowmere Manor, Glacier Lodge and the winter chute: package `winter` of AUFTRAG_ATLAS.md.
use atlas_base::prelude::*;

mod boilers;
mod brake_wheel;
mod bulbs;
mod cable_brake;
mod chestnuts;
mod chop;
mod chute;
mod cocoa;
mod crows;
mod dark_search;
mod dome;
mod fuel;
mod gear_train;
mod hearth;
mod infusion;
mod marshmallow;
mod matches;
mod mood_light;
mod parts;
mod patchboard;
mod pull_start;
mod recipe;
mod resurface;
mod sack;
mod scope;
mod seals;
mod second;
mod shapes;
mod shovel;
mod signature;
mod siren;
mod ski_pass;
mod ski_wax;
mod slide_box;
mod snap;
mod snow_cannon;
mod snow_probe;
mod stoke;
mod sweep;
mod swing;
mod tape_deck;
mod taproom;
mod thaw;
mod tuner;
mod wall_safe;
mod warm_up;
mod watering;
mod wind_gauge;

use games::Game;

static GAMES: &[Game] = &[
    Game("tapedeck", "", |s| if s == 0 { Box::<tape_deck::Record>::default() } else { Box::<tape_deck::Thread>::default() }),
    Game("sack", "", |s| if s == 0 { Box::<sack::Fill>::default() } else { Box::<sack::Throw>::default() }),
    Game("bulbs", "", |_| Box::<bulbs::Bulbs>::default()),
    Game("signature", "", |_| Box::<signature::Signature>::default()),
    Game("wallsafe", "", |_| Box::<wall_safe::WallSafe>::default()),
    Game("moodlight", "", |_| Box::<mood_light::MoodLight>::default()),
    Game("boilers", "", |_| Box::<boilers::Boilers>::default()),
    Game("patchboard", "", |s| if s == 0 { Box::<patchboard::Board>::default() } else { Box::<patchboard::Lever>::default() }),
    Game("hearth", "", |_| Box::<hearth::Hearth>::default()),
    Game("darksearch", "", |_| Box::<dark_search::DarkSearch>::default()),
    Game("seals", "", |_| Box::<seals::Seals>::default()),
    Game("tuner", "", |_| Box::<tuner::Tuner>::default()),
    Game("dome", "", |_| Box::<dome::Dome>::default()),
    Game("scope", "", |_| Box::<scope::Scope>::default()),
    Game("sweep", "", |_| Box::<sweep::Sweep>::default()),
    Game("slidebox", "", |_| Box::<slide_box::SlideBox>::default()),
    Game("crows", "", |_| Box::<crows::Crows>::default()),
];
pub fn start() { games::add(GAMES); second::start(); }
