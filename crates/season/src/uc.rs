//! Unknown's Collection as the two mods need it. In this DLL it answers through `common::collection`; the one in C# is asked by the names of its
//! classes. Nobody there: nobody has a role and nothing happens.
//!
//! Roles that are dealt, drafted and guessed like those of the Collection:
//! ```ignore
//! static XENO: uc::Role = uc::Role { key: "xenomorph", name: "Xenomorph", team: Team::Neutral, module: 235, draft: 228, rate: &options::XENO, .. };
//! XENO.open();                                     // once, after its options exist
//! ```
use crate::prelude::*;
use common::collection as here;
pub use common::collection::Team;
use std::cell::OnceCell;
use tor::RoleInfo;

/// It runs in C#: its classes have to be asked.
fn there() -> bool { !here::here() && host::api().is_some() && !il2::own::active() && il2_there() }
fn il2_there() -> bool { static T: MainCell<Cell<Option<bool>>> = MainCell::new(Cell::new(None)); T.get().unwrap_or_else(|| { let t = guard(|| thunk!("sget|UnknownsCollection.UCLocalization|ActiveCode" => Str)).is_ok(); T.set(Some(t)); t }) }
macro_rules! ask { ($else:expr; $($thunk:tt)*) => { if there() { guard(|| thunk!($($thunk)*)).unwrap_or($else) } else { $else } }; }

