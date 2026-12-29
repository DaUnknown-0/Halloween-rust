//! The omen of the round (C# `Omens`, `OmenSettings`): rules of the host, the draw, and what each omen does.
use crate::shared::*;
use crate::{art, omens_fx as fx, omens_menu as menu, spooks};
use atlas_base::sabotage;
use hw_base::OMENS;
use season::uc;

pub(crate) const COUNT: u8 = 7;
pub(crate) const NONE: u8 = 255;
pub(crate) const ALL: u8 = (1 << COUNT) - 1;
pub(crate) const RAVEN: u8 = 0;
pub(crate) const NEW_MOON: u8 = 1;
pub(crate) const FULL_MOON: u8 = 2;
pub(crate) const BAT_NIGHT: u8 = 3;
pub(crate) const HARVEST: u8 = 4;
pub(crate) const SILENT_NIGHT: u8 = 5;
pub(crate) const THUNDERSTORM: u8 = 6;
pub(crate) const KEYS: [&str; 7] = ["raven", "newmoon", "fullmoon", "batnight", "harvest", "silentnight", "thunderstorm"];
const LABELS: [&str; 7] = ["Raven", "NewMoon", "FullMoon", "BatNight", "Harvest", "SilentNight", "Thunderstorm"];
pub(crate) const NAMES: [&str; 7] = ["Raven Omen", "New Moon", "Full Moon", "Bat Night", "Harvest", "Silent Night", "Thunderstorm"];
pub(crate) const TINTS: [Color; 7] = [
    Color::rgb(0.62, 0.55, 0.78), Color::rgb(0.55, 0.62, 0.86), Color::rgb(1.0, 0.92, 0.62), Color::rgb(0.78, 0.45, 0.85),
    Color::rgb(1.0, 0.6, 0.18), Color::rgb(0.65, 0.86, 1.0), Color::rgb(0.8, 0.88, 1.0),
];
pub(crate) fn line(o: u8) -> &'static str {
    match o {
        RAVEN => say("20 s nach einem Kill kreisen Raben über der Leiche. Alle sehen sie.", "20 s after a kill, ravens circle over the body. Everybody sees them."),
        NEW_MOON => say("Kein Mondlicht: alle sehen 20 % weniger.", "No moonlight: everybody sees 20 % less."),
        FULL_MOON => say("Helle Nacht: alle sehen etwas weiter, der Werewolf bleibt länger verwandelt.", "A bright night: everybody sees a little further, the Werewolf stays transformed longer."),
        BAT_NIGHT => say("Fledermäuse in den Kabeln: Comms-Sabotage muss zweimal repariert werden.", "Bats in the cables: a Comms sabotage has to be fixed twice."),
        HARVEST => say("Reiche Ernte: doppelt so viele Süßigkeiten.", "A rich harvest: twice as many candies."),
        SILENT_NIGHT => say("Der Notfallknopf schweigt 60 s nach Rundenstart und nach jedem Meeting.", "The emergency button stays silent for 60 s after the start and after every meeting."),
        THUNDERSTORM => say("Ab und zu erhellt ein Blitz alles bis zum Bildschirmrand.", "Now and then lightning lights up everything to the edge of the screen."),
        _ => "",
    }
}

const SUB_RULES: u8 = 0;
const SUB_OMEN: u8 = 1;
const SUB_SPOOKS: u8 = 2;
const SUB_MIDNIGHT: u8 = 3;

