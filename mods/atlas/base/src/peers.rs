//! Who in the lobby can build our map, with the same file and the same corrections. The host cannot start before everybody can: somebody without
//! Atlas would run through our walls. On maps of the game it only says why the extra sabotages stay off.
use crate::{choice, live, maps, on, rpc, GUID, VERSION};
use common::{handshake, net, now, people};
use game::*;
use il2::prelude::*;

const HELLO: u8 = 8;
const FAILED: u8 = 9;
const MARK: &str = "Unknown's Atlas";
struct Peer {
    client: i32, version: [i32; 4], enabled: bool, maps: Vec<(String, String)>,
    /// Map and checksum of its corrections. None: an Atlas from before there were any.
    live: Option<(String, String)>,
}
struct State {
    peers: RefCell<Vec<Peer>>, failed: RefCell<Vec<(i32, f32)>>, said: RefCell<String>, said_at: Cell<f32>, sent: Cell<bool>, joined: Cell<f32>, check: Cell<f32>,
    /// Somebody new spoke: he may have come too late for our greeting.
    answer: Cell<f32>, dirty: Cell<bool>, listed: Cell<bool>, look: Cell<f32>, warn: RefCell<Option<String>>, extra: Cell<(f32, f32)>, wanted: Cell<Option<fn() -> bool>>,
    blocked: Cell<bool>, looks: Cell<Option<(TextAlignmentOptions, Vector2)>>, ship: Cell<(usize, f32, bool)>, arrived: RefCell<Vec<fn()>>,
}
static S: MainCell<State> = MainCell::new(State {
    peers: RefCell::new(Vec::new()), failed: RefCell::new(Vec::new()), said: RefCell::new(String::new()), said_at: Cell::new(0.0), sent: Cell::new(false), joined: Cell::new(0.0), check: Cell::new(0.0),
    answer: Cell::new(-1.0), dirty: Cell::new(true), listed: Cell::new(false), look: Cell::new(0.0), warn: RefCell::new(None), extra: Cell::new((-1.0, 0.0)), wanted: Cell::new(None),
    blocked: Cell::new(false), looks: Cell::new(None), ship: Cell::new((0, 0.0, false)), arrived: RefCell::new(Vec::new()),
});

pub(crate) fn start() {
    if !crate::lead::here() { return; }
    rpc::register(HELLO, hello);
    rpc::register(FAILED, |_, from| {
        if !now::am_host() { return; }
        let (id, t) = (from.OwnerId(), engine::time());
        if S.failed.borrow().iter().any(|f| f.0 == id && t - f.1 < 30.0) { return; }
        S.failed.borrow_mut().retain(|f| f.0 != id);
        S.failed.borrow_mut().push((id, t));
        let who = Some(people::name(from)).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("#{id}"));
        error!("[Atlas/Handshake] {who} reports: Atlas map was NOT built on their client");
        notify(&format!("{who} is not on {}: the map failed to build for them", choice::name().unwrap_or_else(|| "the Atlas map".into())));
    });
}
/// Extra sabotages are switched on for maps of the game: they need everybody, too.
pub fn extra(wanted: fn() -> bool) { S.wanted.set(Some(wanted)) }
/// Called on the host when somebody joins while a map stands: say again what he has missed.
pub fn on_arrival(f: fn()) { S.arrived.borrow_mut().push(f) }
/// What we would say has changed.
pub fn again() { if !crate::lead::here() { return common::atlas::cards_changed(); } S.sent.set(false); S.check.set(0.0); }
/// The small line in the corner.
pub fn notify(text: &str) { if let Some(n) = now::hud().and_then(|h| h.Notifier().live()) { n.AddDisconnectMessage(text); } }

