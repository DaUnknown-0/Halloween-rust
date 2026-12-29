//! The scan of Among Us in other clothes: warming up at the fire. Frost goes from the window while the scan runs.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use il2::obj::type_of;

const SCENE: &str = "task_warmup_scene.png";
const RED: Color = Color::rgb(0.85, 0.15, 0.12);
struct Skin { scan: Gc<MedScanMinigame>, frost: Thing, mercury: Thing, tall: f32, steam: Puffs, _kit: Kit }
/// Stays until the next scan or the end of the map: the window needs its picture while it closes.
static SKIN: MainCell<RefCell<Option<Skin>>> = MainCell::new(RefCell::new(None));
static FEATURE: place::Feature = place::Feature::new("warm up", |d| d.task_art.get(&format!("warmup:{SCENE}")).is_some(), || (), || drop(SKIN.take()));
pub fn start() { place::add(&FEATURE) }
patch! { BEGIN = MedScanMinigame::M_Begin, (this: MedScanMinigame, _task: PlayerTask); while { FEATURE.live() } postfix {
    drop(SKIN.take());
    *SKIN.borrow_mut() = Some(dress(this));
} }
patch! { TICK = MedScanMinigame::M_FixedUpdate, (this: MedScanMinigame); while { FEATURE.live() } postfix {
    let mut s = SKIN.borrow_mut();
    let Some(s) = s.as_mut().filter(|s| s.scan.get().same(this)) else { return };
    let part = if this.ScanDuration() > 0.0 { (this.ScanTimer() / this.ScanDuration()).clamp(0.0, 1.0) } else { 0.0 };
    s.frost.paint(Color::WHITE.alpha((1.0 - part * 1.15).clamp(0.0, 1.0)));
    s.mercury.stretch(1.0, 0.05 + part * s.tall);
    s.steam.rate = if part > 0.02 { 2.0 + 6.0 * part } else { 0.0 };
    s.steam.tick(Time::fixedDeltaTime());
} }
/// How big something has to be to fill this area, as a part of its own size.
fn sizes(s: Sprite, w: f32, h: f32) -> Vector2 { let e = s.bounds().extents; v2(w / (e.x * 2.0), h / (e.y * 2.0)) }
/// The rows of a picture that fit into an area of this shape, around the part `middle` of its height.
fn rows(r: Rect, w: f32, h: f32, middle: f32) -> Option<Rect> {
    let want = r.width * h / w;
    (want < r.height - 1.0).then(|| Rect::new(r.x, (r.y + r.height * middle - want * 0.5).clamp(r.y, r.y + r.height - want), r.width, want))
}
fn dress(scan: MedScanMinigame) -> Skin {
    let t = scan.transform();
    let all = scan.all_in_children::<SpriteRenderer>(true);
    let all = || all.iter().filter(|r| r.alive());
    let top = all().map(|r| r.sortingOrder()).max().unwrap_or(0) + 1;
    let area = |b: Bounds| b.extents.x * b.extents.y;
    let panel = all().filter(|r| r.gameObject().activeInHierarchy()).map(|r| r.bounds()).max_by(|a, b| area(*a).total_cmp(&area(*b)));
    let (middle, size) = panel.map_or((Vector3::ZERO, Vector3::ZERO), |b| (t.InverseTransformPoint(b.center), t.InverseTransformVector(b.extents * 2.0)));
    let or = |v: f32, normal: f32| if v.abs() > 1.0 { v.abs() } else { normal };
    let (w, h) = (or(size.x, 7.0), or(size.y, 5.0));
    let root = place::child(scan.gameObject(), "WarmupSkin", scan.gameObject().layer());
    root.transform().set_localPosition(v3(middle.x, middle.y, -0.5));
    let k = Kit::over(root, "warmup");
    let title = { let own = k.t("TITLE"); if own != "TITLE" && !own.is_empty() { own } else { k.map.task_names.get(&TaskTypes::SubmitScan).cloned().unwrap_or_default() } }.to_uppercase();
    if !title.is_empty() {
        let g = k.group(root, "plaque", v2(0.0, h * 0.5 + 0.1));
        stretch(g.transform(), 0.75, 0.75);
        k.sprite(g, "task_ui_plaque.png", Vector2::ZERO, top + 14);
        let t = k.text(g, Vector2::ZERO, "", 3.0, Color::rgb(0.16, 0.12, 0.09), top + 15);
        t.set_text(&*title);
        t.set_enableAutoSizing(true);
        t.set_fontSizeMin(1.2);
        t.set_fontSizeMax(3.0);
        t.rectTransform().set_sizeDelta(v2(3.7, 0.44));
    }
    let (w, h) = (w * 0.96, h * 0.9);
    let scene = k.sprite(root, SCENE, Vector2::ZERO, top);
    if let Some(s) = scene.sprite().live() {
        if let Some(r) = rows(s.textureRect(), w, h, 0.42) { scene.set_sprite(k.temp(art::cut(s.texture(), r, MIDDLE, 100.0))); }
        let s = sizes(scene.sprite(), w, h);
        stretch(scene.transform(), s.x.min(s.y), s.x.min(s.y));
    }
    let mut steam = Puffs::new(&k, root, 12, Color::new(1.0, 1.0, 1.0, 0.5), top + 2);
    (steam.from, steam.spread, steam.rise, steam.size, steam.rate) = (v2(w * 0.2, h * 0.1), w * 0.1, h * 0.35, 0.4, 0.0);
    let x = w * 0.44;
    k.rect(root, v2(x, 0.0), v2(0.3, h * 0.74), Color::new(0.1, 0.08, 0.08, 0.85), top + 3);
    disc(&k, root, v2(x, -h * 0.37), 0.42, RED, top + 4);
    let mercury = k.group(root, "mercury", v2(x, -h * 0.36));
    k.rect(mercury, v2(0.0, 0.5), v2(0.14, 1.0), RED, top + 4);
    let mut mercury = Thing::of(mercury);
    mercury.stretch(1.0, 0.05);
    let frost = k.sprite(root, "task_warmup_frost.png", Vector2::ZERO, top + 6);
    if let Some(s) = frost.sprite().live() { let s = sizes(s, w, h); stretch(frost.transform(), s.x, s.y); }
    // the words of the scan stay readable
    k.rect(root, v2(-w * 0.28, 0.0), v2(w * 0.44, h), Color::new(0.1, 0.07, 0.06, 0.72), top + 8);
    for t in scan.all_in_children::<TextMeshPro>(true).iter().filter(|t| t.alive() && !t.transform().IsChildOf(root.transform())) { t.set_sortingOrder(top + 10); }
    for r in all() { if r.gameObject().name().to_string().to_lowercase().contains("close") || r.GetComponentInParent(type_of::<PassiveButton>(), false).alive() { r.set_sortingOrder(top + 12); } }
    Skin { scan: Gc::new(scan), frost: Thing::new(frost), mercury, tall: h * 0.68, steam, _kit: k }
}
#[test]
fn cuts_out_the_middle() {
    let r = rows(Rect::new(0.0, 0.0, 640.0, 440.0), 6.4, 3.2, 0.42).unwrap();
    assert_eq!((r.width, r.height), (640.0, 320.0));
    assert!((r.y - 24.8).abs() < 0.01);
    assert_eq!(rows(Rect::new(0.0, 0.0, 640.0, 440.0), 6.4, 4.4, 0.42).is_none(), true);
    assert_eq!(rows(Rect::new(0.0, 10.0, 100.0, 100.0), 2.0, 1.0, 0.0).unwrap().y, 10.0);
}
