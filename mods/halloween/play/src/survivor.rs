//! Sole Survivor (C# `SoleSurvivor`): instead of a parity win the last crewmates get a dark ship, an arrow and one way out.
use crate::rules;
use crate::shared::*;
use hw_base::options::survivor as o;
use hw_base::MODES;
use std::collections::BTreeSet;
use tor::{Helpers, RoleInfo, TasksHandler};

const PINK: Color = Color::rgb(1.0, 0.45, 0.70);
const BANNER: i32 = 19;
const START: u8 = 10;
const REACHED: u8 = 11;
const ESCAPED: u8 = 12;
const SHARE: [f32; 4] = [0.0, 0.5, 0.75, 1.0];
const ESCAPE: [f32; 5] = [30.0, 45.0, 60.0, 90.0, 120.0];
const FREEZE: [f32; 4] = [3.0, 5.0, 8.0, 10.0];
const NONE: u8 = u8::MAX;
const KILLERS: [&str; 8] = ["Jackal", "Sidekick", "Thief", "Arsonist", "Pelican", "Stalker", "Xenomorph", "Necromancer"];

/// `used`: once per round. `pending`: the parity is held back, the finale waits for a free screen. `clear`: since when the screen is free.
struct State {
    used: Cell<bool>, pending: Cell<bool>, active: Cell<bool>, ending: Cell<bool>, clear: Cell<f32>, survivors: RefCell<BTreeSet<u8>>, exit: Cell<Vector2>,
    freeze_until: Cell<f32>, end_at: Cell<f32>, next_host: Cell<f32>, next_reach: Cell<f32>, escaped: Cell<u8>, why: RefCell<String>,
    portal: (Held<GameObject>, Held<SpriteRenderer>), arrow: RefCell<Option<tor::Arrow>>, dark: Held<SpriteRenderer>, heading: Cell<Vector2>,
    snap: Cell<bool>, snap_escaped: Cell<u8>, snap_reason: Cell<i32>,
    /// Tests only: tasks do not count.
    any_tasks: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    used: Cell::new(false), pending: Cell::new(false), active: Cell::new(false), ending: Cell::new(false), clear: Cell::new(-1.0), survivors: RefCell::new(BTreeSet::new()), exit: Cell::new(Vector2::ZERO),
    freeze_until: Cell::new(0.0), end_at: Cell::new(0.0), next_host: Cell::new(0.0), next_reach: Cell::new(0.0), escaped: Cell::new(NONE), why: RefCell::new(String::new()),
    portal: (Held::new(GameObject::NULL), Held::new(SpriteRenderer::NULL)), arrow: RefCell::new(None), dark: Held::new(SpriteRenderer::NULL), heading: Cell::new(Vector2 { x: 1.0, y: 0.0 }),
    snap: Cell::new(false), snap_escaped: Cell::new(NONE), snap_reason: Cell::new(-1), any_tasks: Cell::new(false),
});

fn on() -> bool { o::ON.bool() }
/// SoleSurvivor.Active
pub(crate) fn runs() -> bool { S.active.get() && season::place::in_round() }
fn alive(p: PlayerControl) -> bool { common::net::alive(p) }
fn impostor(p: PlayerControl) -> bool { season::place::impostor(p) }
fn survives(id: u8) -> bool { S.survivors.borrow().contains(&id) }
fn local_survivor() -> bool { runs() && now::me().is_some_and(|m| alive(m) && survives(m.PlayerId())) }
fn frozen() -> bool { engine::time() < S.freeze_until.get() }
fn at<const N: usize>(l: &[f32; N], o: &Opt) -> f32 { l[(o.sel().max(0) as usize).min(N - 1)] }

pub(crate) fn start() {
    MODES.on(START, |_, r, from| {
        let (x, y, freeze, limit) = (r.ReadSingle(), r.ReadSingle(), r.ReadSingle(), r.ReadSingle());
        let n = r.ReadByte();
        let ids: Vec<u8> = (0..n).map(|_| r.ReadByte()).collect();
        if common::net::require_host(from, "SoleSurvivor.Start") { apply_start(Vector2 { x, y }, freeze, limit, &ids) }
    });
    MODES.on(REACHED, |_, r, from| { let id = r.ReadByte(); if now::am_host() && from.alive() && from.PlayerId() == id { host_reached(id) } });
    MODES.on(ESCAPED, |_, r, from| { let id = r.ReadByte(); if common::net::require_host(from, "SoleSurvivor.Escaped") { apply_escaped(id) } });
}

