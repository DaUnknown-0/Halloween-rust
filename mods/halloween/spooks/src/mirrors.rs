//! The haunted mirrors (C# `HwMirrors`): they show who stands before them as a dim bean, and fog up after a moment.
use crate::art::{self, rgb, rgba};
use crate::rays;
use crate::shared::*;
use hw_base::options::mirrors as o;
use season::canvas::Canvas;
use season::dice::Seeded;

const WIDTH: f32 = 0.8;
const PIC: (f32, f32) = (160.0, 220.0);
const GLASS_X: (f32, f32) = (30.0, 130.0);
const GLASS_Y: (f32, f32) = (30.0, 170.0);
const fn u(px: f32) -> f32 { px / PIC.0 * WIDTH }
const GLASS_CENTER: Vector2 = v2(0.0, u(PIC.1 - (GLASS_Y.0 + GLASS_Y.1) * 0.5));
const GLASS: Vector2 = v2(u(GLASS_X.1 - GLASS_X.0), u(GLASS_Y.1 - GLASS_Y.0));
const REACH: f32 = 2.6;
const SHOWN: usize = 3;

struct Reflection { body: Held<SpriteRenderer>, shade: Held<SpriteRenderer>, visor: Held<SpriteRenderer> }
struct Mirror { foot: Vector2, room: String, root: Held<GameObject>, fog: Held<SpriteRenderer>, images: Vec<Reflection>, seen_since: f32, fog_until: f32, fog_start: f32, last: Vec<(u8, Vector2)> }
struct State { mirrors: RefCell<Vec<Mirror>>, root: Held<GameObject>, ship: Cell<usize>, map: RefCell<Option<String>>, shown: Cell<usize> }
static S: MainCell<State> = MainCell::new(State { mirrors: RefCell::new(Vec::new()), root: Held::new(GameObject::NULL), ship: Cell::new(0), map: RefCell::new(None), shown: Cell::new(0) });

fn enabled() -> bool { o::ON.bool() }
fn fog_time() -> f32 { [0.0, 5.0, 10.0, 15.0][o::FOG.sel().clamp(0, 3) as usize] }
fn atlas_map() -> Option<String> { common::atlas::key().map(String::from) }
/// The foot of every mirror that stands.
pub(crate) fn feet() -> Vec<Vector2> { S.mirrors.borrow().iter().map(|m| m.foot).collect() }