fn show(v: [i32; 4]) -> String { if v[3] > 0 { v.map(|n| n.to_string()).join(".") } else { v[..3].iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".") } }
fn external() -> Vec<(String, String)> { maps::all().iter().filter(|e| e.external).map(|e| (e.key.into(), (e.content)())).collect() }
fn chosen() -> bool { choice::key().is_some() && choice::on_skeld() }
fn said() -> String {
    let key = choice::key().unwrap_or_default();
    format!("{}|{}|{key}|{:?}|{}|{}|{}", now::client().map_or(0, |c| c.HostId()), on(), live::hash_of(key), live::sha_of(key), live::host_pending(key), maps::count())
}
fn speak() {
    let Some(c) = now::client().filter(|_| now::me().is_some()) else { return };
    let key = choice::key().unwrap_or_default();
    let hash = if key.is_empty() { None } else { live::hash_of(key) }.unwrap_or_else(|| if now::am_host() && !live::host_pending(key) { live::NONE.into() } else { String::new() });
    let sha = live::sha_of(key);
    let maps = external();
    *S.said.borrow_mut() = said();
    S.said_at.set(engine::unscaled_time());
    S.answer.set(-1.0);
    rpc::send(HELLO, |w| {
        for v in VERSION.0 { w.Write_Byte(v as u8); }
        w.Write(on());
        w.Write_Byte(maps.len().min(255) as u8);
        for (k, v) in maps.iter().take(255) { w.Write_String(&**k); w.Write_String(&**v); }
        for s in [key, &sha, &hash] { w.Write_String(s); }
    });
    keep(Peer { client: c.ClientId(), version: VERSION.0, enabled: on(), maps, live: Some((key.into(), hash)) });
}
fn hello(r: MessageReader, from: PlayerControl) {
    let version = [r.ReadByte(), r.ReadByte(), r.ReadByte(), r.ReadByte()].map(i32::from);
    let enabled = r.ReadBoolean();
    let mut maps = Vec::new();
    if r.BytesRemaining() > 0 { for _ in 0..r.ReadByte() { if r.BytesRemaining() > 0 { maps.push((r.ReadString().to_string(), r.ReadString().to_string())); } } }
    let live = (r.BytesRemaining() > 0).then(|| {
        let [key, sha, hash] = [r.ReadString(), r.ReadString(), r.ReadString()].map(|s| s.to_string());
        if net::is_host(from) && !now::am_host() { live::from_host(&key, &sha, &hash); }
        (key, hash)
    });
    if keep(Peer { client: from.OwnerId(), version, enabled, maps, live }) && S.answer.get() < 0.0 { S.answer.set(engine::unscaled_time() + 2.0); }
}
/// True when he was not in the list.
fn keep(p: Peer) -> bool {
    let mut l = S.peers.borrow_mut();
    let n = l.len();
    l.retain(|x| x.client != p.client);
    let new = l.len() == n;
    l.push(p);
    S.dirty.set(true);
    new
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); when { crate::lead::here() } postfix {
    S.peers.borrow_mut().clear();
    S.failed.borrow_mut().clear();
    S.sent.set(false);
    S.joined.set(engine::unscaled_time());
    S.extra.set((-1.0, 0.0));
    S.dirty.set(true);
} }
patch! { ARRIVED = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, client: ClientData); postfix {
    if crate::lead::here() { speak(); }
    if crate::place::active() { for f in S.arrived.borrow().clone() { if let Err(e) = guard(f) { warning!("[Atlas/Handshake] {e}"); } } }
} }
patch! { LOBBY = GameStartManager::M_Start, (this: GameStartManager); when { crate::lead::here() } postfix { S.sent.set(false); } }

