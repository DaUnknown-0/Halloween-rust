//! Haunted tasks (C# `HwHauntedTasks`): now and then a wire jumps out again, or a task slams shut.
use crate::shared::*;
use hw_base::options::tasks::HAUNTED;
use season::{hud, place};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Plan { None, Wire, Slam }
struct State { seen: Cell<usize>, plan: Cell<Plan>, at: Cell<f32>, wire: Cell<i32>, forced: Cell<bool>, count: Cell<u32>, giggle: Held<AudioClip> }
static S: MainCell<State> = MainCell::new(State { seen: Cell::new(0), plan: Cell::new(Plan::None), at: Cell::new(0.0), wire: Cell::new(-1), forced: Cell::new(false), count: Cell::new(0), giggle: Held::new(AudioClip::NULL) });

fn probability() -> f32 { if S.forced.get() { 1.0 } else { HAUNTED.sel() as f32 * 0.1 } }
/// Only a task of one's own round, never a sabotage.
fn haunts(game: Minigame) -> bool {
    if !place::in_round() || crate::omens::in_meeting() || !now::me().is_some_and(common::net::alive) { return false; }
    let Some(task) = game.MyNormTask().live() else { return false };
    !task.IsComplete() && !PlayerTask::TaskIsEmergency(task)
}
fn giggle() -> AudioClip {
    S.giggle.get().live().unwrap_or_else(|| {
        let mut phase = 0.0f64;
        let c = hud::make_clip("hw_haunted_giggle", 0.9, |t, len| {
            let pulse = (t * 4.6) % 1.0;
            let env = (pulse / 0.08).clamp(0.0, 1.0) * ((0.55 - pulse) / 0.3).clamp(0.0, 1.0) * ((len - t) / 0.2).clamp(0.0, 1.0);
            let f = 760.0 - t * 260.0 + 18.0 * (t * 40.0).sin();
            phase += 2.0 * std::f64::consts::PI * f as f64 / 44100.0;
            0.35 * env * (phase.sin() + 0.3 * (phase * 2.01).sin()) as f32
        });
        S.giggle.set(c);
        c
    })
}
fn spook() {
    S.count.set(S.count.get() + 1);
    hud::play(giggle(), 0.6, 0.0);
    hud::hint(say("Die Aufgabe spukt!", "The task is haunted!"));
}
every_frame! { TICK; while { HAUNTED.sel() > 0 || S.forced.get() } { tick() } }
fn tick() {
    let Some(game) = Minigame::Instance().live() else { S.seen.set(0); S.plan.set(Plan::None); return };
    if game.ptr() as usize != S.seen.get() {
        S.seen.set(game.ptr() as usize);
        S.plan.set(Plan::None);
        S.wire.set(-1);
        if !haunts(game) || Random::value() >= probability() { return; }
        if game.is::<WireMinigame>() { S.plan.set(Plan::Wire); } else {
            S.plan.set(Plan::Slam);
            S.at.set(engine::time() + 1.5 + Random::value() * 2.5);
        }
        SEASON.info(format!("[Halloween/HauntedTasks] {} is haunted ({:?}).", game.class_name(), S.plan.get()));
        return;
    }
    if game.amClosing() != Minigame_CloseState::None { S.plan.set(Plan::None); return; }
    match S.plan.get() {
        Plan::Wire => tick_wire(game),
        Plan::Slam if engine::time() >= S.at.get() => {
            S.plan.set(Plan::None);
            spook();
            game.Close();
            SEASON.info("[Halloween/HauntedTasks] the task slammed shut.");
        }
        _ => {}
    }
}
/// The first wire that is right jumps out again, once, while others are still to do.
fn tick_wire(game: Minigame) {
    if !game.is::<WireMinigame>() { S.plan.set(Plan::None); return; }
    let wires: WireMinigame = game.cast();
    let (actual, expected) = (wires.ActualWires(), wires.ExpectedWires());
    let n = actual.len().min(expected.len());
    let right: Vec<usize> = (0..n).filter(|i| actual.get(*i) == expected.get(*i)).collect();
    if S.wire.get() < 0 {
        let Some(first) = right.first() else { return };
        if right.len() >= n { S.plan.set(Plan::None); return; }
        S.wire.set(*first as i32);
        S.at.set(engine::time() + 0.45);
        return;
    }
    if engine::time() < S.at.get() { return; }
    S.plan.set(Plan::None);
    let i = S.wire.get() as usize;
    if right.len() >= n || i >= n || !right.contains(&i) { return; }
    actual.put(i, -1);
    let _ = guard(|| { let w = wires.LeftNodes().get(i); w.ResetLine(w.BaseWorldPos().xy0(), true); });
    let _ = guard(|| wires.UpdateLights());
    spook();
    SEASON.info(format!("[Halloween/HauntedTasks] wire {i} jumped out."));
}

il2::on_test! {
    // hhaunt: state | hhaunt force <0|1> (every task is haunted) | hhaunt solve <i> (plugs wire i of the open task in)
    "hhaunt" => |a| {
        if a.first() == Some(&"force") { S.forced.set(a.get(1) != Some(&"0")); S.seen.set(0); }
        if a.first() == Some(&"solve") {
            let Some(w) = Minigame::Instance().live().filter(|g| g.is::<WireMinigame>()).map(|g| g.cast::<WireMinigame>()) else { return "no wire task".into() };
            let i: usize = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            if i >= w.ActualWires().len().min(w.ExpectedWires().len()) { return "no such wire".into(); }
            w.ActualWires().put(i, w.ExpectedWires().get(i));
        }
        format!("chance {:.1} plan {:?} haunted {} game {}", probability(), S.plan.get(), S.count.get(), Minigame::Instance().live().map_or(String::new(), |g| g.class_name()))
    };
}
