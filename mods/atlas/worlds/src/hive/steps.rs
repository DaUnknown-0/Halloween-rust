//! Feet in the Amberhive: whoever walks through pollen leaves golden prints for six seconds (host option), whoever wades through honey leaves sticky ones.
//! Nobody sees prints out of his sight, and nobody leaves any while he is hidden. Also: who moves near me, for bees and candles.
use super::*;
use atlas_base::{figure, options};

pub const LASTS: f32 = 6.0;
const HONEY: f32 = 1.25;
const GAP: f32 = 0.34;
const MOST: usize = 320;
const PACKET: usize = 40;
/// The player layer: it lies in the light like they do.
pub const PEOPLE: i32 = 8;
#[derive(Clone, Copy, Debug)]
struct Mark { id: u32, at: Vector2, angle: f32, born: f32 }
struct Print { mark: Mark, owner: u8, r: Gc<SpriteRenderer>, shown: Cell<bool>, step: Cell<i32> }
/// What the host knows of somebody's feet: until when there is pollen on them.
struct Coat { at: Vector2, t: f32, step: Vector2, step_t: f32, until: f32, block: f32, left: bool }
/// What this computer sees of him.
#[derive(Clone, Copy)]
struct Walker { at: Vector2, t: f32, step: Vector2, step_t: f32, moves: f32, block: f32, seen: bool }
struct State {
    pollen: RefCell<Vec<Print>>, honey: RefCell<Vec<Print>>, spare: RefCell<Vec<Gc<SpriteRenderer>>>, pending: RefCell<Vec<Mark>>, coats: RefCell<BTreeMap<u8, Coat>>, walkers: RefCell<BTreeMap<u8, Walker>>,
    away: RefCell<BTreeMap<u8, f32>>, moving: RefCell<Vec<Vector2>>, owners: RefCell<Vec<u8>>, sight: Cell<(i32, Vector2, f32)>, serial: Cell<u32>, tor: Cell<bool>, scout: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    pollen: RefCell::new(Vec::new()), honey: RefCell::new(Vec::new()), spare: RefCell::new(Vec::new()), pending: RefCell::new(Vec::new()), coats: RefCell::new(BTreeMap::new()), walkers: RefCell::new(BTreeMap::new()),
    away: RefCell::new(BTreeMap::new()), moving: RefCell::new(Vec::new()), owners: RefCell::new(Vec::new()), sight: Cell::new((-1, Vector2::ZERO, 0.0)), serial: Cell::new(0), tor: Cell::new(false), scout: Cell::new(false),
});
static F: Feature = Feature::new("hive steps", |d| d.hive.is_some(), || { S.tor.set(options::there()); S.scout.set(guard(|| il2::thunk!("sget|UnknownsCollection.Scout|abilityActive" => bool)).is_ok()); }, || {
    clear();
    S.spare.borrow_mut().clear();
    S.away.borrow_mut().clear();
    S.serial.set(0);
});
pub fn start() { place::add(&F) }
/// Everybody who walks within my sight.
pub fn moving() -> std::cell::Ref<'static, Vec<Vector2>> { S.moving.borrow() }
/// He was put somewhere else: no steps on the way.
pub fn moved(id: u8) { S.away.borrow_mut().insert(id, life::clock() + 3.0); S.coats.borrow_mut().remove(&id); S.walkers.borrow_mut().remove(&id); }
fn is_away(id: u8) -> bool { S.away.borrow().get(&id).is_some_and(|t| *t > life::clock()) }
pub fn clear() {
    for l in [&S.pollen, &S.honey] { for p in l.take() { put_away(p); } }
    S.pending.borrow_mut().clear();
    S.coats.borrow_mut().clear();
    S.walkers.borrow_mut().clear();
    S.owners.borrow_mut().clear();
    S.moving.borrow_mut().clear();
}
/// Do I see this place?
pub fn sight(p: Vector2) -> bool {
    let n = engine::frame_count();
    if S.sight.get().0 != n { S.sight.set(frame::me().zip(ShipStatus::Instance().live()).map_or((n, Vector2::ZERO, 0.0), |(m, s)| { let r = s.CalculateLightRadius(m.who.Data()); (n, m.at, r * r) })); }
    let (_, me, r) = S.sight.get();
    (p - me).sqr_magnitude() < r && place::in_view(me, p)
}
fn near(p: Vector2) -> bool { frame::me().is_some_and(|m| (p - m.at).sqr_magnitude() < 400.0) }

