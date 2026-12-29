//! What the two game modes share (C# `HalloweenModeRules`): no meetings, no sabotage, their own end of the round, a line on the HUD.
use crate::shared::*;
use crate::{survivor, zombie};

/// A mode of ours runs.
pub(crate) fn locked() -> bool { zombie::runs() || survivor::runs() }
/// HalloweenModeRules.MayVent for other parts.
pub(crate) fn may_vent(player: u8) -> bool {
    if !locked() { return true; }
    !survivor::runs() && now::player(player).is_some_and(zombie::may_vent)
}
/// The end of the round that a mode itself calls: the guards let it through.
static ALLOW: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
pub(crate) fn allowed() -> bool { ALLOW.get() }
/// The server has ended the round, OnGameEnd is still to come: the modes keep their state until it has read it.
/// (The C# version resets here and then loses its own end screen.)
pub(crate) fn ending() -> bool { now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Ended) }
static FREEPLAY: MainCell<Cell<(f32, i32)>> = MainCell::new(Cell::new((-1.0, 0)));

pub(crate) fn end_round(reason: GameOverReason) {
    SEASON.info(format!("[HalloweenModes] ending the round: {}", reason.0));
    ALLOW.set(true);
    if let Some(m) = GameManager::Instance().live() { SEASON.step("HalloweenModes/end", || m.RpcEndGame(reason, false)); }
    ALLOW.set(false);
    // freeplay has nobody who answers
    if now::free_play() { FREEPLAY.set((engine::real_time() + 2.0, reason.0)); }
}
every_frame! { FREEPLAY_END @8; while { FREEPLAY.get().0 >= 0.0 } {
    let (at, reason) = FREEPLAY.get();
    if engine::real_time() < at { return; }
    FREEPLAY.set((-1.0, 0));
    if !now::ship() { return; }
    SEASON.info(format!("[HalloweenModes] freeplay: playing the end locally ({reason})"));
    if let Some(c) = now::client() { SEASON.step("HalloweenModes/freeplay", || c.OnGameEnd(EndGameResult::new(GameOverReason(reason), false, Obj::NULL, Obj::NULL, Obj::NULL))); }
} }
pub(crate) fn set_win_condition(n: i32) { tor::AdditionalTempData::set_winCondition(tor::WinCondition(n)) }
pub(crate) fn win_condition() -> i32 { tor::AdditionalTempData::winCondition().0 }

/// A line below "Victory" (HalloweenModeRules.BonusText).
pub(crate) fn banner(s: EndGameManager, text: &str, color: Color) {
    let Some(win) = s.WinText().live() else { return };
    let t = game::instantiate_free(win);
    let at = win.transform().position();
    t.transform().set_position(v3(at.x, at.y - 0.5, at.z));
    t.transform().set_localScale(v3(0.7, 0.7, 1.0));
    t.set_text(text);
    t.set_color(color);
}
/// The bar behind it in the same colour.
pub(crate) fn tint_bar(s: EndGameManager, color: Color) {
    if let Some(m) = s.BackgroundBar().live().and_then(|r| r.material().live()) { m.SetColor("_Color", color); }
}