/// Whoever has another Atlas, or none.
fn other_version(client: i32, name: &str) -> Option<String> {
    let l = S.peers.borrow();
    let Some(p) = l.iter().find(|p| p.client == client) else { return Some(format!("{name}: Unknown's Atlas missing or outdated")) };
    (p.version != VERSION.0).then(|| format!("{name}: Atlas v{} (host v{})", show(p.version), show(VERSION.0)))
}
fn others(mut f: impl FnMut(i32, PlayerControl, String)) {
    let Some(c) = now::client() else { return };
    for x in c.allClients().iter().filter(|x| !x.is_null() && x.Id() != c.ClientId()) {
        let who = x.Character();
        if who.alive() && now::me().is_some_and(|m| m.same(who)) { continue; }
        f(x.Id(), who, Some(who).filter(|w| w.alive()).map(people::name).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("#{}", x.Id())));
    }
}
/// Only the version, for things that need no map.
pub fn version_mismatches() -> Vec<String> { let mut l = Vec::new(); others(|id, who, name| if who.alive() { l.extend(other_version(id, &name)) }); l }
fn mismatches() -> Vec<String> {
    let mut l = Vec::new();
    let Some(e) = choice::entry() else { return l };
    let pending = live::host_pending(e.key);
    if pending { l.push("checking the map for corrections".into()); }
    if !on() { l.push(format!("{} (you): Atlas map building switched off in your config", now::me().map(people::name).filter(|n| !n.is_empty()).unwrap_or_else(|| "host".into()))); }
    let hash = live::hash_of(e.key).unwrap_or_else(|| live::NONE.into());
    let own = e.external.then(|| ((e.content)(), choice::name().unwrap_or_else(|| e.key.into())));
    others(|id, who, name| {
        if !who.alive() { if !S.peers.borrow().iter().any(|p| p.client == id) { l.push(format!("{name}: still connecting")); } return; }
        if let Some(x) = other_version(id, &name) { l.push(x); return; }
        let peers = S.peers.borrow();
        let Some(p) = peers.iter().find(|p| p.client == id) else { return };
        let ready = p.live.as_ref().map_or(hash == live::NONE, |(k, h)| k.eq_ignore_ascii_case(e.key) && *h == hash);
        if !p.enabled { l.push(format!("{name}: Atlas map building switched off")); return; }
        if !pending && !ready { l.push(format!("{name}: still loading the map corrections")); return; }
        let Some((mine, map)) = &own else { return };
        match p.maps.iter().find(|m| m.0.eq_ignore_ascii_case(e.key)) { None => l.push(format!("{name}: {map} not installed")), Some((_, v)) if v != mine => l.push(format!("{name}: {map} v{v} (host v{mine})")), _ => () }
    });
    l
}
/// At most four names.
pub fn shortened(who: &[String], between: &str) -> String { if who.len() <= 4 { who.join(between) } else { format!("{}{between}and {} more", who[..3].join(between), who.len() - 3) } }