/// Everybody in the lobby has the same build of it.
pub fn everyone() -> bool { if here::here() { here::everyone() } else { ask!(true; "call|UnknownsCollection.TeslaVersionHandshake|EveryoneHasMod" => bool) } }
/// The Role Draft hands out the roles of this lobby: nobody rolls them.
pub fn draft_runs() -> bool { if here::here() { here::draft_runs() } else { ask!(false; "call|UnknownsCollection.UCRoleDraft|DraftWillRun" => bool) } }
/// He has a role of the Collection or one of ours.
pub fn claimed(player: u8) -> bool { if here::here() { here::claimed(player) } else { ask!(false; "call|UnknownsCollection.UCPromotion|IsClaimed" => bool, player => u8) } }
/// He has one from now on; he sees the reveal unless it is `quiet`.
pub fn claim(player: u8, quiet: bool) { if here::here() { here::call(&format!("claim\t{player}\t{}", quiet as u8)); } else { ask!((); "call|UnknownsCollection.UCPromotion|Claim" => (), player => u8, quiet => bool) } }
pub fn alive(p: PlayerControl) -> bool { common::net::alive(p) }
pub fn lover(p: PlayerControl) -> bool { if here::here() { here::about(1, p) } else { ask!(false; "call|UnknownsCollection.UCPromotion|IsLover" => bool, p => PlayerControl) } }
/// Alive, a crewmate and nothing else: he may get a role.
pub fn plain_crewmate(p: PlayerControl) -> bool { if here::here() { here::about(2, p) } else { ask!(false; "call|UnknownsCollection.UCPromotion|IsPlainCrewmate" => bool, p => PlayerControl) } }
/// He has a modifier of any mod.
pub fn has_modifier(p: PlayerControl) -> bool { if here::here() { here::about(3, p) } else { ask!(false; "call|UnknownsCollection.UCPromotion|HasAnyModifier" => bool, p => PlayerControl) } }
/// The Collection dresses him right now (beast, costume of the Hunter, Skinwalker): two that dress one player would fight.
pub fn dressed(p: PlayerControl) -> bool {
    if !p.alive() { return false; }
    if here::here() { return here::about(4, p) || here::beast().is_some_and(|b| b.same(p)) || here::call(&format!("hunter_skin\t{}", p.PlayerId())) == "1"; }
    ask!(false; "call|UnknownsCollection.Skinwalker|IsDisguised" => bool, p => PlayerControl)
        || ask!(false; "sget|UnknownsCollection.Werewolf|wolfForm" => bool) && ask!(PlayerControl::NULL; "sget|UnknownsCollection.Werewolf|werewolf" => PlayerControl).same(p)
        || ask!(false; "sget|UnknownsCollection.HunterFx|SkinAttached" => bool) && ask!(PlayerControl::NULL; "sget|UnknownsCollection.Hunter|hunter" => PlayerControl).same(p)
}
/// The Werewolf is the beast.
pub fn beast() -> bool { if here::here() { here::beast().is_some() } else { ask!(false; "sget|UnknownsCollection.Werewolf|active" => bool) && ask!(false; "sget|UnknownsCollection.Werewolf|wolfForm" => bool) } }
/// He stays it longer, by this part of the time that is set. False: he is none.
pub fn beast_longer(part: f32) -> bool {
    if here::here() { return here::call(&format!("beast_longer\t{part}")) == "1"; }
    if !beast() { return false; }
    let lasts = ask!(tor::CustomOption(Managed::NULL); "sget|UnknownsCollection.Werewolf|FormDuration" => tor::CustomOption).some().map_or(12.0, |o| o.getFloat());
    let end = ask!(0.0; "sget|UnknownsCollection.Werewolf|formEndTime" => f32);
    ask!((); "sset|UnknownsCollection.Werewolf|formEndTime" => (), end + lasts * part => f32);
    true
}
/// The living Pelican.
pub fn pelican() -> Option<PlayerControl> { if here::here() { here::holder("pelican") } else { ask!(PlayerControl::NULL; "sget|UnknownsCollection.Pelican|pelican" => PlayerControl).live() }.filter(|p| alive(*p)) }
/// The Void has its own picture over everything.
pub fn void_scene() -> bool { host::data("UnknownsCollection.VoidScene").as_bool() }
/// The effect of "you have a role now".
pub fn reveal() { if here::here() { here::call("reveal"); } else { ask!((); "call|UnknownsCollection.UCRevealFx|PlayReveal" => ()) } }
/// Host: a new list of tasks for one player, by the numbers of the map. False: it could not be sent.
pub fn set_tasks(player: u8, tasks: &[u8]) -> bool {
    let l = tasks.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(",");
    if here::here() { return here::call(&format!("tasks\t{player}\t{l}")) == "1"; }
    ask!(false; "call|UnknownsCollection.PlayerTuning|SendSetTasks" => bool, player => u8, &bytes_net(tasks) => &Managed)
}
/// Host: he does these again because his list was built anew; that is no progress to others.
pub fn expect_again(player: u8, ids: &[u32]) {
    if here::here() { here::call(&format!("expect\t{player}\t{}", ids.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(","))); return; }
    if !there() { return; }
    let l = thunk!("new|System.Collections.Generic.List{uint}|" => Managed);
    for i in ids { thunk!("call|System.Collections.Generic.List{uint}|Add" => (), &l => &Managed, *i as i32 => i32); }
    ask!((); "call|UnknownsCollection.UCTaskCount|ExpectRecomplete" => (), player => u8, &l => &Managed)
}
fn bytes_net(l: &[u8]) -> Managed {
    let x = thunk!("new|System.Collections.Generic.List{byte}|" => Managed);
    for b in l { thunk!("call|System.Collections.Generic.List{byte}|Add" => (), &x => &Managed, *b => u8); }
    thunk!("call|System.Collections.Generic.List{byte}|ToArray" => Managed, &x => &Managed)
}
/// Takes his tasks out of the total, once per recount. In a postfix on `GameData.RecomputeTaskCounts`.
pub fn subtract(all: GameData, of: NetworkedPlayerInfo) { if here::here() { here::subtract(all, of) } else { ask!((); "call|UnknownsCollection.UCTaskCount|Subtract" => (), all => GameData, of => NetworkedPlayerInfo) } }
/// Is the entry on the end screen this player? It has no number: name and colour together.
pub fn same_winner(entry: CachedPlayerData, player: NetworkedPlayerInfo) -> bool {
    if entry.is_null() || !player.alive() || entry.PlayerName().to_string() != player.PlayerName().to_string() { return false; }
    let o = player.DefaultOutfit();
    o.is_null() || entry.ColorId() == o.ColorId()
}
/// The id of a hat of ours as the game knows it: "Halloween Freddy" is "hat_Halloween_Freddy".
pub fn hat_id(name: &str) -> String { format!("hat_{}", name.replace(' ', "_")) }

