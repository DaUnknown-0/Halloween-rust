//! Pumpkin carving in the lobby (C# `PumpkinCarving`): faces of 24x24 cells, a vote run by the host, the winner stands at the spawn point.
//! The host keeps the truth and sends it on; a guest only hands in his face and his ballot.
use crate::carving_art as art;
use crate::carving_ui as ui;
use crate::shared::*;
use hw_base::ports::{self, CarvingClick, CarvingState};
use hw_base::LOBBY;
use std::collections::{BTreeMap, HashMap, VecDeque};

const CARVE: u8 = 1;
const FACE: u8 = 2;
const REMOVE: u8 = 3;
const VOTE: u8 = 4;
const BALLOT: u8 = 5;
pub(crate) const GRID: usize = 24;
pub(crate) const BYTES: usize = GRID * GRID / 8;
const VOTE_SECONDS: f32 = 30.0;
const NONE: u8 = 255;
const LANTERN_WIDTH: f32 = 0.62;
pub(crate) type Face = [u8; BYTES];

pub(crate) fn bit(f: &Face, col: i32, row: i32) -> bool {
    if col < 0 || row < 0 || col >= GRID as i32 || row >= GRID as i32 { return false; }
    let i = row as usize * GRID + col as usize;
    f[i >> 3] & (1 << (i & 7)) != 0
}
pub(crate) fn set_bit(f: &mut Face, col: i32, row: i32, on: bool) {
    if col < 0 || row < 0 || col >= GRID as i32 || row >= GRID as i32 { return; }
    let i = row as usize * GRID + col as usize;
    if on { f[i >> 3] |= 1 << (i & 7); } else { f[i >> 3] &= !(1 << (i & 7)); }
}
fn cells(f: &Face) -> u32 { f.iter().map(|b| b.count_ones()).sum() }

#[derive(Default)]
struct Data {
    faces: BTreeMap<u8, Face>, tally: BTreeMap<u8, u32>, ballots: HashMap<u8, u8>, queue: VecDeque<(i32, u8)>, last_carve: HashMap<u8, f32>,
    winner: Option<(u8, Face, String)>,
}
struct Lamp { glow: Held<SpriteRenderer>, face: Held<SpriteRenderer>, seed: f32 }
struct State {
    data: RefCell<Data>, phase: Cell<u8>, ends: Cell<f32>, my_ballot: Cell<u8>, shown: Cell<bool>, version: Cell<u32>,
    next_send: Cell<f32>, vote_at: Cell<f32>, dirty: Cell<bool>, lamps: RefCell<Vec<Lamp>>, root: Held<GameObject>, winner_pumpkin: Held<GameObject>,
    intro_done: Cell<bool>, layout: Cell<Option<(Vector2, f32, Vector2, Vector2)>>, game: Cell<i32>, lobby: Cell<bool>,
}
static S: MainCell<std::cell::OnceCell<State>> = MainCell::new(std::cell::OnceCell::new());
fn st() -> &'static State {
    S.get_or_init(|| State {
        data: Default::default(), phase: Cell::new(0), ends: Cell::new(0.0), my_ballot: Cell::new(NONE), shown: Cell::new(false), version: Cell::new(1),
        next_send: Cell::new(0.0), vote_at: Cell::new(-1.0), dirty: Cell::new(false), lamps: Default::default(), root: Held::new(GameObject::NULL), winner_pumpkin: Held::new(GameObject::NULL),
        intro_done: Cell::new(false), layout: Cell::new(None), game: Cell::new(i32::MIN), lobby: Cell::new(false),
    })
}

