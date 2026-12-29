//! Deaths by something that is no player: what other mods write as cause ("Unknowns.DeathCause", a Func<byte, string>), and what the Medium hears.
//! ```ignore
//! cause::add(Cause { of: &SEASON, name: "Midnight Bonbon", hit: |id| ports::poisoned(id), says: &[("..", "..")] });    // English, German
//! ```
use crate::prelude::*;

pub struct Cause { pub of: &'static Season, pub name: &'static str, pub hit: fn(u8) -> bool, pub says: &'static [(&'static str, &'static str)] }
struct State { all: RefCell<Vec<&'static Cause>>, mine: RefCell<Managed>, before: RefCell<Managed>, busy: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { all: RefCell::new(Vec::new()), mine: RefCell::new(Managed::NULL), before: RefCell::new(Managed::NULL), busy: Cell::new(false) });
const SLOT: &str = "Unknowns.DeathCause";

pub fn add(c: &'static Cause) { S.all.borrow_mut().push(c); ensure(); }
fn found(id: u8) -> Option<&'static Cause> { let l = S.all.borrow().clone(); l.into_iter().find(|c| guard(|| (c.hit)(id)).unwrap_or(false)) }
/// Why he died, when it was one of these.
pub fn of(id: u8) -> Option<String> {
    if let Some(c) = found(id) { return Some(c.name.into()); }
    // another mod stood in the slot before us, and may have hung itself in front of us as well
    let before = S.before.borrow().clone();
    if before.is_null() || S.busy.replace(true) { return None; }
    let r = guard(|| { let s = thunk!("call|System.Func{byte,string}|Invoke" => Str, &before => &Managed, id => u8); if s.is_null() { None } else { Some(s.to_string()) } });
    S.busy.set(false);
    r.unwrap_or(None)
}
/// The slot has one place: whoever sets it later takes it over and asks the one before. Again with every round, a mod may just have replaced it.
pub fn ensure() {
    let there = host::data(SLOT);
    let mine = S.mine.borrow().clone();
    if !mine.is_null() && there.same(&mine) { return; }
    *S.before.borrow_mut() = if there.is("System.Func{byte,string}") { there } else { Managed::NULL };
    if mine.is_null() { *S.mine.borrow_mut() = net_fn!("System.Func{byte,string}", |id: u8| -> Str { of(id).map_or(Str::NULL, |t| Str::new(&t)) }); }
    host::set_data(SLOT, &S.mine.borrow());
}
patch! { ROUND = ShipStatus::M_Begin, (this: ShipStatus); when { crate::any() } postfix { if !S.all.borrow().is_empty() { ensure(); } } }
// Suicide is what the Medium knows here: the victim is his own killer.
patch_tor! { SOUL = tor::Medium::M_getInfo, (target: PlayerControl, killer: PlayerControl, reason: tor::DeadPlayer_CustomDeathReason) -> (result: Str); when { crate::any() } postfix {
    if !target.alive() || !killer.alive() || target.PlayerId() != killer.PlayerId() || result.is_null() { return; }
    let Some(c) = found(target.PlayerId()) else { return };
    let Some((en, german)) = crate::uc::choose(c.says) else { return };
    let old = result.to_string();
    let rest = old.find("\nWhen you asked").map_or("", |i| &old[i..]);
    result = Str::new(&format!("{}'s Soul:\n{}{rest}", common::people::name(target), say(german, en)));
} }

// ---- somebody whom one of these took is killed by himself, as far as the game knows

/// For a player whom something of ours killed: what stands behind his role instead of "killed by <himself>", with its colour. He gets no scene of the
/// game, no shield for the first victim in the next round, and as a Bait he does not report his own body.
/// `cause::doom(|id| poisoned(id).then(|| "<color=#B98CFF>Midnight Bonbon</color>".into()))`
pub fn doom(f: fn(u8) -> Option<String>) { DOOMS.borrow_mut().push(f) }
static DOOMS: MainCell<RefCell<Vec<fn(u8) -> Option<String>>>> = MainCell::new(RefCell::new(Vec::new()));
fn doomed(p: u8) -> Option<String> { let l = DOOMS.borrow().clone(); l.into_iter().find_map(|f| guard(|| f(p)).ok().flatten()) }
fn watched() -> bool { !DOOMS.borrow().is_empty() }
patch! { TAKEN = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); when { watched() } state (first: Option<String>);
    prefix @FIRST { if target.alive() && doomed(target.PlayerId()).is_some() { let n = tor::TORMapOptions::firstKillName(); first = Some(if n.is_null() { String::new() } else { n.to_string() }); } Run }
    postfix @LAST {
        if first.is_none() || !target.alive() || !this.alive() || this.PlayerId() != target.PlayerId() { return; }
        if first.as_deref() == Some("") { tor::TORMapOptions::set_firstKillName(""); }
        let baits = tor::Bait::active();
        if !baits.is_null() { for (d, _) in baits.to_vec() { if !d.is_null() && d.player().live().is_some_and(|p| p.PlayerId() == target.PlayerId()) { baits.remove(&d); } } }
    }
}
// First: the scenes of the costumes keep quiet as well
patch! { SCENE = KillOverlay::M_ShowKillAnimation, (this: KillOverlay, killer: NetworkedPlayerInfo, victim: NetworkedPlayerInfo); when { watched() } prefix @FIRST {
    if killer.alive() && victim.alive() && killer.PlayerId() == victim.PlayerId() && doomed(victim.PlayerId()).is_some() { Skip } else { Run }
} }
patch_tor! { LINE = tor::RoleInfo::M_GetRolesString, (p: PlayerControl, colors: bool, modifiers: bool, quiet: bool) -> (result: Str); when { watched() } postfix {
    if result.is_null() || !p.alive() || !now::data(p).is_some_and(|d| d.IsDead()) { return; }
    let t = result.to_string();
    if let Some((before, _)) = t.split_once(" - killed by ") { if let Some(by) = doomed(p.PlayerId()) { result = Str::new(&format!("{before} - {by}")); } }
} }

il2::on_test! {
    // cause <player>: as another mod asks
    "cause" => |a| {
        let id: u8 = a.first().and_then(|i| i.parse().ok()).unwrap_or(0);
        let f = host::data(SLOT);
        let net = f.is("System.Func{byte,string}").then(|| { let s = thunk!("call|System.Func{byte,string}|Invoke" => Str, &f => &Managed, id => u8); if s.is_null() { "null".to_string() } else { s.to_string() } });
        format!("{:?} outside {net:?}", of(id))
    };
}
