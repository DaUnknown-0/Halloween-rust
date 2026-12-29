//! The Xenomorph (C# `Xenomorph`): a neutral role that wins alone. Transformed it kills, sees farther, runs faster and may use vents.
use crate::button::{self, Button, Spec};
use crate::shared::*;
use hw_base::facade::{self, Seat};
use hw_base::options::xenomorph as o;
use hw_base::XENOMORPH;
use season::uc::{self, Made, Role, Team};
use tor::{CustomButton_ButtonPositions as Grid, Helpers, List_PlayerControl, MurderAttemptResult, PlayerControlFixedUpdatePatch as Target, RoleId, RoleInfo};

pub(crate) const COLOR: Color = Color::rgb(0.62, 0.92, 0.18);
const REASON: i32 = 35;
const TEAM_JACKAL: i32 = 11;
const HAT: &str = "hat_Halloween_Xenomorph";
const NONE: u8 = u8::MAX;
const SET: u8 = 0;
const FORM_SUB: u8 = 1;

static XENO: Role = Role {
    key: "xenomorph", name: "Xenomorph", color: COLOR, intro: "Transform, hunt alone and be the last one standing", short: "Hunt them all",
    team: Team::Neutral, module: 235, draft: 228, rate: &o::RATE, min: Some(&o::MIN_PLAYERS), gate: beside_jackal, ready: || SEASON.ready(),
    holder: || facade::holder(Seat::Xenomorph), take: set, made: Made::NEW,
};

/// `winner`: who held it when the game ended, kept past the reset. `target`: whom the claw would hit.
struct State {
    active: Cell<bool>, id: Cell<u8>, form: Cell<bool>, form_start: Cell<f32>, form_end: Cell<f32>, look: Cell<bool>, next_look: Cell<f32>,
    target: Cell<u8>, saw_others: Cell<bool>, winner: Cell<u8>, next_win: Cell<f32>, next_guard: Cell<f32>, next_tick: Cell<f32>,
}
static S: MainCell<State> = MainCell::new(State {
    active: Cell::new(false), id: Cell::new(NONE), form: Cell::new(false), form_start: Cell::new(0.0), form_end: Cell::new(0.0), look: Cell::new(false), next_look: Cell::new(0.0),
    target: Cell::new(NONE), saw_others: Cell::new(false), winner: Cell::new(NONE), next_win: Cell::new(0.0), next_guard: Cell::new(0.0), next_tick: Cell::new(0.0),
});

fn active() -> bool { S.active.get() }
fn holder() -> Option<PlayerControl> { facade::holder(Seat::Xenomorph) }
fn living() -> Option<PlayerControl> { holder().filter(|p| common::net::alive(*p)) }
fn mine() -> bool { active() && holder().is_some_and(|p| now::me().is_some_and(|m| m.PlayerId() == p.PlayerId())) }
fn formed() -> bool { active() && S.form.get() }
/// Xenomorph.IsTransformed
pub(crate) fn transformed(player: u8) -> bool { formed() && player == S.id.get() }
/// Xenomorph.AllowedBesideJackal
fn beside_jackal() -> bool { !o::EXCLUDE_JACKAL.bool() || !(tor::Jackal::jackal().alive() || tor::Sidekick::sidekick().alive()) }
fn global_camo() -> bool { tor::Camouflager::camouflageTimer() > 0.0 || now::mushroom_mixup() }

pub(crate) fn start() {
    XENO.open();
    XENOMORPH.on(SET, |_, r, from| { let id = r.ReadByte(); if common::net::require_host(from, "Xenomorph.Set") { set(id) } });
    XENOMORPH.on(FORM_SUB, |_, r, from| {
        let (on, seconds) = (r.ReadBoolean(), r.ReadSingle());
        let owner = holder().unwrap_or(PlayerControl::NULL);
        if common::net::require_owner_or_host(from, owner, "Xenomorph.Form") { form(on, seconds) }
    });
    season::ff::attack_rule(|source, target| (active() && holder().is_some_and(|x| x.same(source))).then(|| !source.same(target) && transformed(source.PlayerId())));
    FORM.open();
    CLAW.open();
}