struct Hit { point: Vector2, up: f32, collider: Collider2D }
/// The nearest solid thing on the way; on a map of Atlas only its walls count.
fn first_hit(from: Vector2, way: Vector2, len: f32, atlas: bool) -> Option<Hit> {
    let hits = rays::ray(from, way, len, season::spots::mask());
    hits.slice().iter().map(|h| (h, rays::collider(h)))
        .find(|(_, c)| c.alive() && (!atlas || c.gameObject().name().to_string().starts_with("Wall_")))
        .map(|(h, collider)| Hit { point: h.m_Point, up: h.m_Normal.y, collider })
}
pub(crate) fn is_door(c: Collider2D) -> bool {
    if !c.alive() { return false; }
    let mut t = c.transform();
    while t.alive() {
        if t.gameObject().get::<OpenableDoor>().alive() { return true; }
        t = t.parent();
    }
    c.gameObject().name().to_string().to_lowercase().contains("door")
}
fn contains(room: PlainShipRoom, p: Vector2) -> bool { room.roomArea().live().is_some_and(|a| a.OverlapPoint(p)) }
/// A free stretch of wall to the north of `p`, wide enough for the frame.
fn north_wall(room: Option<PlainShipRoom>, p: Vector2, atlas: bool) -> Option<Vector2> {
    let hit = first_hit(p, v2(0.0, 1.0), 12.0, atlas)?;
    if hit.up > -0.8 || is_door(hit.collider) { return None; }
    let wall = hit.point.y;
    for dx in [-WIDTH * 0.5, WIDTH * 0.5] {
        let side = first_hit(v2(hit.point.x + dx, wall - 0.4), v2(0.0, 1.0), 1.0, atlas)?;
        if (side.point.y - wall).abs() > 0.08 || is_door(side.collider) { return None; }
    }
    if season::spots::blocked(v2(hit.point.x, wall - 0.55), 0.3) { return None; }
    if room.is_some_and(|r| r.roomArea().alive() && !contains(r, v2(hit.point.x, wall - 0.3))) { return None; }
    Some(v2(hit.point.x, wall + 0.02))
}
fn wall_of(room: PlainShipRoom, atlas: bool) -> Option<Vector2> {
    let b = room.roomArea().live()?.bounds();
    let (min, size) = (v2(b.center.x - b.extents.x, b.center.y - b.extents.y), v2(b.extents.x * 2.0, b.extents.y * 2.0));
    for fy in [0.45, 0.3, 0.6] {
        for fx in [0.5, 0.38, 0.62, 0.25, 0.75] {
            let p = v2(min.x + size.x * fx, min.y + size.y * fy);
            if !contains(room, p) || season::spots::blocked(p, 0.3) { continue; }
            if let Some(w) = north_wall(Some(room), p, atlas) { return Some(w); }
        }
    }
    None
}
fn area(r: PlainShipRoom) -> f32 { r.roomArea().live().map_or(0.0, |a| { let b = a.bounds(); b.extents.x * b.extents.y * 4.0 }) }
fn find_spots(ship: ShipStatus, map: Option<&str>) -> Vec<(Vector2, String)> {
    let mut spots: Vec<(Vector2, String)> = Vec::new();
    let mut rooms: Vec<PlainShipRoom> = ship.AllRooms().iter().filter(|r| r.alive() && r.roomArea().alive() && r.RoomId() != SystemTypes::Outside && r.RoomId() != SystemTypes::Hallway).collect();
    let atlas = map.is_some();
    if map == Some("villa") {
        let root = GameObject::Find("Atlas_Props");
        if !root.alive() { return spots; }
        for r in root.all_in_children::<SpriteRenderer>(false).iter().filter(|r| r.alive()) {
            if !r.gameObject().name().to_string().to_lowercase().starts_with("prop_schminktisch") { continue; }
            let b = r.bounds();
            let (low, high) = (b.center.y - b.extents.y, b.center.y + b.extents.y);
            let room = season::place::room_at(v2(b.center.x, low));
            let foot = north_wall(room, v2(b.center.x, low - 0.3), true).unwrap_or(v2(b.center.x, high - 0.15));
            if spots.iter().all(|s| (s.0 - foot).sqr_magnitude() > 4.0) { spots.push((foot, room.map_or_else(|| "?".into(), |r| format!("{:?}", r.RoomId())))); }
        }
        return spots;
    }
    if map == Some("graveyard") {
        let chapel = rooms.iter().copied().find(|r| r.RoomId() == SystemTypes::Cafeteria);
        if let Some(w) = chapel.and_then(|r| wall_of(r, true)) { spots.push((w, "chapel".into())); }
        return spots;
    }
    let want = if atlas { 2 } else { 3 };
    rooms.sort_by(|a, b| area(*b).total_cmp(&area(*a)).then(a.RoomId().0.cmp(&b.RoomId().0)));
    for r in rooms {
        if spots.len() >= want { break; }
        let Some(w) = wall_of(r, atlas) else { continue };
        if spots.iter().any(|s| (s.0 - w).sqr_magnitude() < 8.0 * 8.0) { continue; }
        spots.push((w, format!("{:?}", r.RoomId())));
    }
    spots
}

