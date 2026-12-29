//! Zombie Outbreak (C# `ZombieOutbreak`): a few impostors are zombies, whoever they bite turns. No meetings, no other roles; the survivors have to last.
use crate::button::{self, Button, Spec};
use crate::rules;
use crate::shared::*;
use hw_base::options::outbreak as o;
use hw_base::MODES;
use season::uc;
use std::collections::{BTreeMap, BTreeSet};
use tor::{CustomButton_ButtonPositions as Grid, Helpers, List_PlayerControl, Morphling, PlayerControlFixedUpdatePatch as Target};

pub(crate) const GREEN: Color = Color::rgb(0.47, 0.86, 0.27);
const ZOMBIE_WIN: i32 = 36;
const SURVIVOR_WIN: i32 = 37;
const START: u8 = 0;
const INFECT: u8 = 1;
const BITTEN: u8 = 2;
const TURNED: u8 = 3;
const TIMER: u8 = 4;
const ROUND: [f32; 6] = [120.0, 180.0, 240.0, 300.0, 360.0, 480.0];
const NONE: u8 = u8::MAX;

/// `bitten`: when each of them turns. `looked`: who wears the costume of a corpse.
struct State {
    turned: RefCell<BTreeSet<u8>>, bitten: RefCell<BTreeMap<u8, f32>>, last_infect: RefCell<BTreeMap<u8, f32>>, looked: RefCell<BTreeSet<u8>>, next_look: RefCell<BTreeMap<u8, f32>>,
    started: Cell<bool>, intro_done: Cell<bool>, end_sent: Cell<bool>, ending: Cell<bool>, end_at: Cell<f32>, next_host: Cell<f32>, start_seen: Cell<f32>,
    target: Cell<u8>, tint: Held<SpriteRenderer>, next_log: Cell<f32>,
    snap: Cell<bool>, zombies_then: RefCell<BTreeSet<u8>>, snap_reason: Cell<i32>, corpse_logged: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    turned: RefCell::new(BTreeSet::new()), bitten: RefCell::new(BTreeMap::new()), last_infect: RefCell::new(BTreeMap::new()), looked: RefCell::new(BTreeSet::new()), next_look: RefCell::new(BTreeMap::new()),
    started: Cell::new(false), intro_done: Cell::new(false), end_sent: Cell::new(false), ending: Cell::new(false), end_at: Cell::new(0.0), next_host: Cell::new(0.0), start_seen: Cell::new(-1.0),
    target: Cell::new(NONE), tint: Held::new(SpriteRenderer::NULL), next_log: Cell::new(0.0),
    snap: Cell::new(false), zombies_then: RefCell::new(BTreeSet::new()), snap_reason: Cell::new(-1), corpse_logged: Cell::new(false),
});

/// The host has switched it on (ZombieOutbreak.OptionOn).
pub(crate) fn on() -> bool { o::ON.bool() }
/// It runs in this round (ZombieOutbreak.Active).
pub(crate) fn runs() -> bool { on() && season::place::in_round() }
fn round_seconds() -> f32 { ROUND[(o::ROUND_TIME.sel().max(0) as usize).min(ROUND.len() - 1)] }
/// How far a kill reaches with the settings of this game.
fn common_reach() -> f32 {
    let (ranges, o) = (GameOptionsData::KillDistances(), GameOptionsManager::Instance());
    let o = if o.is_null() { return 1.8 - 1.2 } else { o.currentNormalGameOptions() };
    if ranges.is_null() || o.is_null() { 1.8 - 1.2 } else { ranges.get(o.KillDistance().clamp(0, 2) as usize) }
}
fn cooldown() -> f32 { 5.0 + 5.0 * o::INFECT_COOLDOWN.sel().clamp(0, 5) as f32 }
fn speed() -> f32 { 0.70 + 0.05 * o::SPEED.sel().clamp(0, 6) as f32 }
fn delay() -> f32 { 1.0 + o::TURN_TIME.sel().clamp(0, 4) as f32 }