pub(crate) fn in_lobby() -> bool { LobbyBehaviour::Instance().alive() && !ShipStatus::Instance().alive() && now::me().is_some() }
pub(crate) fn can_edit() -> bool { now::am_host() || now::free_play() }
pub(crate) fn seconds_left() -> i32 { (st().ends.get() - engine::real_time()).ceil().max(0.0) as i32 }
pub(crate) fn phase() -> u8 { st().phase.get() }
pub(crate) fn version() -> u32 { st().version.get() }
pub(crate) fn my_ballot() -> u8 { st().my_ballot.get() }
pub(crate) fn name_of(pid: u8) -> String { now::player(pid).and_then(now::data).map_or("?".into(), |d| d.PlayerName().to_string()) }
pub(crate) fn face_of(pid: u8) -> Option<Face> { st().data.borrow().faces.get(&pid).copied() }
/// In the order of the player numbers, with their votes.
pub(crate) fn faces() -> Vec<(u8, Face, u32)> {
    let d = st().data.borrow();
    d.faces.iter().map(|(p, f)| (*p, *f, d.tally.get(p).copied().unwrap_or(0))).collect()
}
pub(crate) fn winner() -> Option<(u8, Face, String, u32)> {
    let d = st().data.borrow();
    d.winner.as_ref().map(|(p, f, n)| (*p, *f, n.clone(), d.tally.get(p).copied().unwrap_or(0)))
}
fn changed() {
    let s = st();
    s.version.set(s.version.get().wrapping_add(1));
    s.dirty.set(true);
}
pub(crate) fn clear() {
    let s = st();
    *s.data.borrow_mut() = Data::default();
    s.phase.set(0);
    s.my_ballot.set(NONE);
    s.shown.set(false);
    s.vote_at.set(-1.0);
    s.layout.set(None);
    changed();
    destroy_lanterns();
    destroy_winner();
}

// ---------------------------------------------------------------------------------------------- what the players do

