//! Kills that do not run through the kill button of the game (claws, sweets, demons): what The Other Roles would say to them.
use crate::prelude::*;
use tor::{Hunted, Medic, Mini, Pursuer, RoleId, RoleInfo, TORMapOptions, TimeMaster, TransportationToolPatches};

/// How much farther away than for the player himself something may be on the computer of the host: message and walking.
pub const NET_SLACK: f32 = 2.5;
fn same(a: PlayerControl, b: PlayerControl) -> bool { a.alive() && b.alive() && a.PlayerId() == b.PlayerId() }

/// The click on the kill button would do something right now.
pub fn click_counts(b: KillButton) -> bool {
    let Some(me) = now::me() else { return false };
    if !b.alive() || now::my_data().is_none_or(|d| d.IsDead()) || !me.CanMove() { return false; }
    b.isActiveAndEnabled() && !b.isCoolingDown() && b.currentTarget().alive() && !tor::TheOtherRoles_Deputy::handcuffedPlayers().to_vec().contains(&me.PlayerId())
}
/// A shield, a blank, a clock: The Other Roles would not let this kill happen.
pub fn tor_stops_kill(killer: PlayerControl, target: PlayerControl) -> bool {
    if !killer.alive() || !target.alive() { return true; }
    guard(|| {
        TORMapOptions::shieldFirstKill() && same(TORMapOptions::firstKillPlayer(), target)
            || Pursuer::blankedList().to_vec().into_iter().any(|p| same(p, killer))
            || same(Medic::shielded(), target)
            || same(Mini::mini(), target) && !Mini::isGrownUp()
            || TimeMaster::shieldActive() && same(TimeMaster::timeMaster(), target)
            || Hunted::timeshieldActive().to_vec().contains(&target.PlayerId())
            || TransportationToolPatches::isUsingTransportation(target)
    }).unwrap_or(false)
}
/// Could this player have killed at all? Impostors, neutral ones, the Sheriff, crewmates with a role that borrows the number of Crewmate (the
/// Hunter and others of our mods).
pub fn may_kill(p: PlayerControl) -> bool {
    let Some(d) = now::data(p) else { return false };
    guard(|| d.Role().live().is_some_and(|r| r.IsImpostor()) || RoleInfo::getRoleInfoForPlayer(p, false).to_vec().iter().any(|r| {
        !r.is_null() && (r.isNeutral() || r.roleId() == RoleId::Sheriff || r.roleId() == RoleId::Crewmate && !r.same(&RoleInfo::crewmate()))
    })).unwrap_or(true)
}
/// He was close enough, as far as the host can know.
pub fn near(p: PlayerControl, at: Vector2, reach: f32) -> bool { p.alive() && (p.GetTruePosition() - at).magnitude() <= reach + NET_SLACK }