/// Xenomorph.SendSetXenomorph: the host deals it, 255 takes it away.
pub(crate) fn give(player: u8) {
    XENOMORPH.send(SET, |w| w.Write_Byte(player));
    set(player);
}
/// ApplySet, also what the draft calls on every client.
fn set(player: u8) {
    if S.form.get() { end_form(); }
    let p = if player == NONE { None } else { now::player(player) };
    facade::seat(Seat::Xenomorph, p);
    let p = holder();
    S.active.set(p.is_some());
    S.id.set(if p.is_some() { player } else { NONE });
    S.saw_others.set(false);
    S.target.set(NONE);
    let Some(p) = p else { return };
    uc::claim(player, false);
    if now::am_host() && !now::free_play() {
        if let Some(d) = now::data(p) { SEASON.step("Xenomorph/tasks", || d.RpcSetTasks(game::bytes(&[]))); }
    }
    if mine() {
        FORM.reset(10.0, 10.0);
        CLAW.reset(o::KILL_COOLDOWN.num(), 0.0);
    }
    SEASON.info(format!("[Xenomorph] The Xenomorph is {}.", common::people::name(p)));
}
fn send_form(on: bool, seconds: f32) {
    XENOMORPH.send(FORM_SUB, |w| { w.Write(on); w.Write_Single(seconds); });
    form(on, seconds);
}
fn form(on: bool, seconds: f32) {
    let Some(x) = holder().filter(|_| active()) else { return };
    if !on { return end_form(); }
    if now::meeting_or_exile() || !common::net::alive(x) { return; }
    S.form.set(true);
    S.form_start.set(engine::time());
    S.form_end.set(engine::time() + seconds.clamp(1.0, 120.0));
    S.look.set(false);
    SEASON.info("[Xenomorph] transformed.");
}
fn end_form() {
    let was = S.form.replace(false);
    if S.look.replace(false) {
        if let Some(x) = holder() { if !global_camo() { SEASON.step("Xenomorph/look", || Helpers::setDefaultLook(x, true)); } }
    }
    if was && mine() {
        FORM.reset(o::COOLDOWN.num(), o::COOLDOWN.num());
        FORM.end_effect();
    }
    S.target.set(NONE);
}
fn look(x: PlayerControl) {
    if !S.form.get() || global_camo() { return; }
    let worn = x.cosmetics().live().and_then(|c| c.hat().live()).and_then(|h| h.Hat().live());
    let wearing = worn.is_some_and(|h| h.ProductId().is(HAT));
    if S.look.get() && wearing { return; }
    if S.look.get() && engine::time() < S.next_look.get() { return; }
    S.next_look.set(engine::time() + 0.5);
    if let Some(d) = now::data(x) { SEASON.step("Xenomorph/look", || Helpers::setLook(x, d.PlayerName(), 6, HAT, "", "", "", true)); }
    S.look.set(true);
}
fn try_end_early() { if mine() && S.form.get() && engine::time() - S.form_start.get() >= 1.0 { send_form(false, 0.0); } }

static FORM: Button = Button::new(Spec {
    click: || send_form(true, o::DURATION.num()),
    shown: || mine() && !now::i_am_dead(),
    usable: || button::i_can_move() && !S.form.get(),
    meeting: || { if S.form.get() { send_form(false, 0.0); } FORM.reset(o::COOLDOWN.num(), o::COOLDOWN.num()); FORM.end_effect(); },
    icon: || SEASON.sprite_ppu("hats.hw_xenomorph_icon.png", 200.0, v2(0.5, 0.5)),
    at: Grid::lowerRowCenter, key: KeyCode::F, text: || say("VERWANDELN", "TRANSFORM"),
    effect: Some((|| o::DURATION.num(), || if S.form.get() { send_form(false, 0.0) })),
    cooldown: || o::COOLDOWN.num(), first: || 10.0,
    // a second click while it lasts ends it
    also: Some(try_end_early),
});
static CLAW: Button = Button::new(Spec {
    click: || {
        if !mine() || !S.form.get() { return; }
        let (Some(x), Some(t)) = (holder(), now::player(S.target.get())) else { return };
        if Helpers::checkMurderAttemptAndKill(x, t, false, true, false, false) == MurderAttemptResult::SuppressKill { return; }
        CLAW.restart();
        S.target.set(NONE);
    },
    shown: || mine() && !now::i_am_dead() && S.form.get(),
    usable: || S.target.get() != NONE && button::i_can_move(),
    meeting: || CLAW.restart(),
    icon: button::kill_picture, at: Grid::upperRowRight, key: KeyCode::Q, text: || "KILL", effect: None,
    cooldown: || o::KILL_COOLDOWN.num(), first: || 0.0, also: None,
});