// their own file, like the C# version: com.daunknown.unknownshalloween.omens.cfg
il2::cfg! {
    pub(crate) SAVED_OMENS: bool = ("@omens|Omens", "Enabled", false, "An omen of the round (host setting, sent to everyone).");
    pub(crate) SAVED_OFF: String = ("@omens|Omens", "Disabled Omens", "", "Omens that are not in the pot, comma separated.");
    pub(crate) SAVED_SPOOKS: bool = ("@omens|Spook Moments", "Enabled", false, "Harmless spook moments every one to two minutes plus the midnight moment.");
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Rules { pub enabled: bool, pub pot: u8, pub spooks: bool }
const PLAIN: Rules = Rules { enabled: false, pot: ALL, spooks: false };
impl std::fmt::Display for Rules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let pot: Vec<_> = (0..COUNT).filter(|i| self.pot & (1 << i) != 0).map(|i| LABELS[i as usize]).collect();
        write!(f, "omens {} (pot {}), spooks {}", self.enabled, pot.join(","), self.spooks)
    }
}
/// The pot of the config: all but the ones named, all when nothing would be left.
pub(crate) fn pot_of(off: &str) -> u8 {
    let off: Vec<&str> = off.split(',').map(str::trim).filter(|x| !x.is_empty()).collect();
    let pot = (0..COUNT).filter(|i| !off.contains(&LABELS[*i as usize])).fold(0, |p, i| p | 1 << i);
    if pot == 0 { ALL } else { pot }
}
pub(crate) fn off_of(pot: u8) -> String { (0..COUNT).filter(|i| pot & (1 << i) == 0).map(|i| LABELS[i as usize]).collect::<Vec<_>>().join(",") }

struct Kill { victim: u8, at: Vector2, when: f32, gone: bool }
struct State {
    rules: Cell<Rules>, send_at: Cell<f32>, resend_at: Cell<f32>,
    current: Cell<u8>, seed: Cell<i32>, drawn: Cell<bool>,
    was_round: Cell<bool>, was_meeting: Cell<bool>, intro_done: Cell<bool>, round_seen: Cell<f32>, played: Cell<f32>,
    card_shown: Cell<bool>, meeting_end: Cell<f32>, silent_until: Cell<f32>,
    wolf_longer: Cell<bool>, comms_was: Cell<bool>, comms_again: Cell<bool>, rebreak_at: Cell<f32>, bat: Cell<&'static str>,
    kills: RefCell<Vec<Kill>>, bodies_at: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State {
    rules: Cell::new(PLAIN), send_at: Cell::new(-1.0), resend_at: Cell::new(0.0),
    current: Cell::new(NONE), seed: Cell::new(0), drawn: Cell::new(false),
    was_round: Cell::new(false), was_meeting: Cell::new(false), intro_done: Cell::new(false), round_seen: Cell::new(-1.0), played: Cell::new(0.0),
    card_shown: Cell::new(false), meeting_end: Cell::new(-100.0), silent_until: Cell::new(-1.0),
    wolf_longer: Cell::new(false), comms_was: Cell::new(false), comms_again: Cell::new(false), rebreak_at: Cell::new(-1.0), bat: Cell::new(""),
    kills: RefCell::new(Vec::new()), bodies_at: Cell::new(0.0),
});

pub(crate) fn rules() -> Rules { S.rules.get() }
pub(crate) fn current() -> u8 { S.current.get() }
pub(crate) fn seed() -> i32 { S.seed.get() }
/// Seconds of play since the round began, without meetings.
pub(crate) fn played() -> f32 { S.played.get() }
fn on() -> bool { S.rules.get().enabled }
/// TreatSettings.CanEdit: the host, and whoever is in Freeplay or nowhere yet.
pub(crate) fn can_edit() -> bool { now::client().is_none() || now::free_play() || now::am_host() }
/// TrickOrTreat.InMeeting
pub(crate) fn in_meeting() -> bool { now::meeting() || now::exile() }

fn from_config() -> Rules { Rules { enabled: SAVED_OMENS.get(), pot: pot_of(&SAVED_OFF.get()), spooks: SAVED_SPOOKS.get() } }
/// The menu has been clicked: save and tell.
pub(crate) fn change(f: impl FnOnce(&mut Rules)) {
    if !can_edit() { return; }
    let mut r = S.rules.get();
    f(&mut r);
    if r.pot & ALL == 0 { r.pot = ALL; }
    S.rules.set(r);
    SAVED_OMENS.set(r.enabled);
    SAVED_SPOOKS.set(r.spooks);
    SAVED_OFF.set(off_of(r.pot));
    broadcast();
}
fn broadcast() {
    if !now::am_host() { return; }
    let r = S.rules.get();
    OMENS.send(SUB_RULES, |w| { w.Write(r.enabled); w.Write_Byte(r.pot); w.Write(r.spooks); });
}

