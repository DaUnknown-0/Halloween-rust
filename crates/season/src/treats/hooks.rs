//! Every patch of the box, for all boxes in this DLL. A patch does nothing while no box is open. What the box of another mod has to say to the
//! same thing comes through `common::season`.
use super::data::*;
use super::{all, any, menu, plus, touch, Treats};
use crate::prelude::*;
use tor::{Helpers, MeetingHudPatch_MeetingCalculateVotesPatch as Votes, Mini, MurderAttemptResult, RPCProcedure};
use common::kill_check;
use common::season::{boxes, Sweets};

fn each(f: impl Fn(&'static Treats)) { for t in all() { t.step("Treats", || f(t)); } }
fn running() -> bool { all().iter().any(|t| t.busy()) }

// every frame: timers add the time of one frame, and key presses last one frame
every_frame! { TICK; while { any() } { each(|t| t.tick()); } }

patch_tor! { RESET = RPCProcedure::M_resetVariables, (); when { any() } postfix { each(|t| t.full_reset()); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); when { any() } postfix { each(|t| { t.full_reset(); menu::joined(t); }); } }
patch! { ARRIVED = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, who: ClientData); when { any() } postfix { each(menu::player_joined); } }
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); when { any() } postfix { each(|t| t.broadcast()); } }
patch! { INTRO_OVER = IntroCutscene::M_OnDestroy, (this: IntroCutscene); when { any() } postfix @LOW { each(|t| if now::am_host() && t.on() { t.host_spawn(); }); } }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); when { any() } postfix { each(|t| if t.running() { t.meeting_start(); }); } }

// ---- the buttons, the use button, the pet button

patch! { HUD = HudManager::M_Start, (this: HudManager); when { any() } postfix @LOW { each(|t| t.build_buttons(this)); } }
patch! { LATE = HudManager::M_Update, (this: HudManager); when { any() } postfix @LAST { each(|t| { touch::late_paint(t); t.dress_buttons(); }); } }
// the pet button stays away while the use button is ours, and an emptied use button stays empty
patch! { YIELD = PlayerControl::M_FixedUpdate, (this: PlayerControl); when { any() } postfix @LOW {
    if !now::mine(this) { return; }
    let Some(hud) = now::hud() else { return };
    if let Some(b) = hud.UseButton().live() { if this.closest().is_null() && !b.currentTarget().is_null() && this.CanMove() { b.SetTarget(IUsable::NULL); } }
    if all().iter().any(|t| touch::owned(t)) { touch::yield_pet(hud); }
} }

// ---- how fast, how far, how big

fn scale(p: PlayerControl, body: Rigidbody2D, owner: bool) {
    if !p.alive() || !body.alive() || now::data(p).is_none_or(|d| d.IsDead()) || owner && !p.CanMove() { return; }
    let id = p.PlayerId();
    let mut m = 1.0;
    let mut reverse = false;
    for t in all() {
        let list = t.running_of(id);
        m *= speed(&list, t.flavor.avalanche_slow(id)) * t.stuck(id) * t.flavor.slow(id);
        // twice the wrong way round is not the right one: the first box that wants it does it
        reverse |= t.turned(&list) && boxes::all().iter().find(|b| b.reversed(id)).is_none_or(|b| b.kind() == t.kind());
    }
    if owner && reverse { body.set_velocity(body.velocity() * -1.0); }
    if (m - 1.0).abs() >= 1e-4 { body.set_velocity(body.velocity() * m); }
}
fn moves_something() -> bool { all().iter().any(|t| t.busy() || t.anybody_stuck()) }
patch! { OWN = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); when { any() } postfix { if moves_something() && now::mine(this) { scale(this.myPlayer(), this.body(), true); } } }
patch! { OTHERS = CustomNetworkTransform::M_FixedUpdate, (this: CustomNetworkTransform); when { any() } postfix { if moves_something() && !now::mine(this) { scale(this.myPlayer(), this.body(), false); } } }

patch! { VISION = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (radius: f32); when { any() } postfix @BELOW {
    if !running() || !player.alive() || player.IsDead() || !this.alive() { return; }
    let id = player.PlayerId();
    for t in all() {
        let (m, dark) = vision(&t.running_of(id));
        if m != 1.0 { radius *= m; }
        if dark { radius = radius.min(this.MinLightRadius() * 0.6); }
    }
} }

patch! { SIZE = PlayerControl::M_FixedUpdate, (this: PlayerControl); when { any() } postfix @VERY_LOW {
    if !running() || !this.alive() { return; }
    let id = this.PlayerId();
    let f: f32 = boxes::all().iter().map(|b| b.size(id)).product();
    if f == 1.0 { return; }
    if guard(|| tor::Camouflager::camouflageTimer() > 0.0 || Helpers::MushroomSabotageActive()).unwrap_or(false) { return; }
    if Mini::mini().live().is_some_and(|m| m.PlayerId() == id) { return; }
    let s = 0.7 * f;
    this.transform().set_localScale(v3(s, s, 1.0));
    if let Some(c) = this.Collider().live().filter(|c| c.is::<CircleCollider2D>()) { c.cast::<CircleCollider2D>().set_radius(Mini::defaultColliderRadius * 0.7 / s); }
} }

// ---- kills

