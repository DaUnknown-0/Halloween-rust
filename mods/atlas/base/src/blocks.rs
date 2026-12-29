//! What stands where a console of the game stood: our picture, a body one bumps into, and the reach that goes with it.
use crate::map::{Block, Def};
use crate::place::{self, child, depth, FLOOR_Z, SHIP, SHORT};
use crate::{art, build};
use game::*;
use il2::prelude::*;
use std::rc::Rc;

#[derive(Clone, Copy, Default)]
struct Reach { console: usize, far: bool, wall: Option<Vector2> }
static REACHES: MainCell<RefCell<Vec<Reach>>> = MainCell::new(RefCell::new(Vec::new()));
pub(crate) fn gone() { REACHES.borrow_mut().clear() }
fn reach(c: Console, f: impl FnOnce(&mut Reach)) {
    let mut l = REACHES.borrow_mut();
    let i = l.iter().position(|r| r.console == c.0 as usize).unwrap_or_else(|| { l.push(Reach { console: c.0 as usize, ..Reach::default() }); l.len() - 1 });
    f(&mut l[i]);
}
/// These are measured from another point, because the body of the furniture or a wall is in the way of the usual one.
pub(crate) fn wall_check(d: &Def, key: &str, c: Console) {
    let bee = d.world == "amberhive" || d.key.starts_with("amberhive");
    let at = match (&*d.key, key) {
        ("museum", "Security/FixWiringConsole/5") => v2(0.0, -0.3),
        ("park", "Admin/FixWiringConsole/2" | "Electrical/CalibrateConsole/0" | "LifeSupp/CleanFilterConsole/0" | "Storage/gasCanConsole/0" | "UpperEngine/FuelEngineConsole/0")
        | ("wald", "Security/FixWiringConsole/5" | "LowerEngine/FuelEngineConsole/0") => Vector2::ZERO,
        (_, "Admin/NoOxyConsole/1" | "LowerEngine/AlignEngineConsole/1" | "UpperEngine/AlignEngineConsole/0") if bee => Vector2::ZERO,
        (_, "Storage/gasCanConsole/0") if bee && !d.stairs.is_empty() => Vector2::ZERO,
        _ => return,
    };
    reach(c, |r| r.wall = Some(at));
}
// Consoles ignore walls here (`checkWalls` is off, their own furniture would be one). Instead: nothing between the player and a point just before the console.
patch! { CAN_USE = Console::M_CanUse, (this: Console, pc: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { place::active() } postfix @LAST {
    let (mut yes, maybe) = unsafe { (*can, *could) };
    if !yes && !maybe { return; }
    let Some(o) = pc.some().and_then(|p| p.Object().live()) else { return };
    let (from, at) = (o.GetTruePosition(), this.transform().position().xy());
    let r = REACHES.borrow().iter().find(|r| r.console == this.0 as usize).copied().unwrap_or_default();
    if yes && r.far && distance > 1.0 && PhysicsHelpers::AnythingBetween(from, at + r.wall.unwrap_or(Vector2::ZERO), 1 << SHIP, false) { yes = false; unsafe { *can = false; } }
    if !yes && !maybe { return; }
    let to = match r.wall { Some(w) => at + w, None => { let d = from - at; let len = d.magnitude(); if len < 0.05 { return; } at + d * ((len * 0.5).min(0.4) / len) } };
    if PhysicsHelpers::AnythingBetween(from, to, Constants::ShipOnlyMask(), false) { unsafe { *can = false; *could = false; } distance = f32::MAX; }
} }

/// Sorted like a player who stands there.
pub fn stand(t: Transform) { let p = t.position(); t.set_position(p.with_z(depth(p.y) - 0.0001)); }
/// Nobody bumps into the old furniture any more, but it still has a trigger to be found by.
pub fn soften(o: GameObject) {
    let mut trigger = false;
    for c in o.all::<Collider2D>().iter().filter(|c| c.alive() && c.enabled()) { if c.isTrigger() { trigger = true; } else { c.set_enabled(false); } }
    if trigger { return; }
    let c = o.add::<CircleCollider2D>();
    c.set_isTrigger(true);
    c.set_radius(0.3 / o.transform().lossyScale().x.max(0.0001));
}
pub fn marker(o: GameObject, m: Material) -> SpriteRenderer {
    let go = child(o, "Atlas_ConsoleMarker", SHORT);
    place::unscale(go.transform(), o.transform());
    go.transform().set_localPosition(v3(0.0, 0.0, 0.001));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(art::marker());
    if m.alive() { r.set_sharedMaterial(m); }
    r
}

/// One picture of the sheets of the map: `Door/N1`, `Vent/3/1`, `Camera/0/on`, `Admin/FixWiringConsole/2`. NULL if the map has none (or it is not here yet).
pub fn picture(d: &Def, key: &str, scale: f32) -> Sprite {
    let Some(b) = d.blocks.get(key) else { return Sprite::NULL };
    let t = art::picture(&art::consoles_name(d, b.cut.atlas));
    if t.alive() { place::keep(piece(t, b, d.prop_ppm * scale)) } else { Sprite::NULL }
}
fn piece(t: Texture2D, b: &Block, ppu: f32) -> Sprite { let c = &b.cut; art::cut(t, Rect::new(c.x as f32, c.y as f32, c.w as f32, c.h as f32), b.pivot, ppu) }
/// The picture and its animation: `key`, `key/1`, `key/2` ..
pub fn pictures(d: &Def, key: &str, scale: f32) -> Vec<Sprite> {
    let first = picture(d, key, scale);
    if !first.alive() { return Vec::new(); }
    let mut l = vec![first];
    l.extend((1..).map(|k| picture(d, &format!("{key}/{k}"), scale)).take_while(|s| s.alive()));
    l
}
/// The name of the sheet a picture is on, while that has not been downloaded.
pub fn missing(d: &Def, key: &str) -> Option<String> { let n = art::consoles_name(d, d.blocks.get(key)?.cut.atlas); (!art::is_loaded(&n)).then_some(n) }

const ON_THE_FLOOR: &str = "MedBay/MedScanner/0";
/// Puts the picture for `key` where the object stands. `late` gets the new renderer if the picture is downloaded later.
pub fn apply(o: GameObject, key: &str, now: SpriteRenderer, outline: Material, late: Option<Box<dyn FnOnce(SpriteRenderer)>>) -> SpriteRenderer { put(o, key, now, outline, late, true) }
fn put(o: GameObject, key: &str, now: SpriteRenderer, outline: Material, late: Option<Box<dyn FnOnce(SpriteRenderer)>>, body: bool) -> SpriteRenderer {
    let d: Rc<Def> = place::map();
    let Some(b) = d.blocks.get(key) else { return now };
    let name = art::consoles_name(&d, b.cut.atlas);
    let t = art::picture(&name);
    if !t.alive() {
        if let Some(f) = late { let (o, now, outline, key) = (Gc::new(o), Gc::new(now), Gc::new(outline), key.to_string()); build::later(name, move || if o.alive() { f(put(o.get(), &key, now.get(), outline.get(), None, false)) }); }
        return now;
    }
    let own = now.live().map(|r| r.sharedMaterial()).filter(|m| m.alive()).unwrap_or(outline);
    for r in o.all_in_children::<SpriteRenderer>(true).iter() { r.set_enabled(false); }
    let go = child(o, "Atlas_Block", SHORT);
    place::unscale(go.transform(), o.transform());
    let p = o.transform().position();
    let floor = key == ON_THE_FLOOR;
    let line = backed(&d, p.xy());
    go.transform().set_position(p.with_z(if floor { FLOOR_Z - 1.0 } else { depth(line) - 0.0002 }));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(place::keep(piece(t, b, d.prop_ppm)));
    if own.alive() { r.set_sharedMaterial(own); }
    if !body || floor { return r; }
    let foot = match d.footprints.get(key) {
        Some(f) => (f.len() == 4 && f[2] > f[0] && f[3] > f[1]).then(|| (f[0], f[1], f[2], f[3])),
        None => match art::mask(&name) {
            Some(m) => footprint(&|x, y| m.at(x, y), b, d.prop_ppm, line - p.y, !key.contains("FixWiring") && !key.contains("HandConsole")),
            None if line <= p.y + 0.001 => { let (w, h) = (b.cut.w as f32 / d.prop_ppm * 0.7, (b.cut.h as f32 / d.prop_ppm * (1.0 - b.pivot.y) * 0.6).clamp(0.25, 0.8)); Some((-w / 2.0, 0.05, w / 2.0, 0.05 + h)) }
            None => None,
        },
    };
    let Some((x0, y0, x1, y1)) = foot else { return r };
    let c = go.add::<BoxCollider2D>();
    c.set_size(v2(x1 - x0, y1 - y0));
    c.set_offset(v2((x0 + x1) / 2.0, (y0 + y1) / 2.0));
    // from the other side of it one has to reach over the furniture
    let need = (y1 + 0.65).min(1.6);
    if let Some(con) = o.get::<Console>().live().filter(|c| c.usableDistance() < need) { con.set_usableDistance(need); reach(con, |r| r.far = true); }
    r
}
/// The line on which something stands that leans on a wall behind it: that of the wall.
pub fn backed(d: &Def, p: Vector2) -> f32 {
    let mut best = f32::MAX;
    for poly in d.walls.iter().chain(&d.opaque).chain(&d.glass) {
        for (i, a) in poly.iter().enumerate() {
            let b = poly[(i + 1) % poly.len()];
            if (a.x - p.x) * (b.x - p.x) > 0.0 || (b.x - a.x).abs() < 1e-4 { continue; }
            let y = a.y + (b.y - a.y) * (p.x - a.x) / (b.x - a.x);
            if y > p.y && y - p.y < 0.9 && y < best { best = y; }
        }
    }
    if best < f32::MAX { best + 0.05 } else { p.y }
}
/// Left, bottom, right, top of what one bumps into, from the pixels of the picture. None: nothing.
fn footprint(solid: &dyn Fn(i32, i32) -> u8, b: &Block, ppm: f32, backed: f32, to_wall: bool) -> Option<(f32, f32, f32, f32)> {
    const GAP: f32 = 0.05;
    let c = &b.cut;
    let (x0, x1, y0, y1) = (c.x / 4, (c.x + c.w - 1) / 4, c.y / 4, (c.y + c.h - 1) / 4);
    let row = |y: i32| (x0..=x1).filter(|x| solid(*x, y) >= 8).nth(1).is_some();
    let bottom = (y0..=y1).find(|y| row(*y))?;
    let top = (bottom..=y1).rev().find(|y| row(*y))?;
    let rows = ((0.15 * ppm / 4.0).round_ties_even() as i32).max(1);
    let (mut l, mut r) = (i32::MAX, -1);
    for y in bottom..(bottom + rows).min(top + 1) { for x in x0..=x1 { if solid(x, y) >= 8 { l = l.min(x); r = r.max(x); } } }
    if r < 0 { return None; }
    let (px, py) = (c.x as f32 + b.pivot.x * c.w as f32, c.y as f32 + b.pivot.y * c.h as f32);
    let (mut left, mut right) = (((l * 4) as f32 - px) / ppm + 0.03, (((r + 1) * 4) as f32 - px) / ppm - 0.03);
    let raw = ((bottom * 4) as f32 - py) / ppm;
    let (low, high) = (raw.max(0.0), (((top + 1) * 4) as f32 - py) / ppm);
    let wide = right - left;
    if wide < 0.2 { let m = (left + right) / 2.0; (left, right) = (m - 0.1, m + 0.1); }
    let mut from = low + GAP;
    let mut deep = ((high - low) * 0.6).clamp(0.2, 0.8);
    if backed > 0.001 {
        let free = backed - 0.05 - from;
        if free < 0.45 {
            let fill = backed - 0.05 - (raw + GAP);
            if !to_wall || fill < 0.3 || wide < 0.3 { return None; }
            (from, deep) = (raw + GAP, fill);
        } else { deep = free.min(0.9); }
    }
    Some((left, from, right, from + deep))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Cut;
    #[test]
    fn furniture_has_a_body_at_its_foot() {
        // 80 x 120 pixels, solid from row 2 to 27 of 30, foot 12 of 20 blocks wide
        let solid = |x: i32, y: i32| if (2..=27).contains(&y) && (4..16).contains(&x) { 16 } else { 0 };
        let b = Block { cut: Cut { atlas: 0, x: 0, y: 0, w: 80, h: 120 }, pivot: v2(0.5, 0.0) };
        let near = |a: Option<(f32, f32, f32, f32)>, b: (f32, f32, f32, f32)| { let a = a.unwrap(); assert!([a.0 - b.0, a.1 - b.1, a.2 - b.2, a.3 - b.3].iter().all(|d| d.abs() < 0.001), "{a:?} {b:?}"); };
        near(footprint(&solid, &b, 100.0, 0.0, true), (-0.21, 0.13, 0.21, 0.13 + 0.624));
        // a wall 0.4 behind: filled up to it; for wires not at all
        near(footprint(&solid, &b, 100.0, 0.5, true), (-0.21, 0.13, 0.21, 0.45));
        assert!(footprint(&solid, &b, 100.0, 0.5, false).is_none());
        assert!(footprint(&|_, _| 0, &b, 100.0, 0.0, true).is_none());
    }
    #[test]
    fn leaning_on_a_wall() {
        let d = Def { walls: vec![vec![v2(-5.0, 2.0), v2(5.0, 2.0), v2(5.0, 9.0), v2(-5.0, 9.0)]], ..Def::default() };
        assert_eq!(backed(&d, v2(0.0, 1.5)), 2.05);
        assert_eq!(backed(&d, v2(0.0, 0.5)), 0.5);
        assert_eq!(backed(&d, v2(7.0, 1.5)), 1.5);
    }
}
