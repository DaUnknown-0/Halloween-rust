//! Who in the lobby has the mod, in the same build, and whether his costumes are there. Module 244 (Halloween) and 246 (Cold Case), sub 0:
//! major, minor, build, revision, costumes; sub 1: the author wants everybody to read the online list of costumes again.
//!
//! While something is switched on that every client has to carry out and somebody lacks the mod, the host reads a warning and cannot start; the
//! button of `pause.rs` beside START is his way out.
//! ```ignore
//! SEASON.feature("Snowman Bodies", Switch::Option(&SNOWMEN));       // `on` and what switches it off, once per feature
//! if SEASON.ready() { .. }                                          // the Collection and this mod are everywhere: roles may be handed out
//! ```
use crate::net::Module;
use crate::pause::Switch;
use crate::prelude::*;
use common::handshake::Again;
use common::version::Version;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Peer { client: i32, version: Version, packs: bool }
pub struct Feature { pub name: &'static str, pub switch: Switch }
pub struct State {
    peers: MainCell<RefCell<Vec<Peer>>>, sent: MainCell<Cell<bool>>, told_packs: MainCell<Cell<bool>>, again: MainCell<Again>,
    packs: MainCell<Cell<bool>>, strict: MainCell<Cell<Option<fn() -> bool>>>, reload: MainCell<Cell<Option<fn(&str)>>>,
    pub(crate) features: MainCell<RefCell<Vec<&'static Feature>>>, module: MainCell<Cell<Option<&'static Module>>>,
    at: MainCell<Cell<f32>>, blockers: MainCell<RefCell<Vec<String>>>,
}
impl State {
    pub const fn new() -> Self {
        State { peers: MainCell::new(RefCell::new(Vec::new())), sent: MainCell::new(Cell::new(false)), told_packs: MainCell::new(Cell::new(false)), again: MainCell::new(Again::new()), packs: MainCell::new(Cell::new(false)),
            strict: MainCell::new(Cell::new(None)), reload: MainCell::new(Cell::new(None)), features: MainCell::new(RefCell::new(Vec::new())), module: MainCell::new(Cell::new(None)), at: MainCell::new(Cell::new(0.0)), blockers: MainCell::new(RefCell::new(Vec::new())) }
    }
}
const HELLO: u8 = 0;
const RELOAD: u8 = 1;
pub(crate) fn open(s: &'static Season) {
    let m: &'static Module = Box::leak(Box::new(Module::new(s, s.is.module, "Handshake")));
    m.open();
    m.on_range(HELLO..=RELOAD, receive);
    s.lobby.module.set(Some(m));
}
fn of_module() -> Option<&'static Season> { let id = common::rpc::module(); crate::all().into_iter().find(|s| s.is.module == id) }

fn receive(sub: u8, r: MessageReader, from: PlayerControl) {
    let Some(s) = of_module() else { return };
    let who = || if from.alive() { let n = common::people::name(from); if n.is_empty() { "?".into() } else { n } } else { "?".into() };
    if sub == RELOAD {
        if !crate::ff::is_author(from) { return s.warn(format!("[Handshake] costume reload request from {} ignored (not the mod author)", who())); }
        if let Some(f) = s.lobby.reload.get() { f(&format!("by {}", who())); }
        return;
    }
    let version = Version([(); 4].map(|_| r.ReadByte() as i32));
    let packs = r.ReadBoolean();
    if !from.alive() { return; }
    let p = Peer { client: from.OwnerId(), version, packs };
    let mut l = s.lobby.peers.borrow_mut();
    let news = !l.contains(&p);
    l.retain(|x| x.client != p.client);
    l.push(p);
    drop(l);
    s.lobby.at.set(0.0);
    if news { s.info(format!("[Handshake] {}: {} {}{}", who(), s.is.short, four(version), if packs { "" } else { s.is.no_packs })); }
}
fn four(v: Version) -> String { v.0.map(|n| n.to_string()).join(".") }

/// Everybody else who has a character.
fn others() -> Vec<ClientData> {
    let Some(c) = now::client() else { return Vec::new() };
    c.allClients().iter().filter(|x| !x.is_null() && x.Id() != c.ClientId() && x.Character().alive()).collect()
}
fn name(x: ClientData) -> String { let n = common::people::name(x.Character()); if !n.is_empty() { n } else { let n = x.PlayerName(); if n.is_null() { format!("#{}", x.Id()) } else { n.to_string() } } }

impl Season {
    /// A thing every client has to carry out: the name in the warning, and how the host switches it off for one round.
    pub fn feature(&self, name: &'static str, switch: Switch) { self.lobby.features.borrow_mut().push(Box::leak(Box::new(Feature { name, switch }))) }
    /// The module of the handshake: Cold Case sends everything on it, with sub bytes from 2 on.
    pub fn module(&self) -> &'static Module { self.lobby.module.get().expect("open() comes first") }
    /// The costumes are registered: told to the others in the lobby.
    pub fn set_packs(&self, there: bool) { self.lobby.packs.set(there) }
    pub fn packs(&self) -> bool { self.lobby.packs.get() }
    /// While this says yes, somebody without costumes blocks the start as well (Masquerade).
    pub fn needs_packs(&self, when: fn() -> bool) { self.lobby.strict.set(Some(when)) }
    /// What happens when the author asks for the online costumes; the argument says who.
    pub fn on_reload(&self, f: fn(&str)) { self.lobby.reload.set(Some(f)) }
    /// Tells everybody to read the online costumes again. False when it could not be sent.
    pub fn send_reload(&self) -> bool { self.module().send(RELOAD, |_| ()) }

    fn hello(&'static self) {
        let packs = self.packs();
        if self.module().send(HELLO, |w| { for v in self.is.version.0 { w.Write_Byte(v.clamp(0, 255) as u8); } w.Write(packs); }) { self.lobby.sent.set(true); }
    }
    /// Who lacks the mod or, with `packs`, the costumes.
    fn missing(&self, packs: bool) -> Vec<String> {
        if now::client().is_none() || now::free_play() { return Vec::new(); }
        let l = self.lobby.peers.borrow().clone();
        others().into_iter().filter_map(|x| match l.iter().find(|p| p.client == x.Id()) {
            None => Some(name(x)),
            Some(p) if p.version != self.is.version => Some(format!("{} (v{})", name(x), four(p.version))),
            Some(p) if packs && !p.packs => Some(format!("{} ({})", name(x), say("ohne Kostüm-Pakete", "no costume packages"))),
            _ => None,
        }).collect()
    }
    /// Everybody has this build. True when alone.
    pub fn everyone(&self) -> bool { self.missing(false).is_empty() }
    /// Everybody can see the costumes.
    pub fn everyone_has_packs(&self) -> bool { self.packs() && self.missing(true).is_empty() }
    /// Roles and rules of this mod can work here: everybody has it and the Collection.
    pub fn ready(&self) -> bool { crate::uc::everyone() && self.everyone() }
    /// For a guest: the host has the mod, so what he sent as options is meant.
    pub fn host_has(&self) -> bool {
        let Some(c) = now::client() else { return false };
        now::am_host() || now::free_play() || self.lobby.peers.borrow().iter().any(|p| p.client == c.HostId())
    }
    fn on(&self) -> Vec<&'static Feature> { let l = self.lobby.features.borrow().clone(); l.into_iter().filter(|f| f.switch.on()).collect() }
    pub fn any_feature_on(&self) -> bool { !self.on().is_empty() }
    /// "Snowman Bodies, Krampus Event +2"
    pub fn features_on(&self, most: usize) -> String {
        let l: Vec<&str> = self.on().iter().map(|f| f.name).collect();
        if l.len() <= most { l.join(", ") } else { format!("{} +{}", l[..most].join(", "), l.len() - most) }
    }
    /// Who keeps the host from starting.
    pub fn blockers(&self) -> Vec<String> {
        if !self.any_feature_on() { return Vec::new(); }
        let strict = self.lobby.strict.get().is_some_and(|f| f());
        let mut l = self.missing(strict);
        if strict && !self.packs() { l.push(say("Host ohne Kostüm-Pakete", "host without costume packages").into()); }
        l
    }
    fn lobby(&'static self, screen: GameStartManager) {
        let s = &self.lobby;
        if now::me().is_some() {
            if !s.sent.get() || s.told_packs.get() != self.packs() { s.told_packs.set(self.packs()); self.hello(); }
            // whoever was still on the end screen when we spoke, or cleared his list after it, hears it again
            if s.again.due() { if self.lost_one() { s.again.used(); self.hello(); } else { s.again.stop(); } }
        }
        if !now::am_host() || screen.startState() == GameStartManager_StartingStates::Countdown { return; }
        let t = engine::unscaled_time();
        if t >= s.at.get() { s.at.set(t + 0.5); let l = self.blockers(); *s.blockers.borrow_mut() = l; }
        let l = s.blockers.borrow().join(", ");
        if l.is_empty() { return; }
        common::handshake::show(screen, self.is.name, || {
            let line = format!("{} {}: {l}", self.is.name, say("fehlt oder ist anders", "missing or different"));
            if self.is.names_features { format!("<color={}>{line}\n<size=80%>{}: {}</size></color>", self.is.color, say("wegen", "needed for"), self.features_on(4)) } else { format!("<color={}>{line}</color>", self.is.color) }
        });
    }
    fn lost_one(&self) -> bool { let l = self.lobby.peers.borrow().clone(); others().into_iter().any(|x| !l.iter().any(|p| p.client == x.Id())) }
    fn refusal(&self) -> Option<String> {
        let l = self.blockers();
        if l.is_empty() { return None; }
        let (name, short, who) = (self.is.name, self.is.short, l.join(", "));
        let why = if self.is.names_features { format!(", {}: {}", say("wegen", "needed for"), self.features_on(8)) } else { String::new() };
        Some(if de() { format!("Start gesperrt: {name} fehlt bei {who}{why}. \"Ohne {short} spielen\" neben START drücken oder die Mod installieren lassen.") }
            else { format!("Start blocked: {name} missing for {who}{why}. Press \"Play without {short}\" next to START or have them install the mod.") })
    }
}
fn each(f: impl Fn(&'static Season)) { for s in crate::all() { s.step("Handshake", || f(s)); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); when { crate::any() } postfix { each(|s| { s.lobby.peers.borrow_mut().clear(); s.lobby.sent.set(false); s.lobby.again.arm(); }); } }
patch! { ARRIVED = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, who: ClientData); when { crate::any() } postfix { each(|s| { s.lobby.again.arm(); s.hello(); }); } }
patch! { LEFT = AmongUsClient::M_OnPlayerLeft, (this: AmongUsClient, who: ClientData, why: DisconnectReasons); when { crate::any() } postfix {
    if !who.is_null() { each(|s| s.lobby.peers.borrow_mut().retain(|p| p.client != who.Id())); }
} }
patch! { SCREEN = GameStartManager::M_Start, (this: GameStartManager); when { crate::any() } postfix { each(|s| { s.lobby.again.arm(); s.lobby.at.set(0.0); }); } }
// after the other mods, which write their warnings first
patch! { TICK = GameStartManager::M_Update, (this: GameStartManager); when { crate::any() } postfix @VERY_LOW { each(|s| s.lobby(this)); } }
patch! { START = GameStartManager::M_BeginGame, (this: GameStartManager); when { crate::any() } prefix {
    // one reason at a time
    if !now::am_host() || now::free_play() || il2::hook::skipped() { return Run; }
    let Some((s, text)) = crate::all().into_iter().find_map(|s| Some((s, s.refusal()?))) else { return Run };
    if let Some(n) = now::hud().and_then(|h| h.Notifier().live()) { n.AddDisconnectMessage(&*text); }
    s.warn(format!("[Handshake] {text}"));
    Skip
} }

il2::on_test! {
    // seasons: who is here, what is on, who is missing
    "seasons" => |_| crate::all().iter().map(|s| format!("{} v{} packs {} everyone {} ready {} host {} blockers [{}] on [{}]", s.is.short, four(s.is.version), s.packs(), s.everyone(), s.ready(), s.host_has(), s.blockers().join(", "), s.features_on(99))).collect::<Vec<_>>().join(" | ");
}