pub(crate) fn is_zombie(p: PlayerControl) -> bool { now::data(p).is_some() && (S.turned.borrow().contains(&p.PlayerId()) || season::place::impostor(p)) }
fn is_human(p: PlayerControl) -> bool { uc::alive(p) && !is_zombie(p) }
fn players() -> impl Iterator<Item = PlayerControl> { now::players().into_iter().filter(|p| now::data(*p).is_some()) }
fn humans() -> usize { players().filter(|p| is_human(*p)).count() }
fn zombies() -> usize { players().filter(|p| uc::alive(*p) && is_zombie(*p)).count() }
fn remaining() -> f32 { if S.started.get() { (S.end_at.get() - engine::time()).max(0.0) } else { -1.0 } }
fn local_zombie() -> bool { runs() && now::me().is_some_and(|m| uc::alive(m) && is_zombie(m)) }
pub(crate) fn may_vent(p: PlayerControl) -> bool { is_zombie(p) && o::VENTS.bool() }

pub(crate) fn start() {
    uc::no_roles_while(on);
    MODES.on(START, |_, r, from| { let s = r.ReadSingle(); if common::net::require_host(from, "Zombie.Start") { apply_start(s) } });
    MODES.on(INFECT, |_, r, from| {
        let (z, t) = (r.ReadByte(), r.ReadByte());
        if !now::am_host() { return; }
        if !from.alive() || from.PlayerId() != z { SEASON.warn(format!("[HalloweenModes] infect request for {z} sent by {:?} - ignored", from.live().map(|p| p.PlayerId()))); return; }
        host_infect(z, t);
    });
    MODES.on(BITTEN, |_, r, from| { let (t, z, d) = (r.ReadByte(), r.ReadByte(), r.ReadSingle()); if common::net::require_host(from, "Zombie.Bitten") { apply_bitten(t, z, d) } });
    MODES.on(TURNED, |_, r, from| { let id = r.ReadByte(); if common::net::require_host(from, "Zombie.Turned") { apply_turned(id) } });
    MODES.on(TIMER, |_, r, from| { let s = r.ReadSingle(); if common::net::require_host(from, "Zombie.Timer") { S.end_at.set(engine::time() + s) } });
    BUTTON.open();
}

// ---- nobody else gets a role

patch_tor! { ASSIGN = tor::RoleManagerSelectRolesPatch::M_assignRoles, (); prefix {
    if !on() { return Run; }
    SEASON.info("[HalloweenModes] Zombie Outbreak is on - role assignment skipped.");
    Skip
} }
patch_tor! { DRAFT = tor::RoleDraft::M_isEnabled, () -> (result: bool); prefix { if !on() { return Run; } result = false; Skip } }
patch! { COUNT = IGameOptionsExtensions::M_GetAdjustedNumImpostors, (options: IGameOptions, players: i32) -> (result: i32); postfix @LAST {
    if !on() { return; }
    let m = GameOptionsManager::Instance();
    if m.is_null() { return; }
    let current = m.CurrentGameOptions();
    if current.is_null() || current.GameMode() != GameModes::Normal { return; }
    result = ((players as f32 / o::PER_ZOMBIE.num().max(2.0)).floor() as i32).clamp(1, 3);
} }

// ---- the round

