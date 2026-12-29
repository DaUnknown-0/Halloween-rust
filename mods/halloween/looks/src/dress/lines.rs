//! The line above an eject on the maps of the game. Everybody gets the same one: it comes from the number of the lobby, of the player and of the eject.
use super::on;
use hw_base::prelude::*;
use season::dice::Seeded;

type Pool = [[&'static str; 4]; 2];
const CANDY: Pool = [
    ["{0} landet in der Süßigkeitenschüssel.", "{0} wird mit Haut und Haar vernascht.", "Für {0} ist Schluss mit Süßem.", "{0} schmeckt nach Karamell."],
    ["{0} lands in the candy bowl.", "{0} gets gobbled up whole.", "No more sweets for {0}.", "{0} tastes like caramel."],
];
const NIGHT: Pool = [
    ["{0} verschwindet in der Nacht.", "Die Geister holen {0}.", "{0} spukt ab jetzt woanders.", "Der Nebel verschluckt {0}."],
    ["{0} vanishes into the night.", "The ghosts take {0}.", "{0} haunts somewhere else now.", "The fog swallows {0}."],
];
fn of_map(kind: &str) -> [&'static str; 2] {
    match kind {
        "skeld" => ["{0} treibt hinaus in die Sternennacht.", "{0} drifts off into the starry night."],
        "mira" => ["{0} fällt durch die Wolken in die Nacht.", "{0} falls through the clouds into the night."],
        "polus" => ["{0} versinkt im Hexenkessel.", "{0} sinks into the witch's cauldron."],
        "airship" => ["{0} stürzt in die mondlose Tiefe.", "{0} plunges into the moonless deep."],
        _ => ["{0} verschwindet im Spukwald.", "{0} disappears into the haunted woods."],
    }
}
fn pick(kind: &str, candy: bool, seed: i32, german: bool) -> &'static str {
    let (mut dice, l) = (Seeded::new(seed), !german as usize);
    if candy { return CANDY[l][dice.below(4)]; }
    // one more for the map itself
    match dice.below(5) { 4 => of_map(kind)[l], i => NIGHT[l][i] }
}

#[derive(Default)]
struct State { seen: usize, led: usize, before: Option<String>, count: i32 }
static S: MainCell<RefCell<State>> = MainCell::new(RefCell::new(State { seen: 0, led: 0, before: None, count: 0 }));
pub fn reset() { *S.borrow_mut() = State::default(); }

every_frame! { SEEN @2; while { now::exile() || S.borrow().seen != 0 } {
    let Some(ec) = ExileController::Instance().live() else { S.borrow_mut().seen = 0; return };
    let at = ec.ptr() as usize;
    if core::mem::replace(&mut S.borrow_mut().seen, at) == at || !on() { return; }
    rewrite(ec, ports::candy_eject_plays());
} }
/// The bowl of candy takes over this eject: a line about sweets instead of the one that stands there.
pub fn candy_lead(ec: ExileController) {
    let Some(ec) = ec.live() else { return };
    let at = ec.ptr() as usize;
    let before = { let mut s = S.borrow_mut(); s.seen = at; if s.led == at && s.before.is_some() { s.count -= 1; s.before.take() } else { None } };
    if let Some(b) = before { ec.set_completeString(&b[..]); }
    rewrite(ec, true);
}
fn rewrite(ec: ExileController, candy: bool) {
    let Some((d, info)) = ec.initData().some().and_then(|d| Some((d, d.networkedPlayer().live()?))) else { return };
    if common::maps::atlas().is_some() || season::uc::void_scene() { return; }
    let Some(kind) = season::place::eject_kind(ec) else { return };
    let named = |s: Str| (!s.is_null()).then(|| s.to_string()).filter(|s| !s.is_empty());
    let name = d.outfit().some().and_then(|o| named(o.PlayerName())).or_else(|| named(info.PlayerName())).unwrap_or_default();
    let count = { let mut s = S.borrow_mut(); s.count += 1; s.count - 1 };
    let game = now::client().map_or(0, |c| c.GameId());
    let seed = game.wrapping_mul(31).wrapping_add(info.PlayerId() as i32 * 977).wrapping_add(count.wrapping_mul(7919));
    let lead = pick(kind, candy, seed, de()).replace("{0}", &name);
    let before = named(ec.completeString()).unwrap_or_default();
    let after = if d.confirmImpostor() && !before.is_empty() { format!("{lead} {before}") } else { lead };
    { let mut s = S.borrow_mut(); s.led = ec.ptr() as usize; s.before = Some(before); }
    ec.set_completeString(&after[..]);
    SEASON.info(format!("[Halloween/Look] exile line ({kind}{}, confirm {}): \"{after}\"", if candy { ", candy bowl" } else { "" }, d.confirmImpostor()));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_are_whole() {
        for kind in ["skeld", "mira", "polus", "airship", "fungle"] { for seed in 0..40 { for de in [true, false] { for candy in [true, false] {
            assert!(pick(kind, candy, seed, de).contains("{0}"));
        } } } }
        // the same place in both languages
        for seed in 0..40 { let i = |g: bool| NIGHT[!g as usize].iter().position(|l| *l == pick("mira", false, seed, g)); assert_eq!(i(true), i(false)); }
    }
}