// ---- may the finale begin?

/// Done and total tasks, as The Other Roles counts them.
fn tasks(d: NetworkedPlayerInfo) -> (i32, i32) {
    let t = TasksHandler::taskInfo(d);
    if t.is_null() { return (0, 0); }
    (thunk!("get|System.Tuple{int,int}|Item1" => i32, &t => &Managed), thunk!("get|System.Tuple{int,int}|Item2" => i32, &t => &Managed))
}
fn roles(p: PlayerControl) -> Vec<RoleInfo> { guard(|| RoleInfo::getRoleInfoForPlayer(p, false).to_vec().into_iter().filter(|r| !r.is_null()).collect()).unwrap_or_default() }
fn conditions() -> Result<(Vec<PlayerControl>, String), String> {
    let all: Vec<_> = now::players().into_iter().filter(|p| now::data(*p).is_some()).collect();
    if !all.iter().any(|p| alive(*p) && impostor(*p)) { return Err("no impostor alive".into()); }
    let (mut found, mut done, mut total) = (Vec::new(), 0, 0);
    for p in &all {
        let (p, imp) = (*p, impostor(*p));
        let roles = roles(p);
        let neutral = roles.iter().any(|r| r.isNeutral());
        let killer = roles.iter().any(|r| KILLERS.iter().any(|k| r.name().is(k)))
            || common::collection::roles_of(p.PlayerId()).iter().any(|e| ["pelican", "stalker", "necromancer", "xenomorph"].contains(&e.key));
        if alive(p) {
            if imp { continue; }
            if killer { return Err(format!("killing neutral alive ({})", common::people::name(p))); }
            if !neutral { found.push(p); }
        } else if !imp && !neutral {
            if let Some((d, t)) = now::data(p).map(tasks) { done += d; total += t; }
        }
    }
    if found.is_empty() { return Err("no crewmate alive".into()); }
    let max = if o::SURVIVORS.sel() == 0 { 1 } else { 2 };
    if found.len() > max { return Err(format!("{} crewmates alive (max {max})", found.len())); }
    for p in &found {
        let (d, t) = now::data(*p).map(tasks).unwrap_or((0, 0));
        if d < t && !S.any_tasks.get() { return Err(format!("{} has {d}/{t} own tasks", common::people::name(*p))); }
    }
    let need = at(&SHARE, &o::DEAD_TASKS);
    if need > 0.0 && total > 0 && done < (total as f32 * need - 0.001).ceil() as i32 && !S.any_tasks.get() { return Err(format!("dead crew tasks {done}/{total} (need {:.0} %)", need * 100.0)); }
    let why = format!("ok: {} survivor(s), dead crew tasks {done}/{total}", found.len());
    Ok((found, why))
}
patch! { GUARD = GameManager::M_RpcEndGame, (this: GameManager, reason: GameOverReason, ad: bool); while { on() || S.active.get() || S.pending.get() } prefix @LOW {
    if il2::hook::skipped() || !now::am_host() || rules::allowed() || S.ending.get() || crate::zombie::runs() { return Run; }
    use GameOverReason as R;
    if S.pending.get() || S.active.get() {
        return if [R::ImpostorBySabotage, R::HumansByTask, R::ImpostorDisconnect, R::HumansDisconnect].contains(&reason) { Run } else { Skip };
    }
    if !on() || S.used.get() || !season::place::in_round() || reason != R::ImpostorByKill && reason != R::ImpostorByVote { return Run; }
    match conditions() {
        Err(why) => {
            if *S.why.borrow() != why { SEASON.info(format!("[HalloweenModes] Sole Survivor: no finale ({why}).")); *S.why.borrow_mut() = why; }
            Run
        }
        Ok((found, why)) => {
            S.used.set(true);
            S.pending.set(true);
            S.clear.set(-1.0);
            *S.survivors.borrow_mut() = found.iter().map(|p| p.PlayerId()).collect();
            SEASON.info(format!("[HalloweenModes] Sole Survivor: parity win ({}) held back - {why}.", reason.0));
            Skip
        }
    }
} }