fn part(parent: GameObject, name: &str, s: Sprite, local: Vector3) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(11);
    go.transform().SetParent_Transform_Boolean(parent.transform(), false);
    go.transform().set_localPosition(local);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    r
}
fn build(root: GameObject, foot: Vector2, room: String, style: &str) -> Mirror {
    let feet = now::me().map_or(0.36, season::place::feet_offset);
    let go = GameObject::named(&format!("mirror_{room}"));
    go.set_layer(11);
    go.transform().SetParent_Transform_Boolean(root.transform(), false);
    go.transform().set_position(v3(foot.x, foot.y, (foot.y + feet) / 1000.0));
    let c = GLASS_CENTER;
    part(go, "glass", glass(), v3(c.x, c.y, 0.0));
    let images = (0..SHOWN).map(|i| {
        let body = part(go, &format!("refl{i}"), bean(0), v3(0.0, 0.0, -0.00002 - i as f32 * 0.000004));
        let shade = part(body.gameObject(), "shade", bean(1), v3(0.0, 0.0, -0.000001));
        let visor = part(body.gameObject(), "visor", bean(2), v3(0.0, 0.0, -0.000002));
        for r in [body, shade, visor] { r.set_enabled(false); }
        Reflection { body: Held::new(body), shade: Held::new(shade), visor: Held::new(visor) }
    }).collect();
    let fog = part(go, "fog", fog_sprite(), v3(c.x, c.y, -0.00004));
    fog.set_color(Color::new(1.0, 1.0, 1.0, 0.0));
    part(go, "frame", frame(style), v3(0.0, 0.0, -0.00005));
    Mirror { foot, room, root: Held::new(go), fog: Held::new(fog), images, seen_since: -1.0, fog_until: -1.0, fog_start: -1.0, last: Vec::new() }
}
fn standing() -> bool { !S.mirrors.borrow().is_empty() || S.root.get().live().is_some() }
pub(crate) fn clear() {
    for m in S.mirrors.take() { if let Some(g) = m.root.get().live() { UObject::Destroy(g); } }
    if let Some(r) = S.root.get().live() { UObject::Destroy(r); }
    S.root.set(GameObject::NULL);
    S.ship.set(0);
    *S.map.borrow_mut() = None;
}
fn ensure_placed() {
    let Some(ship) = ShipStatus::Instance().live() else { return };
    if common::atlas::building() { return; }
    let map = atlas_map();
    let same = S.ship.get() == ship.0 as usize && *S.map.borrow() == map && S.mirrors.borrow().first().is_none_or(|m| m.root.get().alive());
    if same { return; }
    clear();
    S.ship.set(ship.0 as usize);
    *S.map.borrow_mut() = map.clone();
    let map = map.as_deref();
    if map.is_some_and(|m| m != "villa" && m != "graveyard" && !o::ATLAS.bool()) {
        SEASON.info(format!("[Halloween/Mechanics] mirrors: none on Atlas map {} (option).", map.unwrap_or("")));
        return;
    }
    let style = match map { Some("villa") => "villa", Some("graveyard") => "graveyard", _ => "vanilla" };
    let root = GameObject::named("HauntedMirrors");
    root.set_layer(11);
    S.root.set(root);
    let list: Vec<Mirror> = find_spots(ship, map).into_iter().map(|(foot, room)| build(root, foot, room, style)).collect();
    let line: Vec<String> = list.iter().map(|m| format!("{} ({:.2}, {:.2})", m.room, m.foot.x, m.foot.y)).collect();
    SEASON.info(format!("[Halloween/Mechanics] mirrors: {} on {}: {}", list.len(), map.map_or_else(|| ship.name().to_string(), str::to_string), line.join(", ")));
    *S.mirrors.borrow_mut() = list;
}
fn reflectable(p: PlayerControl) -> bool {
    common::net::alive(p) && !p.inVent() && !guard(|| tor::Ninja::isInvisble() && tor::Ninja::ninja().same(p)).unwrap_or(false)
}
every_frame! { TICK; while { standing() || o::ON.bool() } { tick() } }
fn tick() {
    if !enabled() || !season::place::in_round() {
        if standing() { clear(); }
        S.shown.set(0);
        return;
    }
    ensure_placed();
    if S.mirrors.borrow().is_empty() { return; }
    let players: Vec<PlayerControl> = if crate::omens::in_meeting() { Vec::new() } else { now::players().into_iter().filter(|p| reflectable(*p)).collect() };
    let positions: Vec<(PlayerControl, Vector2)> = players.into_iter().map(|p| (p, p.GetTruePosition())).collect();
    let (t, fog) = (engine::time(), fog_time());
    let mut shown = 0;
    let mut list = S.mirrors.take();
    for m in &mut list {
        if !m.root.get().alive() { continue; }
        let front = m.foot + v2(0.0, -0.55);
        let mut near: Vec<(PlayerControl, f32, Vector2)> = positions.iter().map(|&(p, pos)| (p, (pos - front).magnitude(), pos)).filter(|e| e.1 < REACH && e.2.y < m.foot.y + 0.2).collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        near.truncate(SHOWN);
        if m.fog_until <= t && fog > 0.0 {
            if near.is_empty() { m.seen_since = -1.0; } else if m.seen_since < 0.0 { m.seen_since = t; }
            if m.seen_since > 0.0 && t - m.seen_since > 1.5 { m.fog_start = t; m.fog_until = t + fog; m.seen_since = -1.0; }
        }
        let fog_alpha = if m.fog_until > t { ((t - m.fog_start) / 0.8).clamp(0.0, 1.0) * ((m.fog_until - t) / 1.2).clamp(0.0, 1.0) } else { 0.0 };
        if let Some(f) = m.fog.get().live() { f.set_color(rgba(0.92, 0.94, 0.97, 0.88 * fog_alpha)); }
        for (i, image) in m.images.iter().enumerate() {
            let (Some(body), Some(shade), Some(visor)) = (image.body.get().live(), image.shade.get().live(), image.visor.get().live()) else { continue };
            let Some(&(p, d, pos)) = near.get(i) else { for r in [body, shade, visor] { r.set_enabled(false); } continue };
            let color = now::data(p).map_or(0, |d| d.DefaultOutfit().ColorId());
            let of = |a: Arr<Color32>, or: Color| usize::try_from(color).ok().and_then(|c| a.slice().get(c).copied()).map_or(or, Color::from);
            let (c_body, c_shade) = (of(Palette::PlayerColors(), Color::WHITE), of(Palette::ShadowColors(), Color::rgb(0.5, 0.5, 0.5)));
            let k = (d / REACH).clamp(0.0, 1.0);
            let size = art::lerp(0.62, 0.44, k) * (GLASS.y / 0.85).min(1.0);
            let x = ((pos.x - m.foot.x) * 0.45).clamp(-GLASS.x * 0.5 + size * 0.42, (GLASS.x * 0.5 - size * 0.42).max(-GLASS.x * 0.5 + size * 0.42));
            let id = p.PlayerId();
            let moving = match m.last.iter_mut().find(|l| l.0 == id) {
                Some(l) => { let moved = (pos - l.1).sqr_magnitude() > 0.00002; l.1 = pos; moved }
                None => { m.last.push((id, pos)); false }
            };
            let bob = if moving { (t * 11.0 + id as f32).sin().abs() * 0.025 } else { 0.0 };
            let y = GLASS_CENTER.y - GLASS.y * 0.5 + size * 0.5 + 0.03 + bob + k * 0.08;
            let flip = p.cosmetics().live().is_some_and(|c| c.FlipX());
            body.transform().set_localPosition(v3(x, y, body.transform().localPosition().z));
            body.transform().set_localScale(v3(if flip { -size } else { size }, size, 1.0));
            let a = ((REACH - d) / 0.6).clamp(0.0, 1.0) * 0.9 * (1.0 - fog_alpha);
            body.set_color(c_body.alpha(a));
            shade.set_color(c_shade.alpha(a));
            visor.set_color(rgba(0.66, 0.80, 0.86, a));
            for r in [body, shade, visor] { r.set_enabled(a > 0.01); }
            if a > 0.01 { shown += 1; }
        }
    }
    *S.mirrors.borrow_mut() = list;
    S.shown.set(shown);
}