fn send_start(seconds: f32) {
    MODES.send(START, |w| w.Write_Single(seconds));
    apply_start(seconds);
}
fn request_infect(zombie: u8, target: u8) {
    if now::am_host() { host_infect(zombie, target); return; }
    MODES.send(INFECT, |w| { w.Write_Byte(zombie); w.Write_Byte(target); });
}
fn send_turned(id: u8) {
    MODES.send(TURNED, |w| w.Write_Byte(id));
    apply_turned(id);
    if now::am_host() { host_after_turn(id); }
}
fn host_infect(zombie: u8, target: u8) -> &'static str {
    if !runs() || !S.started.get() || S.end_sent.get() { return "not running"; }
    let (z, t) = (now::player(zombie), now::player(target));
    let Some(z) = z.filter(|z| uc::alive(*z) && is_zombie(*z)) else { return "biter is no living zombie" };
    let Some(t) = t.filter(|t| is_human(*t) && !S.bitten.borrow().contains_key(&target)) else { return "target is no free survivor" };
    if now::meeting_or_exile() { return "meeting"; }
    let reach = common_reach() + 1.2;
    if (z.GetTruePosition() - t.GetTruePosition()).magnitude() > reach { return "too far"; }
    if S.last_infect.borrow().get(&zombie).is_some_and(|last| engine::time() - last < cooldown() * 0.75) { return "cooldown"; }
    S.last_infect.borrow_mut().insert(zombie, engine::time());
    let d = delay();
    MODES.send(BITTEN, |w| { w.Write_Byte(target); w.Write_Byte(zombie); w.Write_Single(d); });
    apply_bitten(target, zombie, d);
    "bitten"
}
fn host_after_turn(id: u8) {
    if S.end_sent.get() { return; }
    if humans() == 0 {
        S.end_sent.set(true);
        return rules::end_round(GameOverReason(ZOMBIE_WIN));
    }
    let Some(p) = now::player(id).filter(|p| !season::place::impostor(*p) && !now::free_play()) else { return };
    if let Some(d) = now::data(p) { SEASON.step("HalloweenModes/tasks", || d.RpcSetTasks(game::bytes(&[]))); }
}
fn host_tick() {
    if S.end_sent.get() { return; }
    if !S.started.get() {
        if !(S.intro_done.get() || now::free_play()) { return; }
        if S.start_seen.get() < 0.0 { S.start_seen.set(engine::time()); }
        if engine::time() - S.start_seen.get() < 1.0 { return; }
        return send_start(round_seconds());
    }
    let due: Vec<u8> = S.bitten.borrow().iter().filter(|b| engine::time() >= *b.1).map(|b| *b.0).collect();
    for id in due { send_turned(id); }
    if S.end_sent.get() { return; }
    let (humans, zombies) = now::players().into_iter().filter(|p| uc::alive(*p)).fold((0, 0), |(h, z), p| if is_zombie(p) { (h, z + 1) } else { (h + 1, z) });
    let reason = if humans == 0 { ZOMBIE_WIN } else if zombies == 0 && !now::free_play() || engine::time() >= S.end_at.get() { SURVIVOR_WIN } else { return };
    S.end_sent.set(true);
    rules::end_round(GameOverReason(reason));
}
fn apply_start(seconds: f32) {
    S.started.set(true);
    S.ending.set(false);
    S.end_at.set(engine::time() + seconds.clamp(5.0, 900.0));
    SEASON.info(format!("[HalloweenModes] round started: {seconds:.0} s, {} zombie(s), {} survivor(s)", zombies(), humans()));
    rules::chat(if local_zombie() {
        say("ZOMBIE OUTBREAK: Du bist ein Zombie. Infiziere alle, bevor die Zeit abläuft. Keine Meetings.", "ZOMBIE OUTBREAK: you are a zombie. Infect everybody before the time runs out. No meetings.")
    } else {
        say("ZOMBIE OUTBREAK: Überlebe bis zum Ende der Zeit oder schafft alle Aufgaben. Wer gebissen wird, wird selbst zum Zombie. Keine Meetings.", "ZOMBIE OUTBREAK: survive until the time is up or finish all tasks. Whoever is bitten turns into a zombie. No meetings.")
    });
    if local_zombie() { BUTTON.reset(cooldown(), 10.0); }
}
fn apply_bitten(target: u8, zombie: u8, delay: f32) {
    S.bitten.borrow_mut().insert(target, engine::time() + delay.clamp(0.5, 10.0));
    let name = |id: u8| now::player(id).map_or(id.to_string(), common::people::name);
    SEASON.info(format!("[HalloweenModes] {} bitten by {}", name(target), name(zombie)));
    let Some(me) = now::me() else { return };
    if me.PlayerId() == target {
        let color = if season::calm::on() { Color::new(GREEN.r * 0.35, GREEN.g * 0.35, GREEN.b * 0.35, 0.35) } else { GREEN };
        SEASON.step("HalloweenModes/flash", || Helpers::showFlash(color, delay, say("Du wurdest gebissen ...", "You have been bitten ...")));
    }
    if me.PlayerId() == zombie { BUTTON.restart(); }
}
fn apply_turned(id: u8) {
    S.bitten.borrow_mut().remove(&id);
    if !S.turned.borrow_mut().insert(id) { return; }
    S.next_look.borrow_mut().remove(&id);
    SEASON.info(format!("[HalloweenModes] {} turned ({} zombies, {} survivors)", now::player(id).map_or(id.to_string(), common::people::name), zombies(), humans()));
    if now::me().is_some_and(|m| m.PlayerId() == id) {
        rules::chat(say("Du bist jetzt ein Zombie. Infiziere die Überlebenden!", "You are a zombie now. Infect the survivors!"));
        if let Some(m) = Minigame::Instance().live() { SEASON.step("HalloweenModes/minigame", || m.Close()); }
        BUTTON.reset(cooldown(), cooldown());
    }
}

