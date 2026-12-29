//! The minigames of Museum, Forest Station, Carnival, Express and Amberhive: package `mechanics` of AUFTRAG_ATLAS.md.
use atlas_base::prelude::*;

mod bake;
mod beam;
mod brakes;
mod codes;
mod crank;
mod dust;
mod fill;
mod focus;
mod fuse;
mod gauges;
mod generator;
mod glyphs;
mod hold_targets;
mod hold_track;
mod lanterns;
mod light;
mod music_box;
mod night_light;
mod path;
mod pump;
mod sample;
mod saw;
mod sort;
mod spirit;
mod splice;
mod switches;
mod targets;
mod ticket;
mod till;
mod timecard;
mod tomb;
pub mod tools;
#[cfg(feature = "play")]
mod tour;
mod transfer;
mod tune;
mod valves;

use fill::Fill;
use fuse::{Fuse, Route, Switch};
use gauges::{Align, Climate};
use hold_targets::HoldTargets;
use hold_track::HoldTrack;
use sample::Sample;
use sort::{Kind, Lever, Sort};
use switches::Switches;
use targets::Targets;
use transfer::Transfer;
use tune::Tune;

/// Name of the game in the map file, its title when the map has none, and what opens for this step of the task.
static GAMES: &[Game] = &[
    Game("dust", "", |_| Box::<dust::Dust>::default()),
    Game("candy", "", |_| Box::<dust::Dust>::default()),
    Game("pump", "", |_| Box::new(pump::Pump::new())),
    Game("brakes", "", |_| Box::new(pump::Pump::new())),
    Game("till", "", |_| Box::<till::Till>::default()),
    Game("bins", "", |s| if s == 0 { Box::new(Sort::new(Kind::Museum)) } else { Box::new(Lever::new(false)) }),
    Game("lunch", "", |s| if s == 0 { Box::new(Sort::new(Kind::Museum)) } else { Box::new(Lever::new(false)) }),
    Game("compost", "", |s| if s == 0 { Box::new(Sort::new(Kind::Forest)) } else { Box::new(Lever::new(true)) }),
    Game("popcorn", "", |s| if s == 0 { Box::new(Sort::new(Kind::Park)) } else { Box::new(Lever::new(false)) }),
    Game("grate", "", |_| Box::new(Sort::new(Kind::Grate))),
    Game("fuse", "", |s| if s == 0 { Box::<Fuse>::default() } else { Box::new(Switch::new(false)) }),
    Game("route", "", |s| if s == 0 { Box::<Route>::default() } else { Box::new(Switch::new(true)) }),
    Game("ridepower", "", |s| if s == 0 { Box::<Route>::default() } else { Box::new(Switch::new(false)) }),
    Game("light", "", |_| Box::<light::Light>::default()),
    Game("tomb", "", |_| Box::<tomb::Tomb>::default()),
    Game("projector", "", |_| Box::<focus::Projector>::default()),
    Game("binoculars", "", |_| Box::<focus::Binoculars>::default()),
    Game("balloon", "", |_| Box::<focus::Binoculars>::default()),
    Game("hiero", "", |_| Box::<glyphs::Glyphs>::default()),
    Game("ridekeys", "", |_| Box::<glyphs::Glyphs>::default()),
    Game("vault", "", |_| Box::<beam::Beam>::default()),
    Game("spotlights", "", |_| Box::<beam::Beam>::default()),
    Game("valves", "", |_| Box::<valves::Valves>::default()),
    Game("splice", "", |_| Box::<splice::Splice>::default()),
    Game("lightstring", "", |_| Box::<splice::Splice>::default()),
    Game("climate", "", |_| Box::<Climate>::default()),
    Game("motors", "", |_| Box::<Climate>::default()),
    Game("flywheel", "", |_| Box::new(Align::new("task_steel_panel.png", "task_flywheel.png", "FLYWHEEL"))),
    Game("saw", "", |s| Box::new(if s == 0 { Align::new("task_wald_panel.png", "task_sawblade.png", "SAW BLADE") } else { Align::new("task_wald_panel.png", "task_propeller.png", "OUTBOARD") })),
    Game("ridemotors", "", |s| Box::new(if s == 0 { Align::new("task_park_panel.png", "task_park_gear.png", "CAROUSEL") } else { Align::new("task_park_panel.png", "task_park_bumper.png", "BUMPER CARS") })),
    Game("generator", "", |_| Box::<generator::Generator>::default()),
    Game("steam", "", |s| Box::new(Fill::new(s % 2 == 1, false))),
    Game("refuel", "", |s| Box::new(Fill::new(s % 2 == 1, true))),
    Game("ridefuel", "", |s| Box::new(Fill::new(s % 2 == 1, true))),
    Game("constellation", "", |_| Box::<path::Constellation>::default()),
    Game("patrol", "", |_| Box::<path::Patrol>::default()),
    Game("parade", "", |_| Box::<path::Patrol>::default()),
    Game("moths", "", |_| Box::new(Targets::new(false))),
    Game("census", "", |_| Box::new(Targets::new(true))),
    Game("gallery", "", |_| Box::new(Targets::new(true))),
    Game("pigment", "", |_| Box::new(Sample::new(false))),
    Game("allergen", "", |_| Box::new(Sample::new(false))),
    Game("water", "", |_| Box::new(Sample::new(true))),
    Game("audio", "", |_| Box::new(Transfer::new(false))),
    Game("trailcam", "", |_| Box::new(Transfer::new(true))),
    Game("photos", "", |_| Box::new(Transfer::new(true))),
    Game("timecard", "", |_| Box::<timecard::Timecard>::default()),
    Game("lanterns", "", |_| Box::<lanterns::Lanterns>::default()),
    Game("watering", "", |_| Box::<HoldTargets>::default()),
    Game("roast", "", |_| Box::<HoldTargets>::default()),
    Game("feed", "", |_| Box::<HoldTargets>::default()),
    Game("bake", "", |_| Box::<bake::Bake>::default()),
    Game("spirit", "SPIRIT BOARD", |_| Box::<spirit::Spirit>::default()),
    // sabotages
    Game("alarm", "", |_| Box::new(HoldTrack::new(false))),
    Game("brakefail", "", |_| Box::new(HoldTrack::new(false))),
    Game("fire", "", |_| Box::new(HoldTrack::new(true))),
    Game("climatefail", "", |_| Box::<codes::Keypad>::default()),
    Game("waterworks", "", |_| Box::<codes::ValvePlan>::default()),
    Game("ammonia", "", |_| Box::<codes::ValvePlan>::default()),
    Game("fusebox", "", |_| Box::new(Switches::new(false))),
    Game("blackout", "", |_| Box::new(Switches::new(false))),
    Game("breakers", "", |_| Box::new(Switches::new(true))),
    Game("cctv", "", |_| Box::new(Tune::new(false))),
    Game("antenna", "", |_| Box::new(Tune::new(true))),
    Game("feedback", "", |_| Box::new(Tune::new(true))),
    Game("sawlog", "FALLEN TREE", |_| Box::<saw::Saw>::default()),
    Game("rexmusic", "REX AWAKE", |_| Box::<music_box::MusicBox>::default()),
    Game("rexlight", "REX AWAKE", |_| Box::<night_light::NightLight>::default()),
    Game("ticketpunch", "CONDUCTOR'S ROUND", |_| Box::<ticket::Ticket>::default()),
    Game("brakelever", "RUNAWAY TRAIN", |_| Box::<brakes::Lever>::default()),
    Game("handbrake", "RUNAWAY TRAIN", |_| Box::<brakes::Wheel>::default()),
    Game("hatchcrank", "SMOKE IN THE CARS", |_| Box::<brakes::Hatch>::default()),
];
pub fn start() { games::add(GAMES); }