pub(crate) fn start() {
    let r = from_config();
    S.rules.set(r);
    SEASON.info(format!("[Halloween/Omens] rules from the config: {r}"));
    OMENS.on(SUB_RULES, |_, r, from| {
        let got = Rules { enabled: r.ReadBoolean(), pot: r.ReadByte(), spooks: r.ReadBoolean() };
        if !common::net::require_host(from, "Omens.Rules") || got == S.rules.get() { return; }
        S.rules.set(got);
        SEASON.info(format!("[Halloween/Omens] rules from the host: {got}"));
        menu::refresh_if_open();
    });
    OMENS.on(SUB_OMEN, |_, r, from| {
        let (o, seed) = (r.ReadByte(), r.ReadInt32());
        if common::net::require_host(from, "Omens.Omen") { apply(o, seed) }
    });
    OMENS.on(SUB_SPOOKS, |_, r, from| {
        let seed = r.ReadInt32();
        let list: Vec<_> = (0..r.ReadByte()).map(|_| {
            let (x, y) = (r.ReadInt16() as f32 / 100.0, r.ReadInt16() as f32 / 100.0);
            spooks::Spot { at: v2(x, y), kind: r.ReadByte(), param: r.ReadByte() }
        }).collect();
        if common::net::require_host(from, "Omens.Spooks") { spooks::apply_plan(seed, list) }
    });
    OMENS.on(SUB_MIDNIGHT, |_, _, from| { if common::net::require_host(from, "Omens.Midnight") { spooks::queue_midnight() } });
    // C#: a postfix on AnyUCRoleEnabled; here the mod says that its features need everybody
    uc::needs(|| { let r = S.rules.get(); r.enabled || r.spooks });
}
pub(crate) fn send_spooks(seed: i32, list: &[spooks::Spot]) {
    OMENS.send(SUB_SPOOKS, |w| {
        w.Write_Int32(seed);
        w.Write_Byte(list.len() as u8);
        for s in list {
            w.Write_UInt16((s.at.x * 100.0).round_ties_even() as i16 as u16);
            w.Write_UInt16((s.at.y * 100.0).round_ties_even() as i16 as u16);
            w.Write_Byte(s.kind);
            w.Write_Byte(s.param);
        }
    });
}
pub(crate) fn send_midnight() { OMENS.send(SUB_MIDNIGHT, |_| ()); }

/// Host: the omen and the plan of the spooks, once per round.
pub(crate) fn ensure_drawn() {
    if S.drawn.get() || !now::am_host() || !season::place::in_round() { return; }
    S.drawn.set(true);
    if !now::free_play() && !SEASON.ready() { return; }
    if on() {
        let mut pot: Vec<u8> = (0..COUNT).filter(|i| S.rules.get().pot & (1 << i) != 0).collect();
        if !ports::treats_on() { pot.retain(|o| *o != HARVEST); }
        let o = uc::choose(&pot).unwrap_or(NONE);
        let seed = Random::Range_Int32_Int32(1, i32::MAX);
        OMENS.send(SUB_OMEN, |w| { w.Write_Byte(o); w.Write_Int32(seed); });
        apply(o, seed);
    }
    spooks::host_plan();
}
fn apply(o: u8, seed: i32) {
    S.current.set(o);
    S.seed.set(seed);
    S.card_shown.set(false);
    fx::on_omen();
    let name = NAMES.get(o as usize).copied().unwrap_or("none");
    SEASON.info(format!("[Halloween/Omens] omen of the round: {name} (seed {seed})"));
}
/// Omens.CandyFactor
pub(crate) fn candy_factor() -> f32 {
    ensure_drawn();
    if S.current.get() == HARVEST { 2.0 } else { 1.0 }
}