fn read_face(r: MessageReader) -> Face { let mut f = [0u8; BYTES]; for b in &mut f { *b = r.ReadByte(); } f }
fn write_face(w: MessageWriter, f: &Face) { for b in f { w.Write_Byte(*b); } }
fn to_host(sub: u8, write: impl FnOnce(MessageWriter)) { if let Some(c) = now::client() { LOBBY.send_to(c.HostId(), sub, write); } }
/// The face of the own player, from the window.
pub(crate) fn submit(face: Face) {
    let Some(me) = now::me() else { return };
    SEASON.info(format!("[Halloween/Lobby] carved a face ({} of {} cells)", cells(&face), GRID * GRID));
    if now::am_host() { return host_store(me.PlayerId(), face); }
    st().data.borrow_mut().faces.insert(me.PlayerId(), face);
    changed();
    to_host(CARVE, |w| write_face(w, &face));
}
pub(crate) fn host_store(pid: u8, face: Face) {
    {
        let mut d = st().data.borrow_mut();
        d.faces.insert(pid, face);
        d.queue.retain(|q| !(q.1 == pid && q.0 < 0));
        d.queue.push_back((-1, pid));
    }
    changed();
}
pub(crate) fn host_remove(pid: u8, why: &str) {
    if !can_edit() { return; }
    {
        let mut d = st().data.borrow_mut();
        if d.faces.remove(&pid).is_none() { return; }
        d.queue.retain(|q| q.1 != pid);
        d.ballots.retain(|voter, target| *voter != pid && *target != pid);
    }
    SEASON.info(format!("[Halloween/Lobby] pumpkin of {pid} removed ({why})"));
    changed();
    LOBBY.send(REMOVE, |w| w.Write_Byte(pid));
    if phase() == 1 { recount(); send_vote_soon(); }
}
fn host_drop_leavers() {
    let here: Vec<u8> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).map(|p| p.PlayerId()).collect();
    let gone: Vec<u8> = st().data.borrow().faces.keys().copied().filter(|p| !here.contains(p)).collect();
    for p in gone { host_remove(p, "left"); }
}
fn queue_all_for(client: i32) {
    let s = st();
    let mut d = s.data.borrow_mut();
    let all: Vec<u8> = d.faces.keys().copied().collect();
    let n = all.len();
    d.queue.extend(all.into_iter().map(|p| (client, p)));
    if phase() != 0 { s.vote_at.set(engine::real_time() + 0.5 + n as f32 * 0.25); }
}
pub(crate) fn host_start_vote() -> bool {
    let s = st();
    if !can_edit() || phase() == 1 || s.data.borrow().faces.len() < 2 { return false; }
    s.phase.set(1);
    s.ends.set(engine::real_time() + VOTE_SECONDS);
    {
        let mut d = s.data.borrow_mut();
        d.ballots.clear();
        d.tally.clear();
        d.winner = None;
    }
    s.my_ballot.set(NONE);
    s.shown.set(false);
    s.version.set(s.version.get().wrapping_add(1));
    SEASON.info(format!("[Halloween/Lobby] vote started ({} pumpkins)", s.data.borrow().faces.len()));
    send_vote(-1);
    true
}
/// The ballot of the own player.
pub(crate) fn cast(target: u8) {
    let Some(me) = now::me() else { return };
    if phase() != 1 || target == me.PlayerId() || face_of(target).is_none() { return; }
    st().my_ballot.set(target);
    st().version.set(version().wrapping_add(1));
    if now::am_host() { host_ballot(me.PlayerId(), target); } else { to_host(BALLOT, |w| w.Write_Byte(target)); }
}
fn host_ballot(voter: u8, target: u8) {
    if phase() != 1 || voter == target || face_of(target).is_none() { return; }
    st().data.borrow_mut().ballots.insert(voter, target);
    recount();
    send_vote_soon();
}
fn recount() {
    {
        let d = &mut *st().data.borrow_mut();
        d.tally.clear();
        for t in d.ballots.values() { *d.tally.entry(*t).or_insert(0) += 1; }
    }
    st().version.set(version().wrapping_add(1));
}
fn send_vote_soon() { if st().vote_at.get() < 0.0 { st().vote_at.set(engine::real_time() + 0.4); } }
pub(crate) fn host_end_vote(game_start: bool) {
    let s = st();
    if !can_edit() || phase() != 1 { return; }
    recount();
    let picked = {
        let d = s.data.borrow();
        let best = d.tally.values().copied().max().unwrap_or(0);
        let top: Vec<u8> = d.tally.iter().filter(|(p, n)| **n == best && d.faces.contains_key(p)).map(|(p, _)| *p).collect();
        (!top.is_empty()).then(|| top[Random::Range_Int32_Int32(0, top.len() as i32) as usize])
    };
    match picked {
        Some(p) => {
            s.phase.set(2);
            let name = name_of(p);
            let mut d = s.data.borrow_mut();
            let face = d.faces[&p];
            d.winner = Some((p, face, name));
            s.shown.set(false);
        }
        None => s.phase.set(0),
    }
    let text = winner().map_or("no votes, no winner".into(), |(p, _, n, votes)| format!("winner {n} ({p}) with {votes} vote(s)"));
    let tally = s.data.borrow().tally.iter().map(|(p, n)| format!("{p}={n}")).collect::<Vec<_>>().join(", ");
    SEASON.info(format!("[Halloween/Lobby] vote over{}: {text}; {tally}", if game_start { " (game start)" } else { "" }));
    changed();
    send_vote(-1);
}
fn send_vote(client: i32) {
    let s = st();
    s.vote_at.set(-1.0);
    let phase = phase();
    let secs = seconds_left().clamp(0, 255) as u8;
    let tally: Vec<(u8, u32)> = s.data.borrow().tally.iter().map(|(p, n)| (*p, *n)).collect();
    let winner = winner();
    LOBBY.send_to(client, VOTE, |w| {
        w.Write_Byte(phase);
        w.Write_Byte(secs);
        w.Write_Byte(tally.len() as u8);
        for (p, n) in &tally { w.Write_Byte(*p); w.Write_Byte((*n).min(255) as u8); }
        if phase == 2 {
            let (p, face, name) = winner.as_ref().map_or((NONE, [0; BYTES], String::new()), |(p, f, n, _)| (*p, *f, n.chars().take(40).collect()));
            w.Write_Byte(p);
            write_face(w, &face);
            w.Write_String(name.as_str());
        }
    });
}
fn apply_vote(new: u8, secs: u8, tally: BTreeMap<u8, u32>, winner: Option<(u8, Face, String)>) {
    let s = st();
    let before = phase();
    s.phase.set(new);
    s.ends.set(engine::real_time() + secs as f32);
    {
        let mut d = s.data.borrow_mut();
        d.tally = tally;
        if new == 2 { d.winner = winner; s.shown.set(false); }
        if new == 0 { d.winner = None; }
    }
    if new == 1 && before != 1 { s.my_ballot.set(NONE); }
    changed();
    if new == 1 && before != 1 { ui::open_vote(); }
    if new == 2 && before == 1 { ui::show_result(); }
    if new == 0 { ui::close_vote(); }
}