// ---- what a zombie looks like

fn corpse_hat() -> Option<String> {
    if !ports::hats_ready() {
        if !S.corpse_logged.replace(true) { SEASON.warn("[HalloweenModes] corpse costume not registered (yet) - zombies keep their own look."); }
        return None;
    }
    Some(uc::hat_id("Halloween Corpse"))
}
fn tor_look(p: PlayerControl) -> bool {
    tor::Camouflager::camouflageTimer() > 0.0 || now::mushroom_mixup() || Morphling::morphTimer() > 0.0 && Morphling::morphling().live().is_some_and(|m| m.same(p))
}
fn looks() {
    if S.ending.get() { return; }
    let Some(hat) = corpse_hat() else { return };
    for p in players().filter(|p| uc::alive(*p) && is_zombie(*p) && !tor_look(*p)) {
        let id = p.PlayerId();
        let worn = p.cosmetics().live().and_then(|c| c.hat().live()).and_then(|h| h.Hat().live());
        if worn.is_some_and(|h| h.ProductId().is(hat.as_str())) { S.looked.borrow_mut().insert(id); continue; }
        if S.next_look.borrow().get(&id).is_some_and(|at| engine::time() < *at) { continue; }
        S.next_look.borrow_mut().insert(id, engine::time() + 0.5);
        let Some(d) = now::data(p) else { continue };
        match guard(|| Helpers::setLook(p, d.PlayerName(), d.DefaultOutfit().ColorId(), hat.as_str(), "", "", "", true)) {
            Ok(()) => { S.looked.borrow_mut().insert(id); }
            Err(_) => { S.next_look.borrow_mut().insert(id, engine::time() + 2.0); }
        }
    }
}
/// Mid round everybody gets his own look back, at the end of the game nothing is touched any more.
fn restore() {
    let looked = S.looked.take();
    S.next_look.borrow_mut().clear();
    if !season::place::in_round() || S.ending.get() { return; }
    for id in looked {
        if let Some(p) = now::player(id).filter(|p| now::data(*p).is_some()) { SEASON.step("HalloweenModes/look", || Helpers::setDefaultLook(p, true)); }
    }
}
/// A green veil over the world of a zombie.
fn tint() {
    let want = local_zombie() && !now::meeting_or_exile();
    if !want {
        if let Some(t) = S.tint.get().live() { t.gameObject().SetActive(false); }
        return;
    }
    let (Some(cam), Some(me)) = (Camera::main().live(), now::me()) else { return };
    let t = match S.tint.get().live() {
        Some(t) => t,
        None => {
            let go = GameObject::named("ZombieTint");
            go.set_layer(me.gameObject().layer());
            let t = go.add::<SpriteRenderer>();
            t.set_sprite(crate::art::tint_overlay());
            t.set_drawMode(SpriteDrawMode::Tiled);
            t.set_color(Color::new(1.0, 1.0, 1.0, 0.16));
            S.tint.set(t);
            t
        }
    };
    t.gameObject().SetActive(true);
    let h = cam.orthographicSize() * 2.0 + 1.0;
    t.set_size(v2(h * cam.aspect() + 1.0, h));
    let at = cam.transform().position();
    t.transform().set_position(v3(at.x, at.y, -1.2));
}

static BUTTON: Button = Button::new(Spec {
    click: || {
        if !local_zombie() { return; }
        let (Some(me), Some(t)) = (now::me(), now::player(S.target.get())) else { return };
        request_infect(me.PlayerId(), t.PlayerId());
        BUTTON.restart();
        S.target.set(NONE);
    },
    shown: local_zombie,
    usable: || S.target.get() != NONE && button::i_can_move() && S.started.get(),
    meeting: || BUTTON.restart(),
    icon: crate::art::infect_button, at: Grid::upperRowRight, key: KeyCode::Q, text: || say("INFIZIEREN", "INFECT"), effect: None,
    cooldown, first: || 10.0, also: None,
});

