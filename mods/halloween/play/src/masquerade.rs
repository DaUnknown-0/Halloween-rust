//! The Masquerade Ball (C# `Masquerade`): everybody wears a costume from a draw and the names are hidden. Local only: the draw is the same on every client.
use crate::shared::*;
use hw_base::options::masquerade as o;
use hw_base::ports;
use season::dice::Seeded;
use season::uc;
use std::collections::BTreeMap;
use tor::{Camouflager, Helpers, Morphling};

const BLACK: i32 = 6;
const POOL: [&str; 8] = [
    "Halloween Freddy", "Halloween Jason", "Halloween Ghostface", "Halloween Thing",
    "Halloween Predator", "Halloween Sadako", "Halloween Spider", "Halloween BVB Fan",
];

/// `phase`: the draw changes after every meeting. `assigned`: the costume of every player in this part.
struct State { intro_done: Cell<bool>, masked: Cell<bool>, was_meeting: Cell<bool>, phase: Cell<i32>, next_check: Cell<f32>, assigned: RefCell<BTreeMap<u8, String>> }
static S: MainCell<State> = MainCell::new(State {
    intro_done: Cell::new(false), masked: Cell::new(false), was_meeting: Cell::new(false), phase: Cell::new(0), next_check: Cell::new(0.0), assigned: RefCell::new(BTreeMap::new()),
});

/// Everybody wears a costume right now.
pub(crate) fn runs() -> bool { S.masked.get() && season::place::in_round() }

fn tor_look(p: PlayerControl) -> bool {
    Camouflager::camouflageTimer() > 0.0 || now::mushroom_mixup()
        || Morphling::morphTimer() > 0.0 && Morphling::morphling().same(p)
        || crate::xeno::transformed(p.PlayerId())
        || uc::dressed(p)
}
fn worn(p: PlayerControl, hat: &str) -> bool {
    p.cosmetics().live().and_then(|c| c.hat().live()).and_then(|h| h.Hat().live()).is_some_and(|d| d.ProdId().is(hat))
}
fn hat_for(player: u8) -> String {
    let game = now::client().map_or(0, |c| c.GameId());
    let seed = game.wrapping_mul(7919).wrapping_add(S.phase.get().wrapping_mul(104729)).wrapping_add(player as i32 * 1009).wrapping_add(17);
    uc::hat_id(POOL[Seeded::new(seed).below(POOL.len())])
}
fn assigned(player: u8) -> String {
    if let Some(h) = S.assigned.borrow().get(&player) { return h.clone(); }
    let h = hat_for(player);
    S.assigned.borrow_mut().insert(player, h.clone());
    h
}
fn assign() {
    for p in now::players() {
        if now::data(p).is_some() { assigned(p.PlayerId()); }
    }
    SEASON.info(format!("[Halloween/Masquerade] part {}: {} player(s) dressed up", S.phase.get(), S.assigned.borrow().len()));
}
fn apply() {
    let same = o::SAME_COLOR.bool();
    for p in now::players() {
        let Some(d) = now::data(p) else { continue };
        if d.IsDead() || d.Disconnected() { continue; }
        let hat = assigned(p.PlayerId());
        if tor_look(p) || S.masked.get() && worn(p, &hat) { continue; }
        let color = if same { BLACK } else { d.DefaultOutfit().ColorId() };
        Helpers::setLook(p, "", color, hat.as_str(), "", "", "", true);
    }
    S.masked.set(true);
}
fn restore_all() {
    for p in now::players() {
        if now::data(p).is_none() || tor_look(p) { continue; }
        SEASON.step("Halloween/Masquerade restore", || Helpers::setDefaultLook(p, true));
    }
    S.masked.set(false);
}
fn reset() {
    S.masked.set(false);
    S.was_meeting.set(false);
    S.assigned.borrow_mut().clear();
}

every_frame! { TICK; while { S.masked.get() || S.intro_done.get() || !S.assigned.borrow().is_empty() } { tick() } }
fn tick() {
    if !ports::hats_ready() { return; }
    if !season::place::in_round() {
        if S.masked.get() || !S.assigned.borrow().is_empty() { reset(); }
        S.intro_done.set(false);
        S.phase.set(0);
        return;
    }
    if !o::ON.bool() || !S.intro_done.get() || crate::zombie::on() {
        if S.masked.get() { restore_all(); }
        return;
    }
    if now::meeting_or_exile() {
        if S.masked.get() { restore_all(); }
        S.was_meeting.set(true);
        return;
    }
    if S.was_meeting.replace(false) {
        S.phase.set(S.phase.get() + 1);
        S.assigned.borrow_mut().clear();
    }
    if S.assigned.borrow().is_empty() { assign(); }
    if engine::time() < S.next_check.get() { return; }
    S.next_check.set(engine::time() + 0.25);
    apply();
}

patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { S.intro_done.set(true); } }
// Names are hidden; impostors still see each other.
patch! { NAMES = HudManager::M_Update, (this: HudManager); while { S.masked.get() } postfix @LAST {
    let Some(me) = now::me() else { return };
    if now::data(me).is_none() { return; }
    let imp = season::place::impostor(me);
    for p in now::players() {
        if p.same(me) || now::data(p).is_none() || imp && season::place::impostor(p) { continue; }
        if let Some(t) = p.cosmetics().live().and_then(|c| c.nameText().live()) { if !t.text().is("") { t.set_text(""); } }
    }
} }

il2::on_test! {
    // masq [next]: state; next draws the following part
    "masq" => |a| {
        if a.first().is_some_and(|x| *x == "next") {
            S.phase.set(S.phase.get() + 1);
            S.assigned.borrow_mut().clear();
            S.next_check.set(0.0);
        }
        if a.first().is_some_and(|x| *x == "intro") { S.intro_done.set(true); }
        format!("on {} intro {} masked {} part {} assigned {:?}", o::ON.bool(), S.intro_done.get(), S.masked.get(), S.phase.get(), S.assigned.borrow())
    };
}