// ---------------------------------------------------------------------------------------------- lanterns and the winner

fn destroy_lanterns() {
    let s = st();
    if let Some(r) = s.root.get().live() { UObject::Destroy(r); }
    s.root.set(GameObject::NULL);
    s.lamps.borrow_mut().retain(|l| l.glow.get().live().is_some_and(|g| g.transform().parent().live().is_some_and(|p| p.parent().alive())));
}
fn destroy_winner() {
    let s = st();
    if let Some(w) = s.winner_pumpkin.get().live() { UObject::Destroy(w); }
    s.winner_pumpkin.set(GameObject::NULL);
}
/// Where players appear, how far apart, and the walls of the room.
fn layout() -> (Vector2, f32, Vector2, Vector2) {
    let s = st();
    if let Some(l) = s.layout.get() { return l; }
    let Some(lobby) = LobbyBehaviour::Instance().live() else { return (Vector2::ZERO, 1.2, v2(-4.0, -2.5), v2(4.0, 2.5)) };
    let spawn = lobby.SpawnPositions();
    let spawn = spawn.slice();
    let (mut center, mut radius) = (Vector2::ZERO, 1.2f32);
    if !spawn.is_empty() {
        center = spawn.iter().fold(Vector2::ZERO, |a, b| a + *b) / spawn.len() as f32;
        radius = spawn.iter().map(|p| (*p - center).magnitude()).fold(0.0f32, f32::max).max(0.6);
    }
    let mut room: Option<(Vector2, Vector2)> = None;
    let _ = guard(|| {
        for c in lobby.gameObject().all_in_children::<Collider2D>(true).slice() {
            if !c.alive() || c.isTrigger() { continue; }
            let b = c.bounds();
            if b.extents.x * b.extents.y * 4.0 > 400.0 { continue; }
            let (low, high) = ((b.center - b.extents).xy(), (b.center + b.extents).xy());
            room = Some(match room { Some((a, z)) => (v2(a.x.min(low.x), a.y.min(low.y)), v2(z.x.max(high.x), z.y.max(high.y))), None => (low, high) });
        }
    });
    let (min, max) = room.unwrap_or((center - v2(4.0, 2.5), center + v2(4.0, 2.5)));
    SEASON.info(format!("[Halloween/Lobby] lobby layout: spawn centre {:.2},{:.2} radius {radius:.2}, walls {:.2},{:.2} .. {:.2},{:.2}", center.x, center.y, min.x, min.y, max.x, max.y));
    s.layout.set(Some((center, radius, min, max)));
    (center, radius, min, max)
}
fn spots(n: usize) -> Vec<Vector2> {
    if n == 0 { return Vec::new(); }
    let (center, radius, min, max) = layout();
    let per_row = n.min(8);
    let width = ((max.x - min.x) * 0.8).min((radius * 2.0 + 1.6).max(4.5));
    (0..n).map(|i| {
        let (row, col) = (i / per_row, i % per_row);
        let in_row = per_row.min(n - row * per_row);
        let step = if in_row > 1 { (width / (in_row - 1) as f32).min(0.95) } else { 0.0 };
        let x = center.x + (col as f32 - (in_row - 1) as f32 / 2.0) * step;
        v2(x, (center.y - radius - 0.75 - row as f32 * 0.85).max(min.y + 0.6))
    }).collect()
}
fn renderer(parent: GameObject, name: &str, sprite: Sprite, at: Vector3) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(11);
    go.transform().SetParent_Transform_Boolean(parent.transform(), false);
    go.transform().set_localPosition(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r
}
fn label(parent: GameObject, text: &str, at: Vector3, color: Color, size: f32) {
    let go = GameObject::named("Name");
    go.set_layer(11);
    go.transform().SetParent_Transform_Boolean(parent.transform(), false);
    go.transform().set_localPosition(at);
    let t = go.add::<TextMeshPro>();
    if let Some(f) = common::ui::fonts().1 { t.set_font(f); }
    t.set_fontSize(size);
    t.set_fontStyle(FontStyles::Bold);
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_enableWordWrapping(false);
    t.set_color(color);
    t.set_outlineColor(Color32 { r: 0, g: 0, b: 0, a: 255 });
    t.set_outlineWidth(0.22);
    t.rectTransform().set_sizeDelta(v2(3.0, 0.4));
    t.set_text(text);
}
fn lantern(parent: GameObject, face: &Face, pid: u8, width: f32, name: &str, winner: bool) -> GameObject {
    let go = GameObject::named(&format!("Lantern_{pid}"));
    go.set_layer(11);
    go.transform().SetParent_Transform_Boolean(parent.transform(), false);
    let glow = renderer(go, "Glow", art::world("glow", art::glow(), width * 1.9), v3(0.0, 0.0, 0.002));
    renderer(go, "Body", art::world("lantern", art::lantern(), width), Vector3::ZERO);
    let k = width / art::LANTERN_SIZE as f32;
    let face_w = k * art::FACE_W as f32;
    let at = v3(k * (art::FACE_X as f32 + art::FACE_W as f32 / 2.0 - art::LANTERN_SIZE as f32 / 2.0), -k * (art::FACE_Y as f32 + art::FACE_W as f32 / 2.0 - art::LANTERN_SIZE as f32 / 2.0), -0.001);
    let lit = renderer(go, "Face", art::world("face", art::face(face), face_w), at);
    if winner { renderer(go, "Crown", art::world("crown", art::crown(), width * 0.42), v3(0.0, width * 0.58, -0.0015)); }
    label(go, name, v3(0.0, -width * 0.62, -0.002), if winner { Color::rgb(1.0, 0.85, 0.3) } else { Color::WHITE }, 1.35);
    st().lamps.borrow_mut().push(Lamp { glow: Held::new(glow), face: Held::new(lit), seed: pid as f32 * 1.37 + 0.5 });
    go
}
fn build_lanterns() {
    let s = st();
    s.dirty.set(false);
    destroy_lanterns();
    s.lamps.borrow_mut().clear();
    let Some(lobby) = LobbyBehaviour::Instance().live() else { return };
    let list = faces();
    if list.is_empty() { return; }
    let root = GameObject::named("PumpkinLanterns");
    root.set_layer(11);
    root.transform().SetParent_Transform_Boolean(lobby.transform(), false);
    root.transform().set_position(Vector3::ZERO);
    s.root.set(root);
    let won = winner().map(|w| w.0);
    let spots = spots(list.len());
    for ((pid, face, _), at) in list.iter().zip(spots) {
        let go = lantern(root, face, *pid, LANTERN_WIDTH, &name_of(*pid), won == Some(*pid));
        go.transform().set_position(v3(at.x, at.y, at.y / 1000.0 + 0.0005));
    }
}
il2::icall! { fn perlin(x: f32, y: f32) -> f32 = "UnityEngine.Mathf::PerlinNoise" }
fn flicker() {
    let t = engine::real_time();
    st().lamps.borrow_mut().retain(|l| {
        let (Some(glow), Some(face)) = (l.glow.get().live(), l.face.get().live()) else { return false };
        let f = perlin(t * 2.6, l.seed);
        glow.set_color(Color::WHITE.alpha(0.55 + 0.45 * f));
        let k = 0.82 + 0.18 * f;
        face.set_color(Color::rgb(k, k, k));
        true
    });
}
fn spawn_winner(ship: ShipStatus) {
    let Some((pid, face, name, _)) = winner() else { return };
    let at = ship.InitialSpawnCenter();
    let root = GameObject::named("WinnerPumpkin");
    root.set_layer(11);
    root.transform().SetParent_Transform_Boolean(ship.transform(), false);
    root.transform().set_position(v3(at.x, at.y, at.y / 1000.0 + 0.0005));
    st().winner_pumpkin.set(root);
    let go = lantern(root, &face, pid, 0.95, &format!("{}{name}", say("Bester Kürbis: ", "Best pumpkin: ")), true);
    go.transform().set_localPosition(Vector3::ZERO);
    st().shown.set(true);
    SEASON.info(format!("[Halloween/Lobby] winner pumpkin of {name} at the spawn point {:.2},{:.2}", at.x, at.y));
}