fn leftovers() -> bool { S.started.get() || !S.turned.borrow().is_empty() || !S.looked.borrow().is_empty() || !S.bitten.borrow().is_empty() }
patch! { TICK = HudManager::M_Update, (this: HudManager); while { on() || leftovers() } postfix @LOW { tick(this); } }
fn tick(hud: HudManager) {
    if !runs() {
        if leftovers() && !rules::ending() { reset(); }
        return;
    }
    looks();
    tint();
    for b in [hud.KillButton().live().map(|k| -> ActionButton { k.up() }), hud.SabotageButton().live().map(|s| -> ActionButton { s.up() })].into_iter().flatten() {
        if engine::active_self(b.gameObject()) { b.ToggleVisible(false); }
    }
    for p in players().filter(|p| is_zombie(*p)) {
        if let Some(t) = p.cosmetics().live().and_then(|c| c.nameText().live()) { if t.color() != GREEN { t.set_color(GREEN); } }
    }
    if local_zombie() && !now::meeting_or_exile() {
        BUTTON.set_cooldown(cooldown());
        let spared = List_PlayerControl::new();
        for p in players().filter(|p| is_zombie(*p) || S.bitten.borrow().contains_key(&p.PlayerId())) { spared.add(&p); }
        let target = Target::setTarget(false, false, &spared, PlayerControl::NULL).live();
        if let Some(t) = target { Target::setPlayerOutline(t, GREEN); }
        S.target.set(target.map_or(NONE, |t| t.PlayerId()));
    } else { S.target.set(NONE); }
    if S.started.get() && !crate::survivor::runs() {
        let line = if de() { format!("ZOMBIE OUTBREAK  {}   Überlebende {}  ·  Zombies {}", rules::clock(remaining()), humans(), zombies()) } else { format!("ZOMBIE OUTBREAK  {}   Survivors {}  ·  Zombies {}", rules::clock(remaining()), humans(), zombies()) };
        rules::hud_line(&line);
    } else { rules::hud_line(""); }
    if engine::real_time() < S.next_host.get() { return; }
    S.next_host.set(engine::real_time() + 0.25);
    if now::am_host() { host_tick(); }
}
// the kill button of an impostor bites
patch! { CLAW = KillButton::M_DoClick, (this: KillButton); while { runs() } prefix @FIRST {
    let target = this.currentTarget();
    this.SetTarget(PlayerControl::NULL);
    if let (Some(t), Some(me)) = (target.live(), now::me()) {
        if local_zombie() && !this.isCoolingDown() && BUTTON.timer() <= 0.0 {
            request_infect(me.PlayerId(), t.PlayerId());
            BUTTON.restart();
        }
    }
    Skip
} }
patch! { SPEED = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { runs() } postfix {
    if !now::mine(this) || !this.myPlayer().live().is_some_and(is_zombie) { return; }
    let Some(body) = this.body().live() else { return };
    body.set_velocity(body.velocity() * speed());
} }
patch_tor! { VENT_ROLE = tor::Helpers::M_roleCanUseVents, (player: PlayerControl) -> (result: bool); postfix { if runs() && player.alive() { result = may_vent(player); } } }
patch! { RECOUNT = GameData::M_RecomputeTaskCounts, (this: GameData); while { on() && !S.turned.borrow().is_empty() } postfix {
    let turned: Vec<u8> = S.turned.borrow().iter().copied().collect();
    for p in turned.into_iter().filter_map(now::player).filter(|p| !season::place::impostor(*p)) {
        if let Some(d) = now::data(p) { uc::subtract(this, d); }
    }
} }
patch! { GUARD = GameManager::M_RpcEndGame, (this: GameManager, reason: GameOverReason, ad: bool); while { runs() && S.started.get() } prefix @FIRST {
    if !now::am_host() || rules::allowed() || reason.0 == ZOMBIE_WIN || reason.0 == SURVIVOR_WIN || reason == GameOverReason::HumansByTask { return Run; }
    if engine::time() >= S.next_log.get() {
        S.next_log.set(engine::time() + 5.0);
        SEASON.info(format!("[HalloweenModes] Zombie Outbreak: end reason {} suppressed.", reason.0));
    }
    Skip
} }
patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult);
    prefix @LAST {
        S.snap.set(on() && S.started.get());
        S.snap_reason.set(-1);
        let z: BTreeSet<u8> = if S.snap.get() { players().filter(|p| is_zombie(*p)).map(|p| p.PlayerId()).collect() } else { BTreeSet::new() };
        *S.zombies_then.borrow_mut() = z;
        restore();
        S.ending.set(true);
        Run
    }
    postfix @LAST {
        let reason = tor::OnGameEndPatch::gameOverReason().0;
        if !S.snap.get() { return; }
        let zombies_won = reason == ZOMBIE_WIN;
        if !zombies_won && reason != SURVIVOR_WIN && reason != GameOverReason::HumansByTask.0 { return; }
        S.snap_reason.set(if zombies_won { ZOMBIE_WIN } else { SURVIVOR_WIN });
        let l = EndGameResult::CachedWinners();
        l.clear();
        for p in players() {
            let Some(d) = now::data(p).filter(|d| !d.Disconnected()) else { continue };
            if S.zombies_then.borrow().contains(&p.PlayerId()) == zombies_won { l.add(CachedPlayerData::new(d)); }
        }
        rules::set_win_condition(if zombies_won { 17 } else { 18 });
        SEASON.info(format!("[HalloweenModes] round over: {} win ({} winner(s))", if zombies_won { "zombies" } else { "survivors" }, l.iter().count()));
    }
}
patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); while { S.snap_reason.get() >= 0 } postfix @LAST {
    let (text, color) = if S.snap_reason.get() == ZOMBIE_WIN { (say("Die Zombies haben alle erwischt", "The Zombies Got Everybody"), GREEN) } else { (say("Die Überlebenden haben durchgehalten", "The Survivors Held Out"), Color::rgb(1.0, 0.85, 0.4)) };
    rules::banner(this, text, color);
    rules::tint_bar(this, color);
} }