// ---- what we tell the Collection

/// A thing is switched on for which everybody needs the Collection: it then checks who has it.
pub fn needs(on: fn() -> bool) { NEEDS.borrow_mut().push(on); here::add_need(on); }
static NEEDS: MainCell<RefCell<Vec<fn() -> bool>>> = MainCell::new(RefCell::new(Vec::new()));
/// A game mode in which nobody gets a role runs while this says yes (Zombie Outbreak): no picks, no draft of the Collection.
pub fn no_roles_while(on: fn() -> bool) { NO_ROLES.set(Some(on)); here::slot::no_roles.set(Some(|| NO_ROLES.get().is_some_and(|f| f()))); }
static NO_ROLES: MainCell<Cell<Option<fn() -> bool>>> = MainCell::new(Cell::new(None));
fn no_roles() -> bool { NO_ROLES.get().is_some_and(|f| f()) }

/// A role of ours. `Team::Modifier`: only counts as a modifier, it stands neither in the draft nor in the grid of the Guesser.
pub struct Role {
    /// "xenomorph", English name, colour, the sentence of the intro and the short one of the list. The game shows them in English like those of the Collection in C#.
    pub key: &'static str, pub name: &'static str, pub color: Color, pub intro: &'static str, pub short: &'static str,
    pub team: Team, pub module: u8,
    pub holder: fn() -> Option<PlayerControl>,
    pub rate: &'static Opt, pub min: Option<&'static Opt>,
    /// Can it exist beside the other roles of this round?
    pub gate: fn() -> bool,
    /// Everybody has our mod: `|| SEASON.ready()`.
    pub ready: fn() -> bool,
    /// Its number in the draft, 0: none. Called on every client when a player took it.
    pub draft: u8, pub take: fn(u8),
    pub made: Made,
}
/// `made: Made::NEW`
pub struct Made([MainCell<OnceCell<RoleInfo>>; 2]);
impl Made { pub const NEW: Made = Made([const { MainCell::new(OnceCell::new()) }; 2]); }
static ROLES: MainCell<RefCell<Vec<&'static Role>>> = MainCell::new(RefCell::new(Vec::new()));

