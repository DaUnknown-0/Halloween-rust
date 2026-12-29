//! The overview on the map key: that of the Skeld with our picture, our scale, and its buttons and counters where our rooms are.
use crate::map::{inside, mid, Def, Poly};
use crate::{art, sabotage};
use game::*;
use il2::prelude::*;

/// A box, y upwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area { pub a: Vector2, pub b: Vector2 }
impl Area {
    fn of(p: Vector2, q: Vector2) -> Area { Area { a: v2(p.x.min(q.x), p.y.min(q.y)), b: v2(p.x.max(q.x), p.y.max(q.y)) } }
    fn touches(&self, o: &Area) -> bool { o.b.x > self.a.x && o.a.x < self.b.x && o.b.y > self.a.y && o.a.y < self.b.y }
    fn moved(&self, by: Vector2) -> Area { Area { a: self.a + by, b: self.b + by } }
    fn center(&self) -> Vector2 { (self.a + self.b) * 0.5 }
    fn size(&self) -> Vector2 { self.b - self.a }
}

pub(crate) fn build(ship: ShipStatus, d: &Def) {
    let Some(prefab) = ship.MapPrefab().live() else { warning!("[Atlas/Museum] no MapPrefab"); return };
    let holder = GameObject::named("Atlas_MapTemplate");
    holder.SetActive(false);
    holder.transform().SetParent_Transform_Boolean(ship.transform(), false);
    let copy = instantiate(prefab, holder.transform());
    copy.set_name(Str::new("MuseumMap"));
    ship.set_MapPrefab(copy);
    if let Some(m) = MapBehaviour::Instance().live() { UObject::Destroy(m.gameObject()); MapBehaviour::set_Instance(MapBehaviour::NULL); }
    let space = copy.HerePoint().live().map_or(copy.transform(), |h| h.transform().parent());
    let (infected, count, tasks) = (copy.infectedOverlay(), copy.countOverlay(), copy.taskOverlay());
    let overlay = |t: Transform| (infected.alive() && t.IsChildOf(infected.transform())) || (count.alive() && t.IsChildOf(count.transform())) || (tasks.alive() && t.IsChildOf(tasks.transform()));
    let Some(back) = copy.all_in_children::<SpriteRenderer>(true).iter().find(|r| r.sprite().alive() && r.name().is("Background") && !overlay(r.transform())) else { warning!("[Atlas/Museum] minimap: no 'Background' renderer"); return };
    let b = back.bounds();
    let (lo, hi) = (space.InverseTransformPoint(b.center - b.extents).xy(), space.InverseTransformPoint(b.center + b.extents).xy());
    let (size, map) = (hi - lo, d.max - d.min);
    let scale = (map.x / size.x.abs().max(0.01)).max(map.y / size.y.abs().max(0.01));
    ship.set_MapScale(scale);
    let middle = (d.min + d.max) * 0.5;
    let shift = space.TransformVector(((lo + hi) * 0.5 - middle * (1.0 / scale)).xy0()).with_z(0.0);
    let push = |t: Transform| t.set_position(t.position() + shift);
    push(space);
    if tasks.alive() && !tasks.transform().IsChildOf(space) { push(tasks.transform()); }
    let to_map = |w: Vector2| space.TransformPoint((w * (1.0 / scale)).xy0()).xy();
    let set = |t: Transform, w: Vector2| { let p = to_map(w); t.set_position(p.xy0().with_z(t.position().z)); };

    let s = art::overview(d, map.x / scale);
    if s.alive() {
        let go = GameObject::named("Atlas_MinimapFloor");
        go.set_layer(back.gameObject().layer());
        go.transform().SetParent_Transform_Boolean(space, false);
        go.transform().set_localPosition((middle * (1.0 / scale)).xy0().with_z(space.InverseTransformPoint(back.transform().position()).z));
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(s);
        r.set_sortingLayerID(back.sortingLayerID());
        r.set_sortingOrder(back.sortingOrder());
        r.set_sharedMaterial(back.sharedMaterial());
        back.set_enabled(false);
    }
    for t in copy.all_in_children::<TextMeshPro>(true).iter() { if !overlay(t.transform()) { t.gameObject().SetActive(false); } }
    let center = |room: SystemTypes| d.rooms.iter().find(|r| r.room == room).map(|r| mid(&r.area));
    if infected.alive() {
        for r in infected.rooms().iter().filter(|r| r.alive()) {
            let gone = (r.room() == SystemTypes::Reactor && d.runaway.is_some()) || (r.room() == SystemTypes::LifeSupp && d.smoke.is_some());
            match d.map_buttons.get(&r.room()).copied().or_else(|| center(r.room())).filter(|_| !gone) { Some(w) => set(r.transform(), w), None => r.gameObject().SetActive(false) }
        }
    }
    if count.alive() && !count.CountAreas().is_null() {
        let mut list: Vec<CounterArea> = count.CountAreas().iter().filter(|a| a.alive()).collect();
        for a in &list { match center(a.RoomType()) { Some(w) => set(a.transform(), w), None => a.gameObject().SetActive(false) } }
        let have = list.len();
        if let Some(first) = list.first().copied() {
            // rooms the Skeld does not have
            for r in &d.rooms {
                if list.iter().any(|a| a.RoomType() == r.room) { continue; }
                let c = instantiate(first, first.transform().parent());
                c.set_name(Str::new(&format!("Atlas_Counter_{}", r.room)));
                c.set_RoomType(r.room);
                set(c.transform(), mid(&r.area));
                c.gameObject().SetActive(true);
                list.push(c);
            }
        }
        if list.len() > have { count.set_CountAreas(Arr::refs(&list)); }
    }
    if infected.alive() { sabotage::add_buttons(d, infected, &to_map); avoid_labels(d, infected, &to_map); }
}