fn reset() {
    restore();
    S.turned.borrow_mut().clear();
    S.bitten.borrow_mut().clear();
    S.last_infect.borrow_mut().clear();
    S.started.set(false);
    S.end_sent.set(false);
    S.start_seen.set(-1.0);
    S.target.set(NONE);
    if let Some(t) = S.tint.get().live() { UObject::Destroy(t.gameObject()); }
    S.tint.set(SpriteRenderer::NULL);
    if !crate::survivor::runs() { rules::clear_hud(); }
}
patch! { INTRO = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { S.intro_done.set(true); } }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset(); S.intro_done.set(false); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    S.ending.set(false);
    reset();
    S.intro_done.set(false);
    S.snap.set(false);
    S.snap_reason.set(-1);
} }

il2::on_test! {
    // zombie: state; zombie turn <player>; zombie infect <zombie> <target>; zombie time <seconds>
    "zombie" => |a| {
        let byte = |i: usize| a.get(i).and_then(|x| x.parse::<u8>().ok()).unwrap_or(NONE);
        let done = match a.first().copied() {
            Some("turn") =>{ if now::am_host() { send_turned(byte(1)); } "" }
            Some("infect") => host_infect(byte(1), byte(2)),
            Some("time") => { let s = a.get(1).and_then(|x| x.parse().ok()).unwrap_or(10.0f32); MODES.send(TIMER, |w| w.Write_Single(s)); S.end_at.set(engine::time() + s); "" }
            _ => "",
        };
        let me = now::me();
        let hat = me.and_then(|m| m.cosmetics().live()).and_then(|c| c.hat().live()).and_then(|h| h.Hat().live()).map_or(String::new(), |h| h.ProductId().to_string());
        format!("{done} runs {} started {} left {:.0} zombies {} humans {} bitten {} turned {:?} me_zombie {} hat '{hat}' looked {} target {} timer {:.1} line '{}' win {}", runs(), S.started.get(), remaining(), zombies(), humans(), S.bitten.borrow().len(), S.turned.borrow(), local_zombie(), S.looked.borrow().len(), S.target.get(), BUTTON.timer(), rules::hud_line_shown(), rules::win_condition())
    };
}