/// Everybody can see him walk: he is alive, not on his way through a vent or on a slide, not disguised by a role.
fn in_public(p: PlayerControl) -> bool {
    if !common::net::alive(p) || !p.Visible() || p.inVent() || p.walkingToVent() || p.inMovingPlat() || p.onLadder() || !p.gameObject().activeInHierarchy() || figure::posed(p.PlayerId()) { return false; }
    let phantom: PhantomRole = now::data(p).map_or(PhantomRole::NULL, |d| d.Role().cast());
    if phantom.alive() && (phantom.IsInvisible() || phantom.IsFading()) { return false; }
    let body = p.cosmetics().live().and_then(|c| c.currentBodySprite().some()).map_or(SpriteRenderer::NULL, |b| b.BodySprite());
    body.alive() && body.enabled() && body.gameObject().activeInHierarchy() && body.color().a >= 0.98 && !disguised(p.PlayerId())
}
fn disguised(id: u8) -> bool {
    let is = |p: PlayerControl| p.alive() && p.PlayerId() == id;
    (S.tor.get() && guard(|| (tor::Ninja::isInvisble() && is(tor::Ninja::ninja())) || tor::PropHunt::invisPlayers().has(&id)).unwrap_or(true))
        || (S.scout.get() && guard(|| il2::thunk!("sget|UnknownsCollection.Scout|abilityActive" => bool) && is(il2::thunk!("sget|UnknownsCollection.Scout|scout" => PlayerControl))).unwrap_or(true))
}

// ---------------------------------------------------------------------------------------------- the host

/// Nobody walks that far in that time: he was put there.
fn jumped(by: f32, dt: f32) -> bool { by > (0.45 + dt.max(0.01) * 8.0).min(1.4) }
impl Coat {
    fn new(at: Vector2, t: f32) -> Coat { Coat { at, t, step: at, step_t: t, until: 0.0, block: t + 0.25, left: false } }
    /// Where his next print goes, and its angle. `clear`: is nothing between the two places? Only asked when it matters.
    fn walk(&mut self, at: Vector2, now: f32, pollen: bool, clear: impl FnOnce(Vector2) -> bool) -> Option<(Vector2, f32)> {
        if now < self.t { return None; }
        let (from, dt) = (self.at, now - self.t);
        (self.at, self.t) = (at, now);
        let coated = pollen || self.until > now;
        if jumped((at - from).magnitude(), dt) || (coated && at != from && !clear(from)) { (self.until, self.step, self.block) = (0.0, at, now + 0.5); return None; }
        if now < self.block { return None; }
        if pollen { self.until = now + LASTS; }
        let d = at - self.step;
        let far = d.magnitude();
        if self.until <= now || now - self.step_t < GAP || far < 0.4 { return None; }
        self.left = !self.left;
        let side = if self.left { 0.1 } else { -0.1 };
        (self.step, self.step_t) = (at, now);
        Some((v2(at.x - d.y / far * side, at.y + d.x / far * side), d.y.atan2(d.x).to_degrees() - 90.0))
    }
}
pub fn lead() {
    let now = life::clock();
    for p in frame::all().iter() {
        let hidden = p.dead || p.in_vent || is_away(p.id);
        let mut coats = S.coats.borrow_mut();
        if hidden { coats.remove(&p.id); continue; }
        let Some(c) = coats.get_mut(&p.id) else { coats.insert(p.id, Coat::new(p.at, now)); continue };
        let pollen = life::in_pollen(p.at);
        if (pollen || c.until > now) && !in_public(p.who) { coats.remove(&p.id); continue; }
        let Some((at, angle)) = c.walk(p.at, now, pollen, |from| place::in_view(from, p.at)) else { continue };
        drop(coats);
        S.serial.set(S.serial.get() + 1);
        let m = Mark { id: S.serial.get(), at: v2(hundredth(at.x) as f32 / 100.0, hundredth(at.y) as f32 / 100.0), angle: unpack(pack(angle)), born: now };
        add(m);
        S.pending.borrow_mut().push(m);
    }
}
fn hundredth(v: f32) -> i16 { (v * 100.0).round_ties_even() as i16 }
fn pack(angle: f32) -> u8 { ((angle.rem_euclid(360.0) * (256.0 / 360.0)).round_ties_even() as i32 & 255) as u8 }
fn unpack(b: u8) -> f32 { b as f32 * (360.0 / 256.0) }
pub fn waiting() -> bool { !S.pending.borrow().is_empty() }
pub fn send_new() { let l = S.pending.take(); for part in l.chunks(PACKET) { send(part); } }
/// All of them again in packets, for whoever missed one. The next cursor, or None at the end.
pub fn send_from(first: usize) -> Option<usize> {
    let l: Vec<Mark> = S.pollen.borrow().iter().skip(first).take(PACKET).map(|p| p.mark).collect();
    if l.is_empty() { return None; }
    send(&l);
    Some(first + PACKET)
}
pub fn any() -> bool { !S.pollen.borrow().is_empty() }
fn send(l: &[Mark]) {
    rpc::send(OP, |w| {
        w.Write_Byte(life::PRINTS); w.Write_Int32(life::generation()); w.Write_Single(life::clock()); w.Write_Byte(l.len() as u8);
        for m in l { w.Write_UInt32(m.id); w.Write_UInt16(hundredth(m.at.x) as u16); w.Write_UInt16(hundredth(m.at.y) as u16); w.Write_Byte(pack(m.angle)); w.Write_Single(m.born); }
    });
}
/// Of the host. None when it makes no sense.
pub fn receive(r: MessageReader, clock: f32, n: u8) -> Option<()> {
    let d = place::map();
    if n as usize > PACKET { return None; }
    let mut l = Vec::new();
    for _ in 0..n {
        let (id, x, y, a, born) = (r.ReadUInt32(), r.ReadInt16(), r.ReadInt16(), r.ReadByte(), r.ReadSingle());
        let at = v2(x as f32 / 100.0, y as f32 / 100.0);
        if !born.is_finite() || born > clock + 0.1 || born < 0.0 || at.x < d.min.x || at.x > d.max.x || at.y < d.min.y || at.y > d.max.y { return None; }
        if clock - born < LASTS { l.push(Mark { id, at, angle: unpack(a), born }); }
        S.serial.set(S.serial.get().max(id));
    }
    for m in l { add(m); }
    Some(())
}

