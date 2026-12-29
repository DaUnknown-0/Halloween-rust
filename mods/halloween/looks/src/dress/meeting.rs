//! The meeting by candlelight: webs in the upper corners, five candles below, a bat at the skip button, the votes as little ghosts.
use super::{art, on, plain_material, renderer};
use hw_base::prelude::*;

const WICKS: [(f32, f32); 5] = [(110.0, 102.0), (176.0, 58.0), (256.0, 32.0), (336.0, 72.0), (402.0, 118.0)];
/// Something that belongs to a place of the screen: which one, how much of its height it is wide.
struct Pin { t: Gc<Transform>, view: Vector2, wide: f32, z: f32, candles: bool, sprite: f32 }
struct Room { hud: Gc<MeetingHud>, root: Gc<GameObject>, pins: Vec<Pin>, flames: Vec<Gc<SpriteRenderer>>, fire: Vec<Gc<Sprite>>, bat: Gc<SpriteRenderer>, begun: f32, placed: Cell<f32>, looked: Cell<f32>, ghosts: Cell<u32> }
static NOW: MainCell<RefCell<Option<std::rc::Rc<Room>>>> = MainCell::new(RefCell::new(None));

patch! { BEGINS = MeetingHud::M_Start, (this: MeetingHud); postfix @LOW { if on() { dress(this); } } }
fn dress(hud: MeetingHud) {
    let Some(cam) = Camera::main().live() else { return };
    let layer = hud.gameObject().layer();
    let root = GameObject::named("HwLookMeeting");
    root.set_layer(layer);
    let rt = root.transform();
    rt.SetParent_Transform_Boolean(hud.transform(), false);
    rt.set_localPosition(Vector3::ZERO);
    let z = hud.Glass().live().map_or(-0.5, |g| hud.transform().InverseTransformPoint(g.transform().position()).z - 0.5);
    let high = cam.orthographicSize() * 2.0 / rt.lossyScale().y.max(0.0001);
    let mut pins = Vec::new();
    let mut pin = |name: &str, file: &str, wide: f32, pivot: Vector2, view: Vector2, z: f32, alpha: f32| {
        let r = renderer(name, rt, art("meeting", file, high * wide, pivot)?, v3(0.0, 0.0, z), layer);
        r.set_color(Color::WHITE.alpha(alpha));
        pins.push(Pin { t: Gc::new(r.transform()), view, wide, z, candles: name == "Candles", sprite: high * wide });
        Some(r)
    };
    pin("Web_TL", "meeting_web_tl", 0.22, v2(0.0, 1.0), v2(0.0, 1.0), z, 0.9);
    pin("Web_TR", "meeting_web_tr", 0.22, v2(1.0, 1.0), v2(1.0, 1.0), z, 0.9);
    let candles = pin("Candles", "meeting_candles", 0.25, v2(0.5, 0.0), v2(0.5, 0.078), -0.5, 1.0);
    // the candles are 512 x 256, their wicks were measured there
    let ppu = 512.0 / (high * 0.25);
    let fire: Vec<_> = (1..=4).filter_map(|i| art("meeting", &format!("meeting_flame_{i}"), 48.0 / ppu, v2(0.5, 0.04))).map(Gc::new).collect();
    let flames = match candles { Some(c) if fire.len() == 4 => WICKS.iter().enumerate().map(|(i, (x, y))| Gc::new(renderer(&format!("Flame{i}"), c.transform(), fire[i % 4].get(), v3((x - 256.0) / ppu, (256.0 - y) / ppu, -0.001), layer))).collect(), _ => Vec::new() };
    let bat = art("meeting", "skip_bat", 0.5, v2(0.0, 0.5)).and_then(|s| Some(beside(hud.SkipVoteButton().live()?.transform(), s, layer)));
    SEASON.info(format!("[Halloween/Look] meeting dressed: {} part(s), z {z:.2}", pins.len() + flames.len() + bat.is_some() as usize));
    let (time, bat) = (engine::time(), bat.map_or_else(Gc::default, Gc::new));
    *NOW.borrow_mut() = Some(std::rc::Rc::new(Room { hud: Gc::new(hud), root: Gc::new(root), pins, flames, fire, bat, begun: time, placed: Cell::new(-9.0), looked: Cell::new(0.0), ghosts: Cell::new(0) }));
}
/// To the right of the widest thing the button shows.
fn beside(t: Transform, s: Sprite, layer: i32) -> SpriteRenderer {
    let shown = t.gameObject().all_in_children::<SpriteRenderer>(true).slice().iter().filter(|r| r.alive() && r.sprite().alive() && r.gameObject().activeInHierarchy()).map(|r| r.bounds()).max_by(|a, b| a.extents.x.total_cmp(&b.extents.x));
    let p = t.position();
    let r = renderer("SkipBat", t, s, Vector3::ZERO, layer);
    r.transform().set_position(shown.map_or(v3(p.x + 0.6, p.y, p.z - 0.05), |b| v3(b.center.x + b.extents.x + 0.06, b.center.y, p.z - 0.05)));
    let l = t.lossyScale();
    r.transform().set_localScale(v3(1.0 / l.x.max(0.0001), 1.0 / l.y.max(0.0001), 1.0));
    r
}
/// The Other Roles has a button of its own where the candles stand (Guesser, Swapper): they make room for it.
fn button_there(hud: MeetingHud) -> bool {
    let Some(phone) = hud.transform().Find("PhoneUI").live() else { return false };
    (0..phone.childCount()).map(|i| phone.GetChild(i)).any(|c| c.alive() && c.gameObject().activeSelf() && { let p = c.localPosition(); p.x.abs() < 0.01 && (p.y + 2.225).abs() < 0.01 })
}
/// Slowly up and down between 0 and 1, never twice the same.
fn flicker(t: f32, k: f32) -> f32 { 0.5 + 0.28 * (t * 9.7 + k * 7.0).sin() + 0.22 * (t * 16.3 + k * 3.0).sin() }
every_frame! { TICK; while { NOW.borrow().is_some() } {
    let Some(r) = NOW.borrow().clone() else { return };
    if !r.hud.alive() || !r.root.alive() { drop(NOW.take()); return; }
    let t = engine::time();
    if t < r.begun + 2.0 || t >= r.placed.get() + 0.5 { r.placed.set(t); r.place(); }
    for (i, f) in r.flames.iter().enumerate().filter(|f| f.1.alive()) {
        let k = i as f32;
        let s = r.fire[(t * (7.0 + k * 0.9) + k * 4.11) as usize & 3].get();
        if !f.sprite().same(s) { f.set_sprite(s); }
        let n = flicker(t, k);
        f.transform().set_localScale(v3(0.95 + 0.1 * (1.0 - n), 0.88 + 0.24 * n, 1.0));
        f.set_color(Color::WHITE.alpha(0.78 + 0.22 * n));
    }
    if r.bat.alive() { r.bat.transform().set_localRotation(Quaternion::euler_z((t * 2.2).sin() * 6.0)); }
    if t >= r.looked.get() + 0.1 { r.looked.set(t); r.votes(); }
} }
impl Room {
    fn place(&self) {
        let Some(cam) = Camera::main().live() else { return };
        let (high, aside) = (cam.orthographicSize() * 2.0, button_there(*self.hud));
        for p in self.pins.iter().filter(|p| p.t.alive()) {
            let aside = aside && p.candles;
            let mut w = cam.ViewportToWorldPoint(v3(p.view.x, p.view.y, 0.0));
            if aside { w.x += high * 0.24; }
            let parent = self.root.transform();
            let at = parent.InverseTransformPoint(w);
            p.t.set_localPosition(v3(at.x, at.y, p.z));
            let s = high * if aside { 0.2 } else { p.wide } / (p.sprite * parent.lossyScale().y.max(0.0001));
            p.t.set_localScale(v3(s, s, 1.0));
        }
    }
    /// A vote is a small crewmate in the colour of the voter, grey when votes are secret.
    fn votes(&self) {
        let Some(token) = self.hud.PlayerVotePrefab().live().and_then(|p| p.sprite().live()) else { return };
        let areas = self.hud.playerStates();
        if areas.is_null() { return; }
        let rows = areas.slice().iter().filter(|a| a.alive()).map(|a| a.transform()).chain(self.hud.SkippedVoting().live().map(|s| s.transform()));
        for row in rows {
            for r in (0..row.childCount()).map(|i| row.GetChild(i)).filter(|c| c.alive()).filter_map(|c| c.gameObject().get::<SpriteRenderer>().live()) {
                if !r.sprite().same(token) { continue; }
                let Some(ghost) = art("meeting", "vote_ghost", token.bounds().extents.x * 2.2, v2(0.5, 0.5)) else { return };
                let body = r.sharedMaterial().live().filter(|m| m.HasProperty_String("_BodyColor")).map_or(Color::rgb(0.6, 0.6, 0.6), |m| m.GetColor("_BodyColor"));
                let alpha = r.color().a;
                r.set_sharedMaterial(plain_material());
                r.set_sprite(ghost);
                r.set_color(brighter(body).alpha(if alpha <= 0.0 { 1.0 } else { alpha }));
                self.ghosts.set(self.ghosts.get() + 1);
            }
        }
    }
}
/// A black ghost would not be seen.
fn brighter(c: Color) -> Color { let l = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b; if l < 0.22 { c.lerp(Color::WHITE, 0.22 - l) } else { c } }
il2::on_test! {
    // hwmeeting: what is up
    "hwmeeting" => |_| NOW.borrow().as_ref().map_or("not dressed".into(), |r| format!("pins {} flames {} bat {} vote ghosts {} button {}", r.pins.len(), r.flames.len(), r.bat.alive(), r.ghosts.get(), button_there(*r.hud)));
}