// ---------------------------------------------------------------------------------------------- every frame

fn lobby_tick() {
    let s = st();
    let t = engine::real_time();
    if now::am_host() {
        if t >= s.next_send.get() {
            let next = s.data.borrow_mut().queue.pop_front();
            if let Some((client, pid)) = next {
                s.next_send.set(t + 0.25);
                if let Some(face) = face_of(pid) { LOBBY.send_to(client, FACE, |w| { w.Write_Byte(pid); write_face(w, &face); }); }
            }
        }
        if phase() == 1 {
            let only = { let d = s.data.borrow(); (d.faces.len() == 1).then(|| d.faces.keys().next().copied()).flatten() };
            let voters = now::players().into_iter()
                .filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected()) && ports::lobby_modded(p.PlayerId()) && only != Some(p.PlayerId())).count();
            let ballots = s.data.borrow().ballots.len();
            if t >= s.ends.get() || (voters > 0 && ballots >= voters) { host_end_vote(false); }
        }
        if s.vote_at.get() > 0.0 && t >= s.vote_at.get() { send_vote(-1); }
    }
    let empty = s.data.borrow().faces.is_empty();
    if s.dirty.get() || (!empty && !s.root.get().alive()) { build_lanterns(); }
    flicker();
}
/// Back in the lobby: a winner that stood for a round is done.
fn lobby_again() {
    let s = st();
    destroy_winner();
    if s.shown.get() {
        if let Some(w) = winner() { SEASON.info(format!("[Halloween/Lobby] winner pumpkin of {} done (stood one round)", w.2)); }
        s.data.borrow_mut().winner = None;
        s.shown.set(false);
        if phase() == 2 { s.phase.set(0); }
        s.version.set(version().wrapping_add(1));
    }
    s.dirty.set(true);
}
fn round_tick() {
    let s = st();
    let Some(ship) = ShipStatus::Instance().live().filter(|_| now::me().is_some()) else { s.intro_done.set(false); destroy_winner(); return };
    if winner().is_none() { destroy_winner(); return; }
    if !s.winner_pumpkin.get().alive() && (s.intro_done.get() || now::free_play()) { spawn_winner(ship); }
    flicker();
}
fn busy() -> bool {
    let s = st();
    s.lobby.get() || phase() != 0 || { let d = s.data.borrow(); !d.faces.is_empty() || d.winner.is_some() } || ui::open() || LobbyBehaviour::Instance().alive()
}
fn game_id() -> i32 { now::client().filter(|c| c.GameState() != InnerNetClient_GameStates::NotJoined).map_or(i32::MIN, |c| c.GameId()) }
every_frame! { TICK; while { busy() } { tick() } }
fn tick() {
    let s = st();
    let game = game_id();
    if game != s.game.get() {
        if s.game.get() != i32::MIN || game == i32::MIN { clear(); ui::close_all(); }
        s.game.set(game);
    }
    if !ports::carving_on() && can_edit() && in_lobby() {
        ui::close_carve();
        if phase() == 1 { host_end_vote(false); }
    } else if !ports::carving_on() {
        ui::close_carve();
    }
    if !in_lobby() {
        if s.lobby.replace(false) { ui::close_all(); }
        round_tick();
        return;
    }
    if !s.lobby.replace(true) { lobby_again(); }
    lobby_tick();
    ui::tick();
}