fn bean(which: usize) -> Sprite {
    art::drawn(&format!("mirror:bean{which}"), 1.0, v2(0.5, 0.5), || {
        let mut c = Canvas::new(128, 128);
        let w = Color::WHITE;
        match which {
            0 => {
                c.ellipse(58.0, 74.0, 34.0, 42.0, w);
                c.rect(24.0, 30.0, 92.0, 74.0, w);
                c.ellipse(96.0, 64.0, 12.0, 24.0, w);
                c.ellipse(38.0, 22.0, 13.0, 14.0, w);
                c.ellipse(76.0, 22.0, 13.0, 14.0, w);
                c.outline(rgb(0.05, 0.05, 0.07), 4);
            }
            1 => {
                c.rect(24.0, 30.0, 92.0, 46.0, w);
                c.ellipse(98.0, 56.0, 9.0, 18.0, w);
                c.ellipse(38.0, 20.0, 11.0, 10.0, w);
                c.ellipse(76.0, 20.0, 11.0, 10.0, w);
            }
            _ => {
                c.ellipse(44.0, 82.0, 24.0, 14.0, rgb(0.05, 0.05, 0.07));
                c.ellipse(44.0, 82.0, 21.0, 11.0, w);
                c.ellipse(38.0, 86.0, 9.0, 4.0, w);
            }
        }
        c
    })
}
fn frame(style: &str) -> Sprite { art::sized("mirror", &format!("mirror_{style}.png"), WIDTH, v2(0.5, 0.0), || draw_frame(style)) }
fn glass() -> Sprite { art::sized("mirror", "mirror_glass.png", GLASS.x, v2(0.5, 0.5), || draw_glass().texture()) }
fn fog_sprite() -> Sprite {
    art::drawn("mirror:fog", GLASS.x, v2(0.5, 0.5), || {
        let mut c = Canvas::new(100, 140);
        let mut rng = Seeded::new(3);
        for _ in 0..70 {
            let (x, y, r) = (rng.unit() as f32 * 100.0, rng.unit() as f32 * 140.0, 8.0 + rng.unit() as f32 * 16.0);
            c.disc(x, y, r, rgba(1.0, 1.0, 1.0, 0.22));
        }
        for i in 0..9 {
            let (x, y) = (8.0 + i as f32 * 10.5, 20.0 + rng.unit() as f32 * 80.0);
            c.line(x, y, x + 1.0, y - 14.0 - rng.unit() as f32 * 18.0, 1.5, rgba(0.75, 0.82, 0.9, 0.5));
        }
        c
    })
}
/// The frame around the glass: nothing may be painted where the glass is, so every box is drawn in four strips.
fn draw_frame(style: &str) -> Texture2D {
    let (frame, dark, light) = match style {
        "villa" => (rgb(0.78, 0.60, 0.26), rgb(0.45, 0.32, 0.12), rgb(0.95, 0.82, 0.45)),
        "graveyard" => (rgb(0.42, 0.44, 0.42), rgb(0.22, 0.24, 0.23), rgb(0.62, 0.64, 0.60)),
        _ => (rgb(0.70, 0.72, 0.76), rgb(0.38, 0.40, 0.45), rgb(0.90, 0.92, 0.95)),
    };
    let mut c = Canvas::new(PIC.0 as i32, PIC.1 as i32);
    let ring = |c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, col: Color| {
        c.rect(x0, y0, x1, 50.0, col);
        c.rect(x0, 190.0, x1, y1, col);
        c.rect(x0, 50.0, 30.0, 190.0, col);
        c.rect(130.0, 50.0, x1, 190.0, col);
    };
    ring(&mut c, 18.0, 34.0, 142.0, 206.0, dark);
    ring(&mut c, 21.0, 37.0, 139.0, 203.0, frame);
    ring(&mut c, 24.0, 40.0, 136.0, 200.0, light);
    ring(&mut c, 27.0, 44.0, 133.0, 196.0, frame);
    match style {
        "villa" => {
            c.ellipse(80.0, 208.0, 30.0, 10.0, frame);
            c.ring(80.0, 208.0, 30.0, 10.0, 2.0, dark);
            c.disc(80.0, 216.0, 4.0, light);
            c.disc(22.0, 204.0, 6.0, frame);
            c.disc(138.0, 204.0, 6.0, frame);
        }
        "graveyard" => {
            c.tri(52.0, 206.0, 108.0, 206.0, 80.0, 219.0, frame);
            c.disc(80.0, 210.0, 3.0, dark);
        }
        _ => c.rect(64.0, 206.0, 96.0, 212.0, frame),
    }
    c.rect(14.0, 26.0, 146.0, 36.0, dark);
    c.rect(16.0, 28.0, 144.0, 34.0, frame);
    c.outline(rgba(0.05, 0.04, 0.04, 0.9), 2);
    common::ui::paint_colors(c.w, c.h, |x, y| {
        let (x, y) = (x as i32, c.h - 1 - y as i32);
        if (31..129).contains(&x) && (51..189).contains(&y) { Color::CLEAR } else { c.at(x, y) }
    })
}
fn draw_glass() -> Canvas {
    let mut c = Canvas::new(100, 140);
    for y in 0..140 {
        let t = y as f32 / 139.0;
        c.rect(0.0, y as f32, 100.0, y as f32 + 1.0, rgb(art::lerp(0.10, 0.20, t), art::lerp(0.13, 0.24, t), art::lerp(0.18, 0.32, t)));
    }
    c.tri(8.0, 140.0, 30.0, 140.0, -40.0, 20.0, rgba(1.0, 1.0, 1.0, 0.10));
    c.tri(-40.0, 20.0, -18.0, 20.0, 30.0, 140.0, rgba(1.0, 1.0, 1.0, 0.10));
    c.tri(44.0, 140.0, 54.0, 140.0, 4.0, 40.0, rgba(1.0, 1.0, 1.0, 0.07));
    c
}

patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { clear() } }

il2::on_test! {
    // hmirror: what stands. hmirror <i> [dx] [dy]: puts me before mirror i
    "hmirror" => |a| {
        if let Some(i) = a.first().and_then(|x| x.parse::<usize>().ok()) {
            let n = |k: usize, or: f32| a.get(k).and_then(|x| x.parse::<f32>().ok()).unwrap_or(or);
            let foot = S.mirrors.borrow().get(i).map(|m| m.foot);
            if let (Some(f), Some(me)) = (foot, now::me()) { me.NetTransform().RpcSnapTo(f + v2(n(1, 0.0), n(2, -0.6))); }
        }
        let l: Vec<String> = S.mirrors.borrow().iter().map(|m| format!("{} {:.2},{:.2} fog {:.1}", m.room, m.foot.x, m.foot.y, (m.fog_until - engine::time()).max(0.0))).collect();
        format!("on {} mirrors {} [{}] reflections {}", enabled(), l.len(), l.join("; "), S.shown.get())
    };
}