fn silent_night_start() { if S.current.get() == SILENT_NIGHT { S.silent_until.set(engine::time() + 60.0); } }
fn tick_silent_night() {
    if S.current.get() != SILENT_NIGHT { return; }
    if engine::time() - S.meeting_end.get() < 0.5 { S.silent_until.set(engine::time() + 60.0); }
    let left = S.silent_until.get() - engine::time();
    if left <= 0.0 { return; }
    if let Some(ship) = ShipStatus::Instance().live() { if ship.EmergencyCooldown() < left - 0.05 { ship.set_EmergencyCooldown(left); } }
}
fn tick_full_moon() {
    if S.current.get() != FULL_MOON { return; }
    if !uc::beast() { S.wolf_longer.set(false); return; }
    if S.wolf_longer.replace(true) { return; }
    if uc::beast_longer(0.5) { SEASON.info("[Halloween/Omens] Full Moon: the Werewolf stays transformed longer"); }
}
pub(crate) fn comms_down() -> bool {
    sabotage::system::<HudOverrideSystemType>(SystemTypes::Comms).map(|s| s.IsActive())
        .or_else(|| sabotage::system::<HqHudSystemType>(SystemTypes::Comms).map(|s| s.IsActive())).unwrap_or(false)
}
/// Bat Night: host, once a fixed Comms sabotage breaks again.
fn tick_bat_night() {
    if S.current.get() != BAT_NIGHT || !now::am_host() { return; }
    let active = comms_down();
    if S.comms_was.get() && !active {
        if !S.comms_again.get() {
            S.rebreak_at.set(engine::time() + 1.5);
            S.bat.set("fixed once");
        } else {
            S.comms_again.set(false);
            S.bat.set("fixed twice");
        }
    }
    S.comms_was.set(active);
    if S.rebreak_at.get() <= 0.0 || engine::time() < S.rebreak_at.get() { return; }
    S.rebreak_at.set(-1.0);
    if active { return; }
    let Some(ship) = ShipStatus::Instance().live() else { return };
    if let Some(s) = sabotage::system::<SabotageSystemType>(SystemTypes::Sabotage) { s.set_Timer(0.0); }
    ship.RpcUpdateSystem(SystemTypes::Sabotage, SystemTypes::Comms.0 as u8);
    S.comms_again.set(true);
    S.bat.set("broken again");
    SEASON.info("[Halloween/Omens] Bat Night: Comms broke once more.");
}

pub(crate) const RAVEN_DELAY: f32 = 20.0;
fn tick_ravens() {
    if S.current.get() != RAVEN || S.kills.borrow().is_empty() { return fx::ravens(&[]); }
    let now_s = engine::time();
    if now_s >= S.bodies_at.get() {
        S.bodies_at.set(now_s + 0.5);
        if S.kills.borrow().iter().any(|k| !k.gone && now_s - k.when >= RAVEN_DELAY - 0.6) {
            let bodies = crate::bodies();
            for k in S.kills.borrow_mut().iter_mut() {
                if k.gone || now_s - k.when < RAVEN_DELAY - 0.6 { continue; }
                match bodies.iter().find(|b| b.0 == k.victim) { Some(b) => k.at = b.1, None => k.gone = true }
            }
        }
    }
    let due: Vec<(u8, Vector2, f32)> = S.kills.borrow().iter().filter(|k| !k.gone && now_s - k.when >= RAVEN_DELAY).map(|k| (k.victim, k.at, k.when)).collect();
    fx::ravens(&due);
}

pub(crate) fn reset_round() {
    S.current.set(NONE);
    S.seed.set(0);
    S.drawn.set(false);
    S.was_round.set(false);
    S.was_meeting.set(false);
    S.intro_done.set(false);
    S.round_seen.set(-1.0);
    S.played.set(0.0);
    S.card_shown.set(false);
    S.meeting_end.set(-100.0);
    S.kills.borrow_mut().clear();
    S.wolf_longer.set(false);
    S.comms_was.set(false);
    S.comms_again.set(false);
    S.rebreak_at.set(-1.0);
    S.silent_until.set(-1.0);
    fx::clear();
    spooks::reset();
}