// ---------------------------------------------------------------------------------------------- what the lobby card asks

pub(crate) fn state() -> CarvingState {
    CarvingState {
        version: version(),
        faces: faces().into_iter().map(|f| (f.0, name_of(f.0))).collect(),
        voting: phase() == 1,
        seconds_left: seconds_left(),
        ballots: st().data.borrow().tally.values().sum(),
        winner: winner().map(|w| (w.0, w.2)),
    }
}
/// True: the card of the lobby closes.
pub(crate) fn click(what: CarvingClick) -> bool {
    match what {
        CarvingClick::Carve => ui::open_carve(),
        CarvingClick::Vote => ui::open_vote(),
        CarvingClick::StartVote => {
            if !host_start_vote() { return false; }
            ui::open_vote();
            return true;
        }
        CarvingClick::EndVote => host_end_vote(false),
        CarvingClick::Delete(p) => host_remove(p, "deleted by the host"),
    }
    false
}

patch! { INTRO_END = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix { st().intro_done.set(true) } }
// back in the same lobby after a round the pumpkins stay
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix {
    let game = game_id();
    if st().game.replace(game) != game { clear(); ui::close_all(); }
} }
patch! { ARRIVED = AmongUsClient::M_OnPlayerJoined, (this: AmongUsClient, data: ClientData); postfix { if now::am_host() && !data.is_null() { queue_all_for(data.Id()); } } }
patch! { LEFT = AmongUsClient::M_OnPlayerLeft, (this: AmongUsClient, data: ClientData, reason: DisconnectReasons); postfix { if now::am_host() { host_drop_leavers(); } } }
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); postfix { host_end_vote(true) } }