// ---- the host

fn scene_clear() -> bool { !now::meeting_or_exile() && !Minigame::Instance().live().is_some_and(|m| m.is::<SpawnInMinigame>()) }
/// A vent far from everybody who has to reach it, one of the best quarter.
fn pick_exit(from: &[PlayerControl]) -> Vector2 {
    let Some(ship) = ShipStatus::Instance().live() else { return Vector2::ZERO };
    let mut spots: Vec<Vector2> = ship.AllVents().iter().filter(|v| v.alive()).map(|v| { let p = v.transform().position(); v2(p.x, p.y) }).collect();
    if spots.is_empty() { spots = vec![ship.MeetingSpawnCenter(), ship.InitialSpawnCenter()]; }
    let score = |s: Vector2| from.iter().map(|p| (p.GetTruePosition() - s).magnitude()).fold(f32::MAX, f32::min);
    spots.sort_by(|a, b| score(*b).total_cmp(&score(*a)));
    let top = (spots.len() / 4).max(1) as i32;
    spots[Random::Range_Int32_Int32(0, top) as usize]
}
fn host_tick() {
    if S.pending.get() {
        let living: Vec<PlayerControl> = S.survivors.borrow().iter().filter_map(|id| now::player(*id)).filter(|p| alive(*p)).collect();
        if living.is_empty() { S.pending.set(false); return finish(GameOverReason::ImpostorByKill); }
        if !scene_clear() { S.clear.set(-1.0); return; }
        if S.clear.get() < 0.0 { S.clear.set(engine::time()); return; }
        if engine::time() - S.clear.get() < 1.5 { return; }
        S.pending.set(false);
        if let Err(why) = conditions() { SEASON.info(format!("[HalloweenModes] Sole Survivor: finale dropped after the wait ({why}).")); S.used.set(true); return; }
        let limit = at(&ESCAPE, &o::ESCAPE_TIME);
        let ids: Vec<u8> = living.iter().map(|p| p.PlayerId()).collect();
        return send_start(pick_exit(&living), at(&FREEZE, &o::FREEZE), limit, &ids);
    }
    if !S.active.get() { return; }
    if !S.survivors.borrow().iter().any(|id| now::player(*id).is_some_and(alive)) { return finish(GameOverReason::ImpostorByKill); }
    if !now::players().into_iter().any(|p| alive(p) && impostor(p)) { return finish(GameOverReason::HumansByTask); }
    if engine::time() >= S.end_at.get() { finish(GameOverReason::ImpostorByKill); }
}
fn finish(reason: GameOverReason) {
    if S.ending.replace(true) { return; }
    rules::end_round(reason);
}
fn host_reached(id: u8) {
    if !S.active.get() || S.ending.get() { return; }
    let Some(p) = now::player(id).filter(|p| alive(*p) && survives(id)) else { return };
    let far = (p.GetTruePosition() - S.exit.get()).magnitude();
    if far > 2.0 { SEASON.warn(format!("[HalloweenModes] Sole Survivor: {} reported the exit from {far:.1} away - ignored.", common::people::name(p))); return; }
    MODES.send(ESCAPED, |w| w.Write_Byte(id));
    apply_escaped(id);
    finish(GameOverReason::HumansByTask);
}
fn send_start(at: Vector2, freeze: f32, limit: f32, ids: &[u8]) {
    MODES.send(START, |w| {
        w.Write_Single(at.x); w.Write_Single(at.y); w.Write_Single(freeze); w.Write_Single(limit);
        w.Write_Byte(ids.len() as u8);
        for id in ids { w.Write_Byte(*id); }
    });
    apply_start(at, freeze, limit, ids);
}
fn send_reached(id: u8) {
    if now::am_host() { return host_reached(id); }
    MODES.send(REACHED, |w| w.Write_Byte(id));
}

// ---- on every client