fn tick_rules() {
    if !now::am_host() { return; }
    let t = engine::real_time();
    if S.send_at.get() > 0.0 && t >= S.send_at.get() { S.send_at.set(-1.0); broadcast(); }
    if now::lobby() && t >= S.resend_at.get() { S.resend_at.set(t + 20.0); broadcast(); }
}
every_frame! { TICK; while { now::client().is_some() } { tick() } }
fn tick() {
    tick_rules();
    menu::tick();
    if !season::place::in_round() {
        if S.was_round.get() { reset_round(); }
        return;
    }
    if !S.was_round.replace(true) {
        S.round_seen.set(engine::time());
        if now::free_play() { S.intro_done.set(true); }
    }
    if !S.intro_done.get() && engine::time() - S.round_seen.get() > 15.0 { S.intro_done.set(true); }
    if now::am_host() && !S.drawn.get() && engine::time() - S.round_seen.get() > 1.5 { ensure_drawn(); }
    // nothing of ours runs in this round: the check is cheap
    let o = S.current.get();
    if o == NONE && !spooks::planned() { S.was_meeting.set(in_meeting()); return; }
    if in_meeting() {
        if !S.was_meeting.replace(true) {
            S.kills.borrow_mut().clear();
            fx::ravens(&[]);
        }
        fx::tick(true);
        spooks::tick(true);
        return;
    }
    if S.was_meeting.replace(false) {
        S.meeting_end.set(engine::time());
        if o != NONE { fx::show_card(o, 4.0); }
    }
    if !S.intro_done.get() { fx::tick(true); spooks::tick(true); return; }
    if !S.card_shown.get() && o != NONE {
        S.card_shown.set(true);
        fx::show_card(o, 6.5);
        silent_night_start();
    }
    S.played.set(S.played.get() + engine::delta_time());
    tick_silent_night();
    tick_full_moon();
    tick_bat_night();
    tick_ravens();
    fx::tick(false);
    spooks::tick(false);
}

patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    if now::am_host() {
        S.rules.set(from_config());
        S.send_at.set(engine::real_time() + 1.2);
    } else {
        S.rules.set(PLAIN);
    }
    menu::close();
    reset_round();
} }
patch! { ARRIVED = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, data: ClientData); postfix { if now::am_host() { S.send_at.set(engine::real_time() + 2.2); } } }
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); postfix { broadcast() } }
patch! { KILLED = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, flags: MurderResultFlags); while { S.current.get() == RAVEN } postfix {
    if now::data(target).is_some_and(|d| d.IsDead()) {
        S.kills.borrow_mut().push(Kill { victim: target.PlayerId(), at: target.GetTruePosition(), when: engine::time(), gone: false });
    }
} }
patch! { VISION = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (result: f32); while { matches!(S.current.get(), NEW_MOON | FULL_MOON | THUNDERSTORM) } postfix @LAST {
    let Some(p) = player.live() else { return };
    if p.IsDead() { return; }
    match S.current.get() {
        NEW_MOON => result *= 0.8,
        FULL_MOON => result *= 1.15,
        _ => {
            let b = fx::lightning_boost();
            if b > 0.0 { result = art::lerp(result, result.max(fx::full_sight()), b); }
        }
    }
} }
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { S.intro_done.set(true) } }

il2::on_test! {
    // homen: state | homen <0..6> as drawn by the host | homen rules <0|1> <pot> <spooks 0|1>
    "homen" => |a| {
        match a.first() {
            Some(x) if *x == "rules" => {
                let n = |i: usize| a.get(i).and_then(|x| x.parse::<u8>().ok()).unwrap_or(0);
                change(|r| { r.enabled = n(1) == 1; r.pot = n(2); r.spooks = n(3) == 1; });
            }
            Some(x) => if let Ok(o) = x.parse::<u8>() {
                apply(o, if S.seed.get() != 0 { S.seed.get() } else { 12345 });
                S.card_shown.set(true);
                fx::show_card(o, 6.5);
                silent_night_start();
            },
            None => {}
        }
        let emergency = ShipStatus::Instance().live().map_or(-1.0, |s| s.EmergencyCooldown());
        let light = match (ShipStatus::Instance().live(), now::my_data()) { (Some(s), Some(d)) => s.CalculateLightRadius(d), _ => -1.0 };
        format!("rules [{}] omen {} seed {} drawn {} kills {} emergency {emergency:.1} light {light:.2} bat '{}' card '{}'",
            S.rules.get(), S.current.get(), S.seed.get(), S.drawn.get(), S.kills.borrow().len(), S.bat.get(), fx::card_state())
    };
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pot() {
        assert_eq!(pot_of(""), ALL);
        assert_eq!(pot_of("Raven, Harvest"), ALL & !1 & !(1 << HARVEST));
        assert_eq!(pot_of("Raven,NewMoon,FullMoon,BatNight,Harvest,SilentNight,Thunderstorm"), ALL);
        assert_eq!(off_of(ALL), "");
        assert_eq!(off_of(1 << FULL_MOON), "Raven,NewMoon,BatNight,Harvest,SilentNight,Thunderstorm");
    }
}