patch_tor! { ATTEMPT = Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, block_rewind: bool, ignore_blank: bool, ignore_dead: bool, ignore_medic: bool) -> (result: MurderAttemptResult); when { any() } postfix {
    if !running() || result != MurderAttemptResult::PerformKill || !killer.alive() || !target.alive() || killer.PlayerId() == target.PlayerId() { return; }
    if boxes::all().iter().any(|b| b.blocks_kill(killer)) { result = MurderAttemptResult::SuppressKill; return; }
    for t in all() {
        if let Some(a) = t.shield_for(killer, target) { t.use_shield(target, a); result = MurderAttemptResult::BlankKill; return; }
    }
} }
/// Fallback on the game's kill button: the patch on the kill check of The Other Roles can get lost (`common::kill_check`).
fn click(b: KillButton) {
    if !running() || !crate::kill_gate::click_counts(b) { return; }
    let Some(me) = now::me() else { return };
    let target = b.currentTarget();
    if !target.alive() { return; }
    if boxes::all().iter().any(|b| b.blocks_kill(me)) { return b.set_currentTarget(PlayerControl::NULL); }
    let Some((t, a)) = all().iter().find_map(|t| t.shield_for(me, target).map(|a| (*t, a))) else { return };
    // the patch on the kill check comes after TOR's own answer: with it in place this fallback has nothing to do
    kill_check::ensure("the treat shields (kill button)", false);
    if !kill_check::lost() { return; }
    // Medic, first kill shield, blank ...: TOR stops this kill itself and tells whom it has to
    if crate::kill_gate::tor_stops_kill(me, target) { return; }
    t.use_shield(target, a);
    b.set_currentTarget(PlayerControl::NULL);
    me.SetKillTimer(GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown());
}
patch! { CLICK = KillButton::M_DoClick, (this: KillButton); when { any() } prefix @FIRST { click(this); Run } }

// ---- butter fingers

patch! { TASKS = Console::M_CanUse, (this: Console, pc: NetworkedPlayerInfo, can_use: *mut bool, could_use: *mut bool) -> (result: f32); when { any() } postfix {
    if !running() || !pc.alive() || !pc.Object().alive() || unsafe { !*could_use } { return; }
    let id = pc.PlayerId();
    if !all().iter().any(|t| t.get(id, Fx::Butterfingers).is_some_and(|a| !a.imp)) { return; }
    let task = this.FindTask(pc.Object());
    if task.is_null() || !task.is::<NormalPlayerTask>() { return; }
    unsafe { *can_use = false; *could_use = false; }
    result = f32::MAX;
} }
patch! { VENT = Vent::M_CanUse, (this: Vent, pc: NetworkedPlayerInfo, can_use: *mut bool, could_use: *mut bool) -> (result: f32); when { any() } postfix {
    if !running() || !pc.alive() || !pc.Object().alive() { return; }
    let p = pc.Object();
    let id = pc.PlayerId();
    // the butter fingers of an impostor: no vent
    if !p.inVent() && all().iter().any(|t| t.get(id, Fx::Butterfingers).is_some_and(|a| a.imp)) {
        unsafe { *can_use = false; *could_use = false; }
        result = f32::MAX;
        return;
    }
    // Vent Mint of a crewmate: one trip
    if pc.IsDead() || unsafe { *could_use } { return; }
    let Some(a) = all().iter().find_map(|t| t.get(id, Fx::VentMint)) else { return };
    if a.imp || a.entered && !p.inVent() || this.name().to_string().starts_with("JackInTheBoxVent_") { return; }
    let could = p.CanMove() || p.inVent();
    let collider = p.Collider();
    let (center, at) = (collider.bounds().center.xy(), this.transform().position().xy());
    let d = (center - at).magnitude();
    unsafe {
        *could_use = could;
        *can_use = could && d <= this.UsableDistance() && !PhysicsHelpers::AnythingBetween_Collider2D_Vector2_Vector2_Int32_Boolean(collider, center, at, Constants::ShipOnlyMask(), false);
    }
    result = d;
} }
// somebody else's linked pair of vents stays closed
patch! { MOVE = Vent::M_TryMoveToVent, (this: Vent, other: Vent, error: *mut Str) -> (result: bool); when { any() } prefix {
    if !now::me().is_some_and(|me| all().iter().any(|t| t.foreign_link(this, other, me.PlayerId()))) { return Run; }
    result = false;
    Skip
} }

// ---- words in the task panel

patch! { PANEL = TaskPanelBehaviour::M_SetTaskText, (this: TaskPanelBehaviour, text: Str); when { any() } prefix {
    if let Some(line) = all().iter().find_map(|t| t.fake_task_line()) { text = Str::new(&format!("{line}\n{text}")); }
    Run
} }

// ---- Sticky Toffee

patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); when { any() } postfix {
    if !this.alive() || !target.alive() || this.PlayerId() == target.PlayerId() || !now::data(target).is_some_and(|d| d.IsDead()) { return; }
    each(|t| t.stick(this, target));
} }

// ---- the vote of Double Dip

patch_tor! { VOTES = Votes::M_CalculateVotes, (hud: MeetingHud) -> (result: tor::Dict_u8_i32); when { any() } postfix {
    each(|t| plus::double_votes(t, hud, &result));
} }
patch! { RESULTS = MeetingHud::M_PopulateResults, (this: MeetingHud, states: Arr<MeetingHud_VoterState>); when { any() } postfix @LAST {
    each(|t| plus::double_icons(t, this, states));
} }

// ---- a new menu: nobody wears the earmuffs any more

patch! { ENDS = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); when { any() } prefix { each(super::fx::unmute); Run } }
patch! { MAIN_MENU = MainMenuManager::M_Start, (this: MainMenuManager); when { any() } postfix { each(super::fx::unmute); } }