patch! { TICK = HudManager::M_Update, (this: HudManager); while { active() } postfix @LAST { tick(); } }
fn tick() {
    let x = holder();
    if S.form.get() && (engine::time() >= S.form_end.get() || now::meeting_or_exile() || living().is_none()) { end_form(); }
    if let Some(x) = x { look(x); }
    if mine() {
        if S.form.get() && Input::GetKeyDown(KeyCode::F) { try_end_early(); }
        FORM.label(if S.form.get() { say("ZURÜCK", "REVERT") } else { say("VERWANDELN", "TRANSFORM") });
        FORM.with(|b| b.set_EffectDuration(o::DURATION.num()));
        CLAW.set_cooldown(o::KILL_COOLDOWN.num());
        let target = if S.form.get() && living().is_some() && !now::meeting_or_exile() {
            Target::setTarget(false, false, &List_PlayerControl::NULL, PlayerControl::NULL).live()
        } else { None };
        if let Some(t) = target { Target::setPlayerOutline(t, COLOR); }
        S.target.set(target.map_or(NONE, |t| t.PlayerId()));
    }
    if engine::real_time() < S.next_tick.get() { return; }
    S.next_tick.set(engine::real_time() + 0.5);
    if now::am_host() { try_win(); }
}
// somebody else does not read the name of the beast
patch! { NAME = HudManager::M_Update, (this: HudManager); while { formed() } postfix @LOW {
    let Some(tag) = holder().and_then(|x| x.cosmetics().live()).and_then(|c| c.nameText().live()) else { return };
    let Some(me) = now::me() else { return };
    if now::i_am_dead() || me.PlayerId() == S.id.get() { return; }
    if !tag.text().is("") { tag.set_text(""); }
} }

patch! { PICK = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix @LOW {
    if !XENO.rolled() { return; }
    let l: Vec<_> = now::players().into_iter().filter(|p| uc::plain_crewmate(*p) && !uc::lover(*p)).collect();
    if let Some(p) = uc::choose(&l) { give(p.PlayerId()); }
} }

