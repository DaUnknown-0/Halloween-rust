//! Titles of the evening (option 2120). The first death, the last crewmate and the haunted mirrors are counted here, the candies by `hw-candy`:
//! `titles::candy_eaten(player, midnight)`.
use crate::prelude::*;
use season::titles::{self, Title};

macro_rules! title { ($id:literal, $order:literal, $en:literal, $de:literal, |$n:ident| $e:expr, $d:expr) => { &Title { id: $id, order: $order, name: || say($de, $en).into(), value: |$n| if de() { $d } else { $e } } }; }
static ALL: [&Title; 5] = [
    title!("hw.solesurvivor", 100, "Sole Survivor", "Sole Survivor", |n| format!("last crewmate standing {n}x"), format!("{n}x als letzte Crew übrig")),
    title!("hw.candy", 101, "Candy Glutton", "Naschkatze", |n| format!("{n} {} eaten", if n == 1 { "candy" } else { "candies" }), format!("{n} Süßigkeiten gegessen")),
    title!("hw.midnight", 102, "Midnight Snack", "Midnight Snack", |n| format!("caught by the Midnight Bonbon {n}x"), format!("{n}x vom Midnight Bonbon erwischt")),
    title!("hw.haunted", 103, "Most Haunted", "Most Haunted", |n| format!("died first {n}x"), format!("{n}x als Erste(r) gestorben")),
    title!("hw.mirror", 104, "Mirror Gazer", "Mirror Gazer", |n| format!("seen in the haunted mirrors {n}x"), format!("{n}x im Spukspiegel gesehen")),
];
pub(crate) fn start() { titles::add(&SEASON, &ALL) }

/// Counts for one player, if the host counts at all.
pub fn count(id: &str, player: u8) { if options::titles::ON.bool() && SEASON.host_has() { titles::count(id, player, 1); } }
pub fn candy_eaten(player: u8, midnight: bool) {
    count("hw.candy", player);
    if midnight { count("hw.midnight", player); }
}

struct Round { ship: Cell<usize>, dead: RefCell<Vec<u8>>, first: Cell<bool>, seen: RefCell<Vec<((usize, u8), f32)>> }
static R: MainCell<Round> = MainCell::new(Round { ship: Cell::new(0), dead: RefCell::new(Vec::new()), first: Cell::new(false), seen: RefCell::new(Vec::new()) });
fn dead(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| d.IsDead()) }
every_frame! { TICK @4; when { season::any() } {
    if !options::titles::ON.created() { return; }
    if !season::place::in_round() { R.ship.set(0); return; }
    let ship = ShipStatus::Instance().0 as usize;
    if R.ship.replace(ship) != ship {
        *R.dead.borrow_mut() = now::players().into_iter().filter(|p| dead(*p)).map(|p| p.PlayerId()).collect();
        R.seen.borrow_mut().clear();
        R.first.set(false);
    }
    if now::free_play() { return; }
    for p in now::players() {
        let id = p.PlayerId();
        if !dead(p) || now::data(p).is_none_or(|d| d.Disconnected()) || R.dead.borrow().contains(&id) { continue; }
        R.dead.borrow_mut().push(id);
        if R.first.replace(true) { continue; }
        count("hw.haunted", id);
        SEASON.info(format!("[Halloween/Titles] first death of the round: {}", people_name(p)));
    }
    mirrors();
} }
fn people_name(p: PlayerControl) -> String { common::people::name(p) }
const REACH: f32 = 2.6;
/// In front of a mirror, not beside or behind it.
fn before(at: Vector2, foot: Vector2) -> bool { (at - (foot + v2(0.0, -0.55))).magnitude() < REACH && at.y < foot.y + 0.2 }
fn mirrors() {
    let l = if options::mirrors::ON.bool() && !now::meeting_or_exile() { ports::mirrors() } else { Vec::new() };
    if l.is_empty() { R.seen.borrow_mut().clear(); return; }
    let t = engine::time();
    for p in now::players() {
        if !common::net::alive(p) || p.inVent() { continue; }
        let (at, id) = (p.GetTruePosition(), p.PlayerId());
        for (i, foot) in l.iter().enumerate() {
            if !before(at, *foot) { continue; }
            let mut seen = R.seen.borrow_mut();
            let old = seen.iter_mut().find(|s| s.0 == (i, id));
            let new = old.as_ref().is_none_or(|s| t - s.1 > 4.0);
            match old { Some(s) => s.1 = t, None => seen.push(((i, id), t)) }
            drop(seen);
            if new { count("hw.mirror", id); }
        }
    }
}
// First: afterwards the others have cleared the roles
patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); when { season::any() } prefix @FIRST { if !now::free_play() { SEASON.step("Titles", last_one); } Run } }
fn last_one() {
    if !season::place::in_round() { return; }
    let crew: Vec<_> = now::players().into_iter().filter(|p| common::net::alive(*p) && !season::place::impostor(*p)
        && !guard(|| tor::RoleInfo::getRoleInfoForPlayer(*p, false).to_vec().iter().any(|r| !r.is_null() && r.isNeutral())).unwrap_or(false)).collect();
    if let [one] = crew[..] {
        count("hw.solesurvivor", one.PlayerId());
        SEASON.info(format!("[Halloween/Titles] last crewmate standing: {}", people_name(one)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_front_of_a_mirror() {
        let foot = v2(3.0, 1.0);
        assert!(before(v2(3.0, 0.0), foot) && before(v2(5.0, 0.0), foot) && !before(v2(3.0, 1.3), foot) && !before(v2(3.0, -2.2), foot));
    }
    #[test]
    fn lines_of_the_titles() {
        season::force_language(Some(false));
        assert_eq!(((ALL[1].name)(), (ALL[1].value)(1), (ALL[1].value)(3)), ("Candy Glutton".into(), "1 candy eaten".into(), "3 candies eaten".into()));
        season::force_language(Some(true));
        assert_eq!(((ALL[1].name)(), (ALL[3].value)(2)), ("Naschkatze".into(), "2x als Erste(r) gestorben".into()));
        season::force_language(None);
    }
}
