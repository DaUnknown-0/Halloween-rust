//! Lobby options of the map, in the order of C#.
use common::opt::{Kind, Opt, With};

pub static SIZE: Opt = Opt::new();
pub static UPPER: Opt = Opt::new();
pub static SECRETS: Opt = Opt::new();
pub static SECRET_COOLDOWN: Opt = Opt::new();
pub static CLOCK: Opt = Opt::new();
pub static CLOCK_DOORS: Opt = Opt::new();
pub static PORTRAIT_HINT: Opt = Opt::new();
pub static DARK_VISION: Opt = Opt::new();
pub static CANDLE_BURN: Opt = Opt::new();
pub static BLOW_OUT: Opt = Opt::new();
pub static ANGEL_ATTACK: Opt = Opt::new();
pub static ANGEL_BREAKOUT: Opt = Opt::new();
pub static ANGEL_BEHAVIOUR: Opt = Opt::new();
pub static ANGEL_TIME_BODIES: Opt = Opt::new();
pub static SUMMONING: Opt = Opt::new();
pub static UNREAD_SUMMON: Opt = Opt::new();
pub static DIXI_HIDE: Opt = Opt::new();
pub static DIXI_TIME: Opt = Opt::new();
pub static DIXI_COOLDOWN: Opt = Opt::new();
pub static RADIO_MIC: Opt = Opt::new();

const HEADING: &str = "Hollowmere Manor";
const CLOCK_SECONDS: [f32; 5] = [90.0, 60.0, 120.0, 180.0, 0.0];
const DARK_FACTORS: [f32; 5] = [0.5, 0.4, 0.6, 0.7, 1.0];
const BLOW_SECONDS: [f32; 5] = [30.0, 20.0, 45.0, 60.0, -1.0];

pub fn create() {
    let k = Kind::General;
    let head = With { header: false, heading: HEADING, ..With::NONE };
    let under = |p: &'static Opt| With { parent: Some(p.opt()), ..With::NONE };
    SIZE.choice(1960, k, "Hollowmere Manor Size", &["Small", "Large"], With { header: true, heading: HEADING, ..With::NONE });
    UPPER.on_off(1939, k, "Hollowmere Upper Floor", true, head);
    SECRETS.on_off(1962, k, "Secret Passages", true, head);
    SECRET_COOLDOWN.number(1963, k, "Secret Passage Cooldown", 10.0, 0.0, 30.0, 5.0, under(&SECRETS));
    CLOCK.choice(1964, k, "Midnight Clock", &["90 s", "60 s", "120 s", "180 s", "Off"], head);
    CLOCK_DOORS.number(1965, k, "Clock Shuts Doors For", 4.0, 0.0, 10.0, 1.0, under(&CLOCK));
    PORTRAIT_HINT.on_off(1966, k, "Portraits Look At Last Body", true, under(&CLOCK));
    DARK_VISION.choice(1967, k, "Dark Room Vision", &["50%", "40%", "60%", "70%", "Off"], head);
    CANDLE_BURN.number(1968, k, "Candle Burn Time", 60.0, 20.0, 120.0, 10.0, under(&DARK_VISION));
    BLOW_OUT.choice(1969, k, "Impostor Blow-Out Cooldown", &["30 s", "20 s", "45 s", "60 s", "Off"], under(&DARK_VISION));
    ANGEL_ATTACK.on_off(1951, k, "Weeping Angels Attack", true, head);
    ANGEL_BREAKOUT.on_off(1953, k, "Angel Breakout Sabotage", true, under(&ANGEL_ATTACK));
    ANGEL_BEHAVIOUR.choice(1955, k, "Weeping Angels Behaviour", &["Gaze", "Awaken", "Stages"], under(&ANGEL_ATTACK));
    ANGEL_TIME_BODIES.on_off(2161, k, "Victims Slip Through Time", true, under(&ANGEL_ATTACK));
    SUMMONING.choice(1954, k, "Summoning Circle", &["Easy", "Hard", "Off"], head);
    UNREAD_SUMMON.choice(1957, k, "Summoning Without Reading", &["Instant Kill", "No Kill"], head);
    DIXI_HIDE.on_off(1956, k, "Hide In The Portable Toilet", true, head);
    DIXI_TIME.choice_from(1958, k, "Hiding Time", &["10s", "15s", "20s", "30s", "45s", "60s", "Unlimited"], 2, under(&DIXI_HIDE));
    DIXI_COOLDOWN.number(1959, k, "Hiding Cooldown", 30.0, 0.0, 60.0, 5.0, under(&DIXI_HIDE));
    RADIO_MIC.choice(2160, k, "Radio Microphone", &["Selected Players", "Everyone", "Off"], head);
}

fn pick<const N: usize>(o: &Opt, l: &[f32; N]) -> f32 { l[(o.sel().max(0) as usize).min(N - 1)] }
/// Seconds between two strikes of the midnight clock, 0 off.
pub fn clock_seconds() -> f32 { pick(&CLOCK, &CLOCK_SECONDS) }
pub fn dark_factor() -> f32 { pick(&DARK_VISION, &DARK_FACTORS) }
/// Seconds until an impostor may blow out again, below 0 off.
pub fn blow_seconds() -> f32 { pick(&BLOW_OUT, &BLOW_SECONDS) }
pub fn upper() -> bool { !UPPER.created() || UPPER.bool() }
pub fn large() -> bool { SIZE.created() && SIZE.sel() == 1 }