impl Role {
    pub fn open(&'static self) { ROLES.borrow_mut().push(self); here::add_guest(self); }
    fn make(&self, number: tor::RoleId) -> RoleInfo { RoleInfo::new(self.name, self.color, self.intro, self.short, number, self.team == Team::Neutral, self.team == Team::Modifier) }
    /// Its entry in the lists of The Other Roles, always the same one.
    pub fn info(&self) -> RoleInfo { self.made.0[0].get_or_init(|| self.make(if self.team == Team::Impostor { tor::RoleId::Impostor } else { tor::RoleId::Crewmate })).clone() }
    fn draft_info(&self) -> RoleInfo { self.made.0[1].get_or_init(|| self.make(tor::RoleId(self.draft as _))).clone() }
    pub fn on(&self) -> bool { self.rate.sel() > 0 }
    fn may_exist(&self) -> bool { self.min.is_none_or(|m| players() as f32 >= m.num()) && guard(self.gate).unwrap_or(false) }
    /// Host, after the intro: the dice say yes and the lobby is big enough. What is left is to choose a player. `neutral_slot_free` counts for neutral ones.
    pub fn rolled(&self) -> bool {
        if !now::am_host() || no_roles() || draft_runs() || !self.on() || !(self.ready)() || !self.may_exist() { return false; }
        if self.team == Team::Neutral && !neutral_slot_free() { return false; }
        chance(self.rate.sel() as f32 / 10.0)
    }
}
impl here::Guest for Role {
    fn key(&self) -> &'static str { self.key }
    fn team(&self) -> Team { self.team }
    fn module(&self) -> u8 { self.module }
    fn info(&self) -> RoleInfo { Role::info(self) }
    fn holder(&self) -> Option<PlayerControl> { (self.holder)() }
    fn on(&self) -> bool { Role::on(self) }
    fn guess(&self) -> bool { Role::on(self) && (self.ready)() }
    fn draft(&self) -> u8 { self.draft }
    fn draft_info(&self) -> RoleInfo { Role::draft_info(self) }
    fn chance(&self) -> i32 { if draft_runs() && everyone() && (self.ready)() && self.may_exist() { self.rate.sel() } else { 0 } }
    fn take(&self, player: u8) { (self.take)(player) }
}
/// Host only: a player just lost his role, for whatever reason ("Eraser", "Sidekick", ..). Without the Collection, or with an old one, only the
/// Eraser of The Other Roles is heard.
pub fn on_lost(f: fn(u8, &str)) { LOST.borrow_mut().push(f); }
static LOST: MainCell<RefCell<Vec<fn(u8, &str)>>> = MainCell::new(RefCell::new(Vec::new()));
fn lost(player: u8, cause: &str) { let l = LOST.borrow().clone(); for f in l { f(player, cause); } }
on_load! { here::on_lost(lost); }
patch_tor! { TAKEN = "UnknownsCollection.UCRoleLoss|Raise|byte,UnknownsCollection.UCRoleLoss+Cause", (player: u8, cause: u8); when { hang() } postfix { lost(player, ["Sidekick", "Eraser", "Mixer", "Shifter"].get(cause as usize).copied().unwrap_or("?")); } }
/// True this often: 0.3 is three times out of ten.
pub fn chance(p: f32) -> bool { Random::value() < p }
/// One of them, by chance.
pub fn choose<T: Clone>(l: &[T]) -> Option<T> { if l.is_empty() { None } else { Some(l[Random::Range_Int32_Int32(0, l.len() as i32) as usize].clone()) } }
/// Everybody who is connected.
pub fn players() -> usize { now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).count() }
/// "Maximum Neutral Roles" of The Other Roles counts all of them, whichever mod they come from.
pub fn neutral_slot_free() -> bool {
    let most = tor::CustomOptionHolder::neutralRolesCountMax().getSelection();
    let n = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected()) && RoleInfo::getRoleInfoForPlayer(*p, false).to_vec().iter().any(|r| !r.is_null() && r.isNeutral())).count();
    (n as i32) < most
}

// ---- the same for the Collection in C#: our entries hang in its lists. Its classes in our loader (Collection in Rust, other mods in C#) need none of it.