fn apply_start(exit: Vector2, freeze: f32, limit: f32, ids: &[u8]) {
    S.used.set(true);
    S.pending.set(false);
    S.active.set(true);
    S.exit.set(exit);
    *S.survivors.borrow_mut() = ids.iter().copied().collect();
    S.freeze_until.set(engine::time() + freeze.clamp(0.0, 20.0));
    S.end_at.set(engine::time() + limit.clamp(5.0, 300.0));
    SEASON.info(format!("[HalloweenModes] finale started: exit {:.1}/{:.1}, survivors {ids:?}, freeze {freeze:.0}s, limit {limit:.0}s", exit.x, exit.y));
    SEASON.step("HalloweenModes/portal", || portal(exit));
    let (Some(me), Some(d)) = (now::me(), now::my_data()) else { return };
    if !season::calm::on() { SEASON.step("HalloweenModes/flash", || Helpers::showFlash(PINK, 1.2, "")); }
    if survives(me.PlayerId()) {
        rules::chat(say("SOLE SURVIVOR: Das Licht ist aus. Folge dem Pfeil zum Ausgang und entkomme!", "SOLE SURVIVOR: the lights are out. Follow the arrow to the exit and get out!"));
    } else if impostor(me) && !d.IsDead() {
        rules::chat(say("SOLE SURVIVOR: Die Letzten fliehen zum Ausgang. Gleich kannst du dich bewegen. Lass niemanden entkommen!", "SOLE SURVIVOR: the last ones run for the exit. You can move in a moment. Let nobody escape!"));
        if me.killTimer() < freeze + 1.0 { me.SetKillTimer(freeze + 1.0); }
        if me.inVent() { if let Some(v) = Vent::currentVent().live() { me.MyPhysics().RpcExitVent(v.Id()); } }
    } else {
        rules::chat(say("SOLE SURVIVOR: das Finale läuft. Geister-Aufgaben sind gesperrt.", "SOLE SURVIVOR: the finale is on. Ghost tasks are locked."));
        if d.IsDead() { if let Some(m) = Minigame::Instance().live() { SEASON.step("HalloweenModes/minigame", || m.Close()); } }
    }
}
fn escaped_line(name: &str) -> String { if de() { format!("{name} ist entkommen!") } else { format!("{name} escaped!") } }
fn apply_escaped(id: u8) {
    S.escaped.set(id);
    let name = now::player(id).map(common::people::name);
    SEASON.info(format!("[HalloweenModes] finale: {} reached the exit", name.clone().unwrap_or(id.to_string())));
    rules::chat(&escaped_line(name.as_deref().unwrap_or("?")));
}
fn portal(at: Vector2) {
    if let Some(g) = S.portal.0.get().live() { UObject::Destroy(g); }
    let go = GameObject::named("SoleSurvivorExit");
    go.set_layer(11);
    go.transform().set_position(v3(at.x, at.y, at.y / 1000.0 - 0.05));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(crate::art::portal(0));
    let glow = GameObject::named("Glow");
    glow.set_layer(11);
    glow.transform().SetParent_Transform_Boolean(go.transform(), false);
    glow.transform().set_localPosition(v3(0.0, 0.0, 0.01));
    glow.transform().set_localScale(v3(2.2, 2.2, 1.0));
    let g = glow.add::<SpriteRenderer>();
    g.set_sprite(season::hud::glow());
    g.set_color(PINK.alpha(0.35));
    S.portal.0.set(go);
    S.portal.1.set(r);
}
fn visuals() {
    let Some(me) = now::me() else { return };
    let (go, r) = (&S.portal.0, &S.portal.1);
    if let (Some(go), Some(r)) = (go.get().live(), r.get().live()) {
        let t = engine::time();
        r.set_sprite(crate::art::portal((t * 10.0).floor() as usize % 8));
        let s = 1.0 + 0.05 * (t * 3.0).sin();
        go.transform().set_localScale(v3(s, s, 1.0));
    }
    let survivor = local_survivor() && !now::meeting_or_exile();
    if survivor {
        let there = S.arrow.borrow().clone().filter(|a| a.arrow().alive());
        let arrow = there.unwrap_or_else(|| {
            let a = tor::Arrow::new(Color::WHITE);
            if let Some(i) = a.image().live() { i.set_sprite(crate::art::arrow()); }
            *S.arrow.borrow_mut() = Some(a.clone());
            a
        });
        arrow.arrow().SetActive(true);
        let exit = S.exit.get();
        arrow.Update_Vector3_Nullable(v3(exit.x, exit.y, 0.0), &Managed::NULL);
    } else if let Some(a) = S.arrow.borrow().as_ref().filter(|a| a.arrow().alive()) { a.arrow().SetActive(false); }
    if !survivor {
        if let Some(d) = S.dark.get().live() { d.gameObject().SetActive(false); }
        return;
    }
    let dark = match S.dark.get().live() {
        Some(d) => d,
        None => {
            let go = GameObject::named("SoleSurvivorDark");
            go.set_layer(me.gameObject().layer());
            let d = go.add::<SpriteRenderer>();
            d.set_sprite(crate::art::flashlight());
            S.dark.set(d);
            d
        }
    };
    dark.gameObject().SetActive(true);
    // the beam follows where he walks
    if let Some(body) = me.MyPhysics().live().and_then(|p| p.body().live()) {
        let v = body.velocity();
        if v.x * v.x + v.y * v.y > 0.02 {
            let (to, old) = (v * (1.0 / v.magnitude()), S.heading.get());
            let mixed = old * 0.8 + to * 0.2;
            let length = mixed.magnitude();
            if length > 0.0001 { S.heading.set(mixed * (1.0 / length)); }
        }
    }
    let (at, heading) = (me.transform().position(), S.heading.get());
    dark.transform().set_position(v3(at.x, at.y, -1.0));
    dark.transform().set_rotation(Quaternion::euler_z(heading.y.atan2(heading.x).to_degrees()));
}