// ---------------------------------------------------------------------------------------------- everybody

fn print(mark: Mark, owner: u8, z: f32, size: Vector2) -> Print {
    let r = S.spare.borrow_mut().pop().map(|r| r.get()).filter(|r| r.alive()).unwrap_or_else(|| {
        let r = place::child(super::S.root.get(), "Atlas_Step", PEOPLE).add::<SpriteRenderer>();
        r.set_sprite(foot());
        place::mask(r);
        r
    });
    r.set_enabled(false);
    let t = r.transform();
    t.SetPositionAndRotation(mark.at.xy0().with_z(z), Quaternion::euler_z(mark.angle));
    t.set_localScale(v3(size.x, size.y, 1.0));
    Print { mark, owner, r: Gc::new(r), shown: Cell::new(false), step: Cell::new(-1) }
}
fn put_away(p: Print) { if p.r.alive() { p.r.set_enabled(false); S.spare.borrow_mut().push(p.r); } }
fn add(m: Mark) {
    if S.pollen.borrow().iter().any(|p| p.mark.id == m.id) { return; }
    let old = { let mut l = S.pollen.borrow_mut(); (l.len() >= MOST).then(|| l.remove(0)) };
    if let Some(p) = old { put_away(p); }
    let p = print(m, 255, place::FLOOR_Z - 1.0, v2(0.22, 0.36));
    S.pollen.borrow_mut().push(p);
}
impl Print {
    fn show(&self, on: bool) { if self.shown.replace(on) != on && self.r.alive() { self.r.set_enabled(on); } }
    fn tint(&self, c: Color) { if self.shown.get() { let step = (c.a * 255.0).round() as i32; if self.step.replace(step) != step && self.r.alive() { self.r.set_color(c); } } }
}
/// Takes out what is over.
fn sweep(of: &RefCell<Vec<Print>>, mut over: impl FnMut(usize, &Print) -> bool) {
    let mut gone = Vec::new();
    { let mut l = of.borrow_mut(); let mut i = 0; while i < l.len() { if over(i, &l[i]) { gone.push(l.remove(i)); } else { i += 1; } } }
    for p in gone { put_away(p); }
}
every_frame! { SHOW @8; while { F.live() && !(S.pollen.borrow().is_empty() && S.honey.borrow().is_empty()) } {
    stay();
    let (paused, clock, now, turn) = (frame::meeting(), life::clock(), engine::time(), engine::frame_count() as usize % 4);
    let on = life::pollen();
    sweep(&S.pollen, |i, p| {
        let age = clock - p.mark.born;
        if age >= LASTS || !on { return true; }
        if paused || !life::synced() { p.show(false); } else if i % 4 == turn { p.show(sight(p.mark.at)); }
        p.tint(Color::new(1.0, 0.7, 0.12, 0.82 * ((LASTS - age) / 1.2).clamp(0.0, 1.0)));
        false
    });
    let owners = S.owners.borrow();
    sweep(&S.honey, |i, p| {
        let age = now - p.mark.born;
        if age >= HONEY || (i % 4 == turn && (!owners.contains(&p.owner) || !sight(p.mark.at))) { return true; }
        p.show(!paused);
        p.tint(Color::new(0.85, 0.48, 0.1, 0.45 * (1.0 - age / HONEY)));
        false
    });
} }
// who moves within my sight, and who leaves honey behind
every_frame! { LOOK @4; while { F.live() } {
    if frame::meeting() { S.moving.borrow_mut().clear(); S.owners.borrow_mut().clear(); return; }
    let (now, mut moving, mut owners) = (engine::time(), Vec::new(), Vec::new());
    let sticky = !S.honey.borrow().is_empty() || flood_now().is_some();
    for p in frame::all().iter() {
        let old = S.walkers.borrow().get(&p.id).copied();
        let forget = || { S.walkers.borrow_mut().remove(&p.id); };
        if p.dead || p.in_vent || is_away(p.id) || !near(p.at) { forget(); continue; }
        // whoever stands still matters to nothing here
        if let Some(mut w) = old.filter(|w| w.at == p.at && now >= w.moves && !sticky) { w.t = now; S.walkers.borrow_mut().insert(p.id, w); continue; }
        // remembered too: nobody has to look for him again before he moves
        let new = |seen| Walker { at: p.at, t: now, step: p.at, step_t: now, moves: 0.0, block: now + 0.25, seen };
        if !sight(p.at) || !in_public(p.who) { S.walkers.borrow_mut().insert(p.id, new(false)); continue; }
        owners.push(p.id);
        let old = old.filter(|w| w.seen);
        let mut w = old.unwrap_or_else(|| new(true));
        if old.is_some() { if let Some(m) = w.walk(p.at, now, &mut moving) { drip(m, p.id); } }
        S.walkers.borrow_mut().insert(p.id, w);
    }
    *S.moving.borrow_mut() = moving;
    *S.owners.borrow_mut() = owners;
} }
impl Walker {
    fn walk(&mut self, at: Vector2, now: f32, moving: &mut Vec<Vector2>) -> Option<Mark> {
        let (from, dt) = (self.at, now - self.t);
        (self.at, self.t) = (at, now);
        let far = (at - from).magnitude();
        if far > 0.0 && (jumped(far, dt) || !place::in_view(from, at)) { (self.step, self.moves, self.block) = (at, 0.0, now + 0.5); return None; }
        if now < self.block { return None; }
        if far > 0.01 { self.moves = now + 0.16; }
        if self.moves > now { moving.push(at); }
        let d = at - self.step;
        if now - self.step_t < 0.24 || d.sqr_magnitude() < 0.12 || !wet(at) { return None; }
        (self.step, self.step_t) = (at, now);
        Some(Mark { id: 0, at, angle: d.y.atan2(d.x).to_degrees() - 90.0, born: now })
    }
}
fn drip(m: Mark, owner: u8) {
    let p = print(m, owner, place::FLOOR_Z - 0.95, v2(0.19, 0.32));
    p.show(true);
    let old = { let mut l = S.honey.borrow_mut(); l.push(p); (l.len() > 96).then(|| l.remove(0)) };
    if let Some(p) = old { put_away(p); }
}
fn foot() -> Sprite {
    life::drawn(100, 24, 40, |x, y| {
        let sole = x * x / 0.48 + (y - 0.24) * (y - 0.24) / 0.42;
        let heel = x * x / 0.31 + (y + 0.63) * (y + 0.63) / 0.06;
        Color::WHITE.alpha(((1.0 - sole.min(heel)) * 6.0).clamp(0.0, 1.0))
    })
}
pub fn state() -> String { format!("{} prints, {} sticky, {} walk", S.pollen.borrow().len(), S.honey.borrow().len(), S.moving.borrow().len()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_who_was_in_the_pollen_leaves_prints() {
        let mut c = Coat::new(v2(0.0, 0.0), 0.0);
        let mut n = Vec::new();
        for i in 1..200 { let t = i as f32 * 0.08; if let Some(p) = c.walk(v2(t * 2.5, 0.0), t, t > 1.0 && t < 1.5, |_| true) { n.push((t, p)); } }
        // for six seconds after the last pollen, about three a second, left and right of the way
        assert!(n[0].0 > 1.0 && n.last().unwrap().0 < 7.6 && n.len() > 14 && n.len() < 19, "{} {:?}", n.len(), n.last());
        assert!((n[0].1.0.y - 0.1).abs() < 1e-5 && (n[1].1.0.y + 0.1).abs() < 1e-5 && n[0].1.1 == -90.0);
    }
    #[test]
    fn who_is_put_somewhere_else_loses_it() {
        let mut c = Coat::new(v2(0.0, 0.0), 0.0);
        for i in 1..10 { c.walk(v2(i as f32 * 0.2, 0.0), i as f32 * 0.08, true, |_| true); }
        assert!(c.until > 1.0);
        assert!(c.walk(v2(20.0, 0.0), 0.8, false, |_| true).is_none() && c.until == 0.0);
    }
    #[test]
    fn angles_travel_as_a_byte() { assert_eq!((pack(-90.0), pack(359.9), unpack(64), hundredth(-3.456)), (192, 0, 90.0, -346)); }
}
