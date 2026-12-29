//! What a map is, on a small plate below its button in the map picker of the lobby.
use crate::{quad, size, text};
use atlas_base::{choice::{self, Picker}, prelude::*};

const ATLAS: &str = atlas_base::NAME;
const HALLOWEEN: &str = "Unknown's Halloween";
const COLD_CASE: &str = "Unknown's Cold Case";
/// Key, name, one line about it, the mod it comes from.
const KNOWN: [[&str; 4]; 11] = [
    ["museum", "Vesper Museum", "Night shift among the exhibits. Better not wake the T. rex.", ATLAS],
    ["wald", "Forest Station", "A ranger station in the pines, with storms, falling trees and a lookout.", ATLAS],
    ["park", "Moonlight Carnival", "A funfair at night: Ferris wheel, coaster shuttle and fireworks.", ATLAS],
    ["train", "Polaris Express", "A night train at full speed, with ticket checks and a jammed regulator.", ATLAS],
    ["amberhive", "Amberhive", "A honey works with a turning bridge and honey floods.", ATLAS],
    ["villa", "Hollowmere Manor", "A haunted manor. Keep an eye on the statues.", HALLOWEEN],
    ["graveyard", "Ravenhollow", "An old graveyard in the fog.", HALLOWEEN],
    ["wintermanor", "Hollowmere Manor: Winter", "The haunted manor under deep snow.", COLD_CASE],
    ["glacier", "Glacier Lodge", "A mountain lodge with an ice rink and a cable car.", COLD_CASE],
    ["krampusmarket", "Krampus Market", "A Christmas market after closing time.", COLD_CASE],
    ["polarwinter", "Christmas Eve Express", "The night train on Christmas Eve.", COLD_CASE],
];
struct Plate { root: Gc<GameObject>, edge: Gc<SpriteRenderer>, back: Gc<SpriteRenderer>, text: Gc<TextMeshPro> }
struct State { more: RefCell<Vec<[String; 4]>>, entries: RefCell<Vec<(Gc<Transform>, String)>>, plate: RefCell<Option<Plate>>, span: Cell<(f32, f32)> }
static S: MainCell<State> = MainCell::new(State { more: RefCell::new(Vec::new()), entries: RefCell::new(Vec::new()), plate: RefCell::new(None), span: Cell::new((0.0, 0.0)) });