fn leftovers() -> bool { S.active.get() || S.pending.get() || S.used.get() || S.portal.0.get().live().is_some() }
patch! { TICK = HudManager::M_Update, (this: HudManager); while { on() || leftovers() } postfix @LAST { tick(this); } }
fn tick(hud: HudManager) {
    if !season::place::in_round() {
        if leftovers() && !rules::ending() { reset(); }
        return;
    }
    if runs() {
        visuals();
        let Some(me) = now::me() else { return };
        let clock = rules::clock(S.end_at.get() - engine::time());
        let line = if local_survivor() {
            if de() { format!("SOLE SURVIVOR  {clock}   Finde den Ausgang!") } else { format!("SOLE SURVIVOR  {clock}   Find the exit!") }
        } else if alive(me) && impostor(me) {
            if frozen() {
                let wait = rules::clock(S.freeze_until.get() - engine::time());
                if de() { format!("SOLE SURVIVOR  {clock}   Eingefroren: {wait}") } else { format!("SOLE SURVIVOR  {clock}   Frozen: {wait}") }
            } else if de() { format!("SOLE SURVIVOR  {clock}   Lass sie nicht entkommen!") } else { format!("SOLE SURVIVOR  {clock}   Do not let them escape!") }
        } else { format!("SOLE SURVIVOR  {clock}") };
        rules::hud_line(&line);
        if let Some(s) = hud.SabotageButton().live() { if engine::active_self(s.gameObject()) { let b: ActionButton = s.up(); b.ToggleVisible(false); } }
        if local_survivor() && !me.inVent() && (me.GetTruePosition() - S.exit.get()).magnitude() <= 1.0 && engine::time() >= S.next_reach.get() {
            S.next_reach.set(engine::time() + 1.0);
            send_reached(me.PlayerId());
        }
    }
    if engine::real_time() < S.next_host.get() { return; }
    S.next_host.set(engine::real_time() + 0.25);
    if now::am_host() && (S.pending.get() || S.active.get()) { host_tick(); }
}
// the killer waits, the survivor runs
patch! { MOVE = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { runs() } postfix {
    if !now::mine(this) { return; }
    let (Some(p), Some(body)) = (this.myPlayer().live(), this.body().live()) else { return };
    if !alive(p) { return; }
    if impostor(p) && frozen() { body.set_velocity(Vector2::ZERO); }
    else if survives(p.PlayerId()) { body.set_velocity(body.velocity() * (1.0 + 0.1 * o::SPEED.sel().clamp(0, 3) as f32)); }
} }
patch! { VISION = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (result: f32); while { runs() } postfix @NEAR_LAST {
    if !player.alive() || player.IsDead() { return; }
    let Some(o) = player.Object().live() else { return };
    if player.Role().live().is_some_and(|r| r.IsImpostor()) { result *= 0.5; }
    else if survives(o.PlayerId()) { result = result.max(4.8); }
} }
patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult);
    prefix @LAST { S.snap.set(S.active.get()); S.snap_escaped.set(S.escaped.get()); S.snap_reason.set(-1); Run }
    postfix @LAST {
        if !S.snap.get() { return; }
        S.snap_reason.set(tor::OnGameEndPatch::gameOverReason().0);
        // somebody else has written his line already
        if rules::win_condition() == 0 { rules::set_win_condition(BANNER); } else { S.snap_reason.set(-2); }
    }
}
patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); while { S.snap.get() } postfix @LAST {
    let reason = S.snap_reason.get();
    if reason == -2 { return; }
    if reason == GameOverReason::HumansByTask.0 {
        let id = S.snap_escaped.get();
        let who = (id != NONE).then(|| GameData::Instance().live().and_then(|g| g.GetPlayerById(id).live()).map(|d| d.PlayerName().to_string())).flatten();
        let text = who.map_or_else(|| say("Sole Survivor entkommen", "The Sole Survivor Escaped").to_string(), |w| escaped_line(&w));
        rules::banner(this, &text, PINK);
        rules::tint_bar(this, PINK);
    } else if reason >= 0 {
        let red = Color::rgb(1.0, 0.2, 0.2);
        rules::banner(this, say("Niemand ist entkommen", "Nobody Escaped"), red);
        rules::tint_bar(this, red);
    }
} }