fn hang() -> bool { crate::any() && there() }
fn add_after(all: &Managed, e: &Managed) { thunk!("call|System.Collections.IList|Add" => i32, all => &Managed, e => &Managed); }
static FILLED: MainCell<RefCell<Managed>> = MainCell::new(RefCell::new(Managed::NULL));
patch_tor! { DRAFT = "UnknownsCollection.UCRoleDraft|Entries|", () -> (result: Managed); when { hang() } postfix {
    if result.is_null() || FILLED.borrow().same(&result) { return; }
    *FILLED.borrow_mut() = result.clone();
    // it looks there which ones are neutral
    let neutral = guard(|| thunk!("sget|UnknownsCollection.UCRoleDraft|NeutralEntries" => Managed)).unwrap_or(Managed::NULL);
    if !neutral.is_null() { for r in ROLES.borrow().iter().filter(|r| r.team == Team::Neutral) { thunk!("call|System.Collections.Generic.HashSet{string}|Add" => bool, &neutral => &Managed, Str::new(r.name) => Str); } }
    let l = ROLES.borrow().clone();
    for r in l.into_iter().filter(|r| r.draft != 0) {
        let rate = net_fn!("System.Func{TheOtherRoles.CustomOption}", | | -> Managed { r.rate.opt().0.clone() });
        let min = net_fn!("System.Func{TheOtherRoles.CustomOption}", | | -> Managed { r.min.map_or(Managed::NULL, |m| m.opt().0.clone()) });
        let mark = net_fn!("System.Action{byte}", |player: u8| { (r.take)(player) });
        let gate = net_fn!("System.Func{bool}", | | -> bool { (r.gate)() });
        let e = thunk!("call|UnknownsCollection.UCRoleDraft|Make" => Managed, r.draft => u8, Str::new(r.name) => Str, r.color => Color, Str::new(r.intro) => Str, (r.team == Team::Impostor) => bool, &rate => &Managed, &min => &Managed, &mark => &Managed, &gate => &Managed);
        add_after(&result, &e);
    }
} }
patch_tor! { GRID = "UnknownsCollection.UCGuesser|Sync|bool", (add: bool); when { hang() } postfix {
    let l = ROLES.borrow().clone();
    for r in l.into_iter().filter(|r| r.team != Team::Modifier) {
        let after = if r.team == Team::Impostor { RoleInfo::impostor() } else { RoleInfo::crewmate() };
        thunk!("call|UnknownsCollection.UCGuesser|SetEntry" => (), &r.info() => &RoleInfo, add && r.on() && (r.ready)() => bool, &after => &RoleInfo);
    }
} }
patch_tor! { INFOS = "UnknownsCollection.UCGuesser|AllInfos|", () -> (result: Managed); when { hang() } postfix {
    if result.is_null() { return; }
    let l = thunk!("new|System.Collections.Generic.List{TheOtherRoles.RoleInfo}|System.Collections.Generic.IEnumerable{TheOtherRoles.RoleInfo}" => Managed, &result => &Managed);
    let roles = ROLES.borrow().clone();
    for r in roles.into_iter().filter(|r| r.team != Team::Modifier) { add_after(&l, &r.info().0); }
    result = thunk!("call|System.Collections.Generic.List{TheOtherRoles.RoleInfo}|ToArray" => Managed, &l => &Managed);
} }
patch_tor! { ENABLED = "UnknownsCollection.TeslaVersionHandshake|AnyUCRoleEnabled|", () -> (result: bool); when { hang() } postfix {
    if !result { let l = NEEDS.borrow().clone(); result = ROLES.borrow().iter().any(|r| r.on()) || l.into_iter().any(|f| f()); }
} }
patch_tor! { MODIFIER = "UnknownsCollection.UCPromotion|HasAnyModifier|PlayerControl", (p: PlayerControl) -> (result: bool); when { hang() } postfix {
    if !result { let l = ROLES.borrow().clone(); result = l.into_iter().any(|r| r.team == Team::Modifier && (r.holder)().is_some_and(|h| h.same(p))); }
} }
patch_tor! { PICKS = "UnknownsCollection.UCPromotion|RunPicks|", (); when { hang() } prefix { if no_roles() { Skip } else { Run } } }
patch_tor! { DRAFTS = "UnknownsCollection.UCRoleDraft|DraftWillRun|", () -> (result: bool); when { hang() } prefix { if no_roles() { result = false; Skip } else { Run } } }

il2::on_test! {
    // guests: the roles we have told the Collection, and what it answers about a player
    "guests" => |a| {
        let p = a.first().and_then(|i| i.parse().ok()).and_then(now::player).or_else(now::me);
        let l = ROLES.borrow().iter().map(|r| format!("{} on {} exists {} holder {:?}", r.key, r.on(), r.may_exist(), (r.holder)().map(|p| p.PlayerId()))).collect::<Vec<_>>().join(", ");
        format!("[{l}] here {} there {} everyone {} draft {} {:?}", here::here(), there(), everyone(), draft_runs(), p.map(|p| (p.PlayerId(), claimed(p.PlayerId()), lover(p), plain_crewmate(p), has_modifier(p), dressed(p))))
    };
}