pub(crate) fn start() {
    LOBBY.on(CARVE, |_, r, from| {
        let face = read_face(r);
        if !now::am_host() || !from.alive() || !ports::carving_on() || !in_lobby() { return; }
        let (id, t) = (from.PlayerId(), engine::real_time());
        {
            let mut d = st().data.borrow_mut();
            if d.last_carve.get(&id).is_some_and(|last| t - last < 3.0) { return; }
            d.last_carve.insert(id, t);
        }
        host_store(id, face);
    });
    LOBBY.on(FACE, |_, r, from| {
        let pid = r.ReadByte();
        let face = read_face(r);
        if !common::net::require_host(from, "Carving.Face") { return; }
        st().data.borrow_mut().faces.insert(pid, face);
        changed();
    });
    LOBBY.on(REMOVE, |_, r, from| {
        let pid = r.ReadByte();
        if !common::net::require_host(from, "Carving.Remove") { return; }
        let had = st().data.borrow_mut().faces.remove(&pid).is_some();
        if had { changed(); }
    });
    LOBBY.on(VOTE, |_, r, from| {
        let (phase, secs, n) = (r.ReadByte(), r.ReadByte(), r.ReadByte());
        let mut tally = BTreeMap::new();
        for _ in 0..n { let pid = r.ReadByte(); tally.insert(pid, r.ReadByte() as u32); }
        let mut winner = None;
        if phase == 2 {
            let pid = r.ReadByte();
            let face = read_face(r);
            let name = r.ReadString().to_string();
            winner = (pid != NONE).then_some((pid, face, name));
        }
        if common::net::require_host(from, "Carving.Vote") { apply_vote(phase, secs, tally, winner); }
    });
    LOBBY.on(BALLOT, |_, r, from| {
        let target = r.ReadByte();
        if now::am_host() && from.alive() { host_ballot(from.PlayerId(), target); }
    });
}

il2::on_test! {
    // hcarve: state | hcarve face <pid> (a made up face) | hcarve start | hcarve end | hcarve vote <pid> | hcarve carve|vote (opens the window) | hcarve submit
    "hcarve" => |a| {
        let n = |i: usize| a.get(i).and_then(|x| x.parse::<u8>().ok());
        match a.first().copied() {
            Some("face") => if let Some(p) = n(1) { host_store(p, art::sample(p)) },
            Some("start") => { host_start_vote(); }
            Some("end") => host_end_vote(false),
            Some("vote") => if let Some(p) = n(1) { cast(p) },
            Some("carve") => ui::open_carve(),
            Some("window") => ui::open_vote(),
            Some("paint") => ui::test_paint(),
            Some("submit") => ui::submit_open(),
            Some("close") => ui::close_all(),
            _ => {}
        }
        let s = state();
        format!(
            "on {} phase {} faces {:?} secs {} ballots {} winner {:?} lanterns {} stands {} window {}",
            ports::carving_on(), phase(), s.faces, s.seconds_left, s.ballots, s.winner, st().lamps.borrow().len(), st().winner_pumpkin.get().alive(), ui::open()
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_bits_of_a_face() {
        let mut f = [0u8; BYTES];
        set_bit(&mut f, 0, 0, true);
        set_bit(&mut f, 23, 23, true);
        set_bit(&mut f, 24, 0, true);
        set_bit(&mut f, -1, 3, true);
        assert!(bit(&f, 0, 0) && bit(&f, 23, 23) && !bit(&f, 1, 0));
        assert_eq!((cells(&f), f[0], f[71]), (2, 1, 128));
        set_bit(&mut f, 0, 0, false);
        assert_eq!(cells(&f), 1);
    }
}