fn reset() {
    S.used.set(false);
    S.pending.set(false);
    S.active.set(false);
    S.ending.set(false);
    S.clear.set(-1.0);
    S.survivors.borrow_mut().clear();
    S.escaped.set(NONE);
    S.why.borrow_mut().clear();
    if let Some(g) = S.portal.0.get().live() { UObject::Destroy(g); }
    S.portal.0.set(GameObject::NULL);
    S.portal.1.set(SpriteRenderer::NULL);
    if let Some(a) = S.arrow.take() { if a.arrow().alive() { UObject::Destroy(a.arrow()); } }
    if let Some(d) = S.dark.get().live() { UObject::Destroy(d.gameObject()); }
    S.dark.set(SpriteRenderer::NULL);
    if !crate::zombie::runs() { rules::clear_hud(); }
}
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset() } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); S.snap.set(false); } }

il2::on_test! {
    // survivor: state; survivor any: tasks do not count; survivor go <id>..: the finale now (host); survivor exit [id]: put him on the way out
    "survivor" => |a| {
        match a.first().copied() {
            Some("any") => S.any_tasks.set(true),
            Some("go") if now::am_host() => {
                let ids: Vec<u8> = a[1..].iter().filter_map(|x| x.parse().ok()).collect();
                let l: Vec<PlayerControl> = ids.iter().filter_map(|id| now::player(*id)).collect();
                send_start(pick_exit(&l), at(&FREEZE, &o::FREEZE), at(&ESCAPE, &o::ESCAPE_TIME), &ids);
            }
            Some("exit") => if let Some(p) = a.get(1).and_then(|x| x.parse().ok()).and_then(now::player).or_else(now::me) { let e = S.exit.get(); p.NetTransform().RpcSnapTo(e); p.transform().set_position(v3(e.x, e.y, e.y / 1000.0)); },
            _ => {}
        }
        let why = match conditions() { Ok((_, why)) => why, Err(why) => why };
        format!("used {} pending {} active {} survivors {:?} exit {:.1}/{:.1} left {:.0} frozen {} light {:.2} line '{}' win {} now: {why}",
            S.used.get(), S.pending.get(), runs(), S.survivors.borrow(), S.exit.get().x, S.exit.get().y, if S.active.get() { S.end_at.get() - engine::time() } else { -1.0 }, S.active.get() && frozen(),
            match (ShipStatus::Instance().live(), now::my_data()) { (Some(s), Some(d)) => s.CalculateLightRadius(d), _ => -1.0 }, rules::hud_line_shown(), rules::win_condition())
    };
}