patch! { TICK = GameStartManager::M_Update, (this: GameStartManager); when { crate::lead::here() } postfix @LOW { if let Err(e) = guard(|| tick(this)) { warning!("[Atlas/Handshake] lobby tick: {e}"); S.look.set(engine::unscaled_time() + 5.0); } } }
fn tick(g: GameStartManager) {
    let t = engine::unscaled_time();
    // everything but the text is looked at four times a second
    if t >= S.look.get() {
        S.look.set(t + 0.25);
        let chosen = chosen();
        let due = || t >= S.check.get() && { S.check.set(t + 1.0); t - S.said_at.get() >= if t - S.joined.get() < 20.0 { 5.0 } else { 45.0 } || said() != *S.said.borrow() };
        if now::me().is_some() && (!S.sent.get() || (S.answer.get() >= 0.0 && t >= S.answer.get()) || (chosen && due())) { S.sent.set(true); speak(); }
        board(chosen);
        let host = now::am_host() && !now::free_play() && g.startState() != GameStartManager_StartingStates::Countdown;
        let bad = if host && chosen { mismatches() } else { Vec::new() };
        if g.startState() != GameStartManager_StartingStates::Countdown || !chosen { block(g, !bad.is_empty()); }
        *S.warn.borrow_mut() = if !bad.is_empty() {
            Some(format!("<color=#FFA500FF>{MARK}: {} selected, start blocked until everyone has Atlas v{}</color>\n<color=#FF0000FF>{}</color>", choice::name().unwrap_or_else(|| "Atlas map".into()), show(VERSION.0), bad.join("\n")))
        } else if host && !chosen { sabotages(t) } else { None };
    }
    match &*S.warn.borrow() {
        Some(w) => { if S.looks.get().is_none() { if let Some(l) = g.GameStartText().live() { S.looks.set(Some((l.alignment(), l.rectTransform().pivot()))); } } handshake::show(g, MARK, || w.clone()); }
        None => if let Some((a, p)) = S.looks.take() { if let Some(l) = g.GameStartText().live() { l.set_alignment(a); l.rectTransform().set_pivot(p); } },
    }
}
fn sabotages(t: f32) -> Option<String> {
    let who = if S.wanted.get().is_some_and(|w| w()) { version_mismatches() } else { Vec::new() };
    if who.is_empty() { S.extra.set((-1.0, 0.0)); return None; }
    if S.extra.get().0 < 0.0 { S.extra.set((t, 0.0)); }
    (t - S.extra.get().0 >= 6.0).then(|| format!("<color=#FFA500FF>{MARK}: extra sabotages stay off until everyone has Atlas v{}</color>\n<color=#FFD27FFF>{}</color>", show(VERSION.0), shortened(&who, "\n")))
}
fn block(g: GameStartManager, on: bool) {
    if !on && !S.blocked.get() { return; }
    let Some(c) = g.StartButton().live().and_then(|b| b.get::<Collider2D>().live()) else { return };
    if c.enabled() == on { c.set_enabled(!on); }
    S.blocked.set(on);
}
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); when { crate::lead::here() } prefix {
    if !now::am_host() || now::free_play() || !chosen() { return Run; }
    let bad = guard(mismatches).unwrap_or_default();
    if bad.is_empty() { return Run; }
    let names: Vec<&str> = bad.iter().map(|b| b.split(':').next().unwrap_or_default()).collect();
    notify(&format!("Start blocked: not everyone has Unknown's Atlas v{} ({})", show(VERSION.0), names.join(", ")));
    info!("[Atlas/Handshake] start blocked: {}", bad.join(" | "));
    Skip
} }
/// Our column in the check of all mods, only while one of our maps is chosen.
fn board(chosen: bool) {
    if !chosen { if S.listed.replace(false) { handshake::unlist(GUID); S.dirty.set(true); } return; }
    if S.listed.replace(true) && !S.dirty.get() { return; }
    S.dirty.set(false);
    let rows: Vec<(i32, String)> = S.peers.borrow().iter().filter(|p| p.enabled).map(|p| (p.client, format!("{}\u{1f}{}", match VERSION.0.cmp(&p.version) { std::cmp::Ordering::Greater => "old", std::cmp::Ordering::Less => "new", _ => "ok" }, show(p.version)))).collect();
    handshake::board(GUID, "Atlas", &rows);
}

// three seconds into the round: does our map stand?
every_frame! { CHECK @8; while { now::ship() } {
    let (ship, t) = (ShipStatus::Instance(), engine::time());
    let (seen, at, done) = S.ship.get();
    if seen != ship.0 as usize { S.ship.set((ship.0 as usize, t, false)); return; }
    if done || t - at < 3.0 { return; }
    S.ship.set((seen, at, true));
    // of the map of a guest its own copy speaks
    if crate::place::active() || !crate::build::is_skeld(ship) || choice::entry().is_some_and(|e| e.of.is_some()) { return; }
    let Some(name) = choice::name() else { return };
    error!("[Atlas/Handshake] self check: {name} was selected but NOT built - this client plays the plain Skeld");
    notify(&format!("Unknown's Atlas: {name} could not be built, you are on the plain Skeld. Please leave and send your BepInEx log to the host."));
    if !now::am_host() { rpc::send(FAILED, |_| ()); }
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!((show([1, 3, 0, 1]), show([1, 3, 0, 0])), ("1.3.0.1".into(), "1.3.0".into()));
        let l: Vec<String> = "abcde".chars().map(String::from).collect();
        assert_eq!((shortened(&l[..4], ", "), shortened(&l, ", ")), ("a, b, c, d".into(), "a, b, c, and 2 more".into()));
    }
}