/// For the maps of other mods, also to replace what is said here.
pub fn describe(key: &str, name: &str, line: &str, from: &str) {
    if key.is_empty() || name.is_empty() { return; }
    let mut l = S.more.borrow_mut();
    l.retain(|m| !m[0].eq_ignore_ascii_case(key));
    l.push([key, name, line, from].map(String::from));
}
pub fn start() { choice::on_picker(filled) }
fn words(name: &str, line: &str, from: &str) -> String {
    let mut s = format!("<b>{name}</b>");
    if !line.is_empty() { s += &format!("\n<size=78%>{line}</size>"); }
    if !from.is_empty() { s += &format!("\n<size=66%><color=#E3B64F>{from}</color></size>"); }
    s
}
fn about(key: &str, label: &str) -> String {
    if let Some(m) = S.more.borrow().iter().find(|m| m[0].eq_ignore_ascii_case(key)) { return words(&m[1], &m[2], &m[3]); }
    KNOWN.iter().find(|m| m[0].eq_ignore_ascii_case(key)).map_or_else(|| words(label, "", ""), |m| words(m[1], m[2], m[3]))
}
fn of_the_game(m: MapNames) -> String {
    words(match m { MapNames::Skeld => "The Skeld", MapNames::Mira => "MIRA HQ", MapNames::Polus => "Polus", MapNames::Dleks => "dlekS ehT", MapNames::Airship => "The Airship", MapNames::Fungle => "The Fungle", _ => return String::new() }, "", "")
}
fn filled(p: &Picker) {
    if let Some(old) = S.plate.take().filter(|o| o.root.alive()) { UObject::Destroy(old.root.get()); }
    S.span.set(p.picker.ButtonClickMask().live().map_or((f32::MIN, f32::MAX), |m| { let b = m.bounds(); (b.center.x - b.extents.x, b.center.x + b.extents.x) }));
    let l: Vec<(PassiveButton, String)> = p.vanilla.iter().map(|(b, m)| (*b, of_the_game(*m))).chain(p.maps.iter().map(|(b, key, label)| (*b, about(key, label)))).filter(|(b, t)| b.alive() && !t.is_empty()).collect();
    *S.entries.borrow_mut() = l.iter().map(|(b, t)| (Gc::new(b.transform()), t.clone())).collect();
    for (i, (b, _)) in l.iter().enumerate() {
        if b.OnMouseOver().is_null() { b.set_OnMouseOver(UnityEvent::new()); }
        if b.OnMouseOut().is_null() { b.set_OnMouseOut(UnityEvent::new()); }
        b.OnMouseOver().AddListener(unity_action(move || show(i)));
        b.OnMouseOut().AddListener(unity_action(hide));
    }
}
fn hide() { if let Some(p) = S.plate.borrow().as_ref().filter(|p| p.root.alive()) { p.root.SetActive(false); } }
/// Below the middle `x`, but inside of the span.
fn middle(x: f32, w: f32, (from, to): (f32, f32)) -> f32 { let l = from + w / 2.0; x.clamp(l, l.max(to - w / 2.0)) }
fn show(i: usize) {
    let Some((at, text)) = S.entries.borrow().get(i).filter(|e| e.0.alive()).map(|e| (e.0.get(), e.1.clone())) else { return };
    if !S.plate.borrow().as_ref().is_some_and(|p| p.root.alive()) { *S.plate.borrow_mut() = Some(build(at)); }
    let l = S.plate.borrow();
    let Some(p) = l.as_ref() else { return };
    p.text.set_text(&*text);
    let need = p.text.GetPreferredValues_String_Single_Single(&*text, 3.4, 0.0);
    let (w, h) = (need.x.min(3.4) + 0.3, need.y + 0.2);
    p.text.rectTransform().set_sizeDelta(v2(w - 0.24, h));
    size(p.back.get(), w, h);
    size(p.edge.get(), w + 0.04, h + 0.04);
    let (o, half) = (at.position(), 0.3 * at.lossyScale().y.abs());
    p.root.transform().set_position(v3(middle(o.x, w, S.span.get()), o.y - half - h / 2.0 - 0.08, o.z - 5.0));
    p.root.SetActive(true);
}
fn build(at: Transform) -> Plate {
    let (parent, layer) = (at.parent(), at.gameObject().layer());
    let root = place::child(parent.gameObject(), "Atlas_MapHint", layer);
    place::unscale(root.transform(), parent);
    let near = at.get_in_children::<SpriteRenderer>(true);
    let (group, order) = if near.alive() { (near.sortingLayerID(), near.sortingOrder() + 40) } else { (0, 40) };
    let part = |name, c, z, n| { let r = quad(root, name, layer, c, order + n); r.set_sortingLayerID(group); r.transform().set_localPosition(v3(0.0, 0.0, z)); Gc::new(r) };
    let (edge, back) = (part("edge", Color::new(0.89, 0.71, 0.31, 0.9), 0.02, 0), part("back", Color::new(0.07, 0.08, 0.11, 0.97), 0.01, 1));
    let t = text(root, "text", layer);
    t.set_fontSize(1.7);
    t.set_alignment(TextAlignmentOptions::Center);
    t.set_sortingLayerID(group);
    t.set_sortingOrder(order + 2);
    Plate { root: Gc::new(root), edge, back, text: Gc::new(t) }
}

il2::on_test! {
    // hint: how many there are; hint <number>: shows one; hint off
    "hint" => |a| { match a.first().copied() { Some("off") => hide(), Some(n) => if let Ok(i) = n.parse() { show(i) }, None => {} } format!("{} hints: {}", S.entries.borrow().len(), S.entries.borrow().iter().map(|e| e.1.split("</b>").next().unwrap_or("").trim_start_matches("<b>").to_string()).collect::<Vec<_>>().join(", ")) };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_stands_on_it() {
        assert_eq!(about("Train", "x"), "<b>Polaris Express</b>\n<size=78%>A night train at full speed, with ticket checks and a jammed regulator.</size>\n<size=66%><color=#E3B64F>Unknown's Atlas</color></size>");
        assert_eq!(about("mine", "My map"), "<b>My map</b>");
        describe("mine", "Mine", "", "Somebody");
        assert_eq!(about("MINE", "My map"), "<b>Mine</b>\n<size=66%><color=#E3B64F>Somebody</color></size>");
    }
    #[test]
    fn it_stays_inside() {
        assert_eq!([middle(0.0, 2.0, (-5.0, 5.0)), middle(-6.0, 2.0, (-5.0, 5.0)), middle(4.9, 2.0, (-5.0, 5.0)), middle(3.0, 12.0, (-5.0, 5.0))], [0.0, -4.0, 4.0, 1.0]);
        assert!(middle(3.0, 2.0, (f32::MIN, f32::MAX)) == 3.0);
    }
}