static LINE: MainCell<(Held<TextMeshPro>, RefCell<String>)> = MainCell::new((Held::new(TextMeshPro::NULL), RefCell::new(String::new())));
/// The line of the mode on the HUD. "" hides it.
pub(crate) fn hud_line(text: &str) {
    let Some(hud) = now::hud() else { return };
    if text.is_empty() {
        if let Some(t) = LINE.0.get().live() { if engine::active_self(t.gameObject()) { t.gameObject().SetActive(false); } }
        return;
    }
    let t = match LINE.0.get().live() {
        Some(t) => t,
        None => {
            let Some(source) = hud.KillButton().live().and_then(|k| k.cooldownTimerText().live()) else { return };
            let t = game::instantiate(source, hud.transform());
            t.gameObject().set_name("HalloweenModeLine");
            t.set_enableWordWrapping(false);
            t.set_alignment(TextAlignmentOptions::Center);
            t.transform().set_localScale(Vector3::ONE * 0.45);
            t.transform().set_localPosition(v3(0.9, 2.2, -50.0));
            LINE.0.set(t);
            LINE.1.borrow_mut().clear();
            t
        }
    };
    if !engine::active_self(t.gameObject()) { t.gameObject().SetActive(true); }
    if *LINE.1.borrow() != text { *LINE.1.borrow_mut() = text.into(); t.set_text(text); }
}
pub(crate) fn hud_line_shown() -> String { LINE.0.get().live().filter(|t| engine::active_self(t.gameObject())).map_or(String::new(), |t| t.text().to_string()) }
pub(crate) fn clear_hud() {
    if let Some(t) = LINE.0.get().live() { UObject::Destroy(t.gameObject()); }
    LINE.0.set(TextMeshPro::NULL);
}
/// m:ss, rounded up.
pub(crate) fn clock(seconds: f32) -> String { let s = (seconds.ceil() as i32).max(0); format!("{}:{:02}", s / 60, s % 60) }
pub(crate) fn chat(text: &str) {
    let (Some(me), Some(chat)) = (now::me(), now::hud().and_then(|h| h.Chat().live())) else { return };
    chat.AddChat(me, text, true);
}

/// The vent rule of the game, for a player who would have none.
///
/// # Safety
/// `can` and `could` are the two outputs of `Vent.CanUse`.
pub(crate) unsafe fn allow_vent(v: Vent, who: NetworkedPlayerInfo, distance: &mut f32, can: *mut bool, could: *mut bool) {
    if *could || !v.alive() || !who.alive() || who.IsDead() { return; }
    let Some(o) = who.Object().live() else { return };
    if v.name().to_string().starts_with("JackInTheBoxVent_") { return; }
    *could = o.CanMove() || o.inVent();
    let Some(collider) = o.Collider().live() else { return };
    let (center, at) = (collider.bounds().center, v.transform().position());
    let (center, at) = (v2(center.x, center.y), v2(at.x, at.y));
    let d = (center - at).magnitude();
    *can = *could && d <= v.UsableDistance() && !PhysicsHelpers::AnythingBetween_Collider2D_Vector2_Vector2_Int32_Boolean(collider, center, at, Constants::ShipOnlyMask(), false);
    *distance = d;
}

// ---- no meetings, no reports, no sabotage

patch! { ASKS = PlayerControl::M_CmdReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { locked() } prefix @FIRST { Skip } }
patch! { REPORTS = PlayerControl::M_ReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { locked() } prefix @FIRST { Skip } }
patch! { REPORT_BUTTON = ReportButton::M_DoClick, (this: ReportButton); while { locked() } prefix { Skip } }
patch! { EMERGENCY = EmergencyMinigame::M_Update, (this: EmergencyMinigame); while { locked() } postfix {
    this.StatusText().set_text(say("Keine Meetings in diesem Modus.", "No meetings in this mode."));
    this.NumberText().set_text("");
    this.ClosedLid().gameObject().SetActive(true);
    this.OpenLid().gameObject().SetActive(false);
    this.set_ButtonActive(false);
} }
patch! { SABOTAGE = ShipStatus::M_RpcUpdateSystem, (this: ShipStatus, system: SystemTypes, what: u8); while { locked() } prefix { if system == SystemTypes::Sabotage { Skip } else { Run } } }
patch! { VENTS = Vent::M_CanUse, (this: Vent, who: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { locked() } postfix @LOW {
    if !who.alive() { return; }
    let Some(o) = who.Object().live() else { return };
    if !survivor::runs() && zombie::may_vent(o) { unsafe { allow_vent(this, who, &mut distance, can, could) }; return; }
    if o.inVent() { return; }
    unsafe { *can = false; *could = false; }
    distance = f32::MAX;
} }
// the dead of a Sole Survivor round do no more tasks
patch! { CONSOLES = Console::M_CanUse, (this: Console, who: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { survivor::runs() } postfix @LOW {
    if !who.alive() || !who.IsDead() { return; }
    unsafe { *can = false; *could = false; }
    distance = f32::MAX;
} }