fn avoid_labels(d: &Def, ov: InfectedOverlay, to_map: &dyn Fn(Vector2) -> Vector2) {
    let mut groups: Vec<Transform> = ov.rooms().iter().filter(|r| r.alive() && r.gameObject().activeSelf()).map(|r| r.transform()).collect();
    let t = ov.transform();
    groups.extend((0..t.childCount()).map(|i| t.GetChild(i)).filter(|c| c.name().to_string().starts_with(sabotage::BUTTON)));
    let boxes: Vec<Option<(Area, f32)>> = groups.iter().map(|g| extent(*g)).collect();
    for (g, by) in groups.iter().zip(shifts(d, to_map, &boxes)) { if by != Vector2::ZERO { g.set_position(g.position() + by.xy0()); } }
}
/// What a button covers, and how much room its countdown takes below.
fn extent(g: Transform) -> Option<(Area, f32)> {
    let mut a: Option<Area> = None;
    let all = g.all_in_children::<SpriteRenderer>(true);
    for r in all.iter().filter(|r| r.alive() && r.sprite().alive()) {
        let b = r.sprite().bounds();
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let p = r.transform().TransformPoint(v3(b.center.x + b.extents.x * x, b.center.y + b.extents.y * y, 0.0)).xy();
            a = Some(a.map_or(Area { a: p, b: p }, |a| Area { a: v2(a.a.x.min(p.x), a.a.y.min(p.y)), b: v2(a.b.x.max(p.x), a.b.y.max(p.y)) }));
        }
    }
    let a = a.filter(|a| a.size().x > 0.0 && a.size().y > 0.0)?;
    let timer = !g.all_in_children::<TMP_Text>(true).is_empty() || all.iter().any(|r| r.alive() && r.name().is("bomb"));
    Some((a, if timer { a.size().y * 0.5 } else { 0.0 }))
}
/// How far each button has to move so that it covers no room label and no other button. First inside its own room, then (with the countdown touching a
/// label) still there, then anywhere on the map, then anywhere.
fn shifts(d: &Def, to_map: &dyn Fn(Vector2) -> Vector2, groups: &[Option<(Area, f32)>]) -> Vec<Vector2> {
    let labels: Vec<Area> = d.labels.iter().map(|l| { let h = l.half + v2(0.25, 0.2); Area::of(to_map(l.at - h), to_map(l.at + h)) }).collect();
    if labels.is_empty() { return vec![Vector2::ZERO; groups.len()]; }
    let (zero, one) = (to_map(Vector2::ZERO), to_map(Vector2::ONE));
    let back = |p: Vector2| v2((p.x - zero.x) / (one.x - zero.x), (p.y - zero.y) / (one.y - zero.y));
    let on = |polys: &mut dyn Iterator<Item = &Poly>, p: Vector2| { let w = back(p); let mut polys = polys; Iterator::any(&mut polys, |a| inside(a, w)) };
    let walk = |p: Vector2| on(&mut d.rooms.iter().map(|r| &r.area).chain(&d.halls), p);
    let fits = |a: &Area, room: Option<&str>| {
        let (c, h) = (a.center(), a.size() * 0.35);
        (match room { Some(n) => on(&mut d.rooms.iter().filter(|r| r.name == n).map(|r| &r.area), c), None => walk(c) })
            && [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().all(|(x, y)| walk(v2(c.x + h.x * x, c.y + h.y * y)))
    };
    const WAYS: [(f32, f32); 8] = [(0.0, -1.0), (0.0, 1.0), (1.0, 0.0), (-1.0, 0.0), (0.7, -0.7), (-0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)];
    let mut placed: Vec<Area> = Vec::new();
    groups.iter().map(|g| {
        let Some((button, timer)) = g else { return Vector2::ZERO };
        let full = Area { a: v2(button.a.x, button.a.y - timer), b: button.b };
        let w = back(button.center());
        let room = d.rooms.iter().find(|r| inside(&r.area, w)).map(|r| &*r.name);
        let ok = |by: Vector2, stage: i32| {
            let (b, f) = (button.moved(by), full.moved(by));
            if placed.iter().any(|q| q.touches(&f)) || labels.iter().any(|l| l.touches(if stage == 1 { &b } else { &f })) { return false; }
            if stage <= 1 { room.is_some() && fits(&b, room) } else { stage == 3 || fits(&b, None) }
        };
        let step = button.size().x.max(button.size().y) * 0.2;
        let search = || {
            if ok(Vector2::ZERO, 0) { return Some(Vector2::ZERO); }
            for stage in 0..4 {
                if stage == 1 && ok(Vector2::ZERO, 1) { return Some(Vector2::ZERO); }
                for i in 1..=30 { for (x, y) in WAYS { let by = v2(x, y) * (step * i as f32); if ok(by, stage) { return Some(by); } } }
            }
            None
        };
        let by = search().unwrap_or(Vector2::ZERO);
        placed.push(full.moved(by));
        by
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Label, Room};
    #[test]
    fn buttons_leave_the_labels() {
        let area = vec![v2(0.0, 0.0), v2(10.0, 0.0), v2(10.0, 10.0), v2(0.0, 10.0)];
        let d = Def { rooms: vec![Room { key: "a".into(), name: "A".into(), room: SystemTypes::Admin, area }], labels: vec![Label { at: v2(5.0, 5.0), half: v2(1.0, 0.5) }], ..Def::default() };
        let at = |x: f32, y: f32, t: f32| Some((Area { a: v2(x - 0.5, y - 0.5), b: v2(x + 0.5, y + 0.5) }, t));
        let s = shifts(&d, &|p| p, &[at(5.0, 5.0, 0.0), at(2.0, 2.0, 0.5), None, at(2.0, 2.0, 0.0)]);
        // straight down past the label (0.5 + 0.2 + 0.5), in steps of 0.2
        assert!((s[0].x, s[0].y) == (0.0, 0.0) || s[0].y < -1.19 && s[0].x == 0.0, "{s:?}");
        assert!(s[0].y > -1.5);
        assert_eq!((s[1], s[2]), (Vector2::ZERO, Vector2::ZERO));
        assert!(s[3].magnitude() > 0.9, "{s:?}");
    }
}