patch! { SPEED = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { formed() } postfix {
    if !now::mine(this) || this.myPlayer().live().is_none_or(|p| p.PlayerId() != S.id.get()) { return; }
    let Some(body) = this.body().live() else { return };
    body.set_velocity(body.velocity() * (1.0 + 0.1 * o::SPEED.sel().clamp(0, 5) as f32));
} }
patch! { VISION = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (result: f32); while { formed() } postfix @LOW {
    if !player.alive() || player.PlayerId() != S.id.get() || player.IsDead() || uc::beast() { return; }
    let o = GameOptionsManager::Instance();
    if o.is_null() { return; }
    result = result.max(this.MaxLightRadius() * o.currentNormalGameOptions().ImpostorLightMod());
} }
patch_tor! { VENT_ROLE = tor::Helpers::M_roleCanUseVents, (player: PlayerControl) -> (result: bool); postfix {
    if formed() && player.alive() && player.PlayerId() == S.id.get() && o::VENTS.bool() { result = true; }
} }
patch! { VENT_USE = Vent::M_CanUse, (this: Vent, who: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { formed() && o::VENTS.bool() } postfix {
    if who.alive() && who.PlayerId() == S.id.get() { unsafe { crate::rules::allow_vent(this, who, &mut distance, can, could); } }
} }

// ---- the end

fn other_killer() -> bool {
    now::players().into_iter().filter(|p| common::net::alive(*p) && p.PlayerId() != S.id.get()).any(|p| {
        season::place::impostor(p) || [tor::Jackal::jackal(), tor::Sidekick::sidekick()].into_iter().any(|k| k.alive() && k.PlayerId() == p.PlayerId())
    }) || uc::pelican().is_some_and(|p| p.PlayerId() != S.id.get())
}
fn try_win() {
    if living().is_none() || now::meeting_or_exile() || !now::client().is_some_and(|c| c.IsGameStarted()) { return; }
    let others = now::players().into_iter().filter(|p| common::net::alive(*p) && p.PlayerId() != S.id.get()).count();
    if others >= 1 { S.saw_others.set(true); }
    if others >= 2 || !S.saw_others.get() || other_killer() || engine::time() < S.next_win.get() { return; }
    S.next_win.set(engine::time() + 2.0);
    SEASON.info("[Xenomorph] nobody left to stop it - ending the game.");
    if let Some(m) = GameManager::Instance().live() { SEASON.step("Xenomorph/win", || m.RpcEndGame(GameOverReason(REASON), false)); }
}
patch! { GUARD = GameManager::M_RpcEndGame, (this: GameManager, reason: GameOverReason, ad: bool); while { active() } prefix @FIRST {
    use GameOverReason as R;
    if !now::am_host() || living().is_none() || reason.0 == REASON { return Run; }
    if !now::players().into_iter().any(|p| common::net::alive(p) && p.PlayerId() != S.id.get()) { return Run; }
    let block = [R::HumansByVote, R::HumansDisconnect, R::ImpostorByKill, R::ImpostorByVote, R::ImpostorDisconnect].contains(&reason) || reason.0 == TEAM_JACKAL;
    if !block { return Run; }
    if engine::time() >= S.next_guard.get() {
        S.next_guard.set(engine::time() + 5.0);
        SEASON.info(format!("[Xenomorph] Suppressed end reason {} - a living Xenomorph is still on the ship.", reason.0));
    }
    Skip
} }

fn won() -> bool { tor::OnGameEndPatch::gameOverReason().0 == REASON }
patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult);
    prefix @LAST { S.winner.set(if active() { S.id.get() } else { NONE }); Run }
    postfix @LAST {
        if S.winner.get() == NONE { return; }
        let Some(d) = now::player(S.winner.get()).and_then(now::data) else { return };
        let l = EndGameResult::CachedWinners();
        if won() {
            l.clear();
            l.add(CachedPlayerData::new(d));
            tor::AdditionalTempData::set_winCondition(tor::WinCondition(16));
            SEASON.info("[Xenomorph] The Xenomorph wins alone!");
            return;
        }
        for i in (0..l.iter().count()).rev() { if l.iter().nth(i).is_some_and(|w| uc::same_winner(w, d)) { l.remove_at(i); } }
    }
}
patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); while { won() } postfix @LAST {
    crate::rules::banner(this, say("Nichts Menschliches ist übrig", "Nothing human is left"), COLOR);
} }
patch! { RECOUNT = GameData::M_RecomputeTaskCounts, (this: GameData); while { active() } postfix {
    if let Some(d) = holder().and_then(now::data) { uc::subtract(this, d); }
} }
patch_tor! { NAMES = RoleInfo::M_getRoleInfoForPlayer, (p: PlayerControl, modifiers: bool) -> (result: tor::List_RoleInfo); postfix {
    if !active() || result.is_null() || !p.alive() || !holder().is_some_and(|x| x.same(p)) { return; }
    let info = XENO.info();
    let mut there = false;
    for (i, r) in result.to_vec().iter().enumerate() { if !r.is_null() && r.roleId() == RoleId::Crewmate { result.set(i, &info); there = true; } }
    if !there { result.insert(0, &info); }
} }

fn reset() {
    if S.form.get() { end_form(); }
    facade::seat(Seat::Xenomorph, None);
    S.active.set(false);
    S.id.set(NONE);
    S.look.set(false);
    S.target.set(NONE);
    S.saw_others.set(false);
    S.next_win.set(0.0);
}
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset() } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); S.winner.set(NONE); } }

il2::on_test! {
    // xeno: state; xeno form <0|1>; xeno crew; xeno quiet (the bots stop voting)
    "xeno" => |a| {
        if a.first() == Some(&"form") { send_form(a.get(1) != Some(&"0"), o::DURATION.num()); }
        // the tests make the host a crewmate, so that he has no kill of the game's besides the claw
        // the probe's bots vote at random: without this an ejection only hits by luck
        if a.first() == Some(&"quiet") { for p in now::players() { if let Some(d) = p.get::<DummyBehaviour>().live() { d.set_enabled(false); } } }
        if a.first() == Some(&"crew") { if let Some(me) = now::me() { RoleManager::Instance().SetRole(me, RoleTypes::Crewmate); } }
        let x = holder();
        let hat = x.and_then(|x| x.cosmetics().live()).and_then(|c| c.hat().live()).and_then(|h| h.Hat().live()).map_or(String::new(), |h| h.ProductId().to_string());
        format!("active {} id {} form {} left {:.1} look {} hat '{hat}' target {} alive {} saw {} kill_timer {:.1} form_timer {:.1}", active(), S.id.get(), S.form.get(), S.form_end.get() - engine::time(), S.look.get(), S.target.get(), living().is_some(), S.saw_others.get(), CLAW.timer(), FORM.timer())
    };
}
