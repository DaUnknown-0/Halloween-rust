//! Halloween dresses for tasks of the game (C# `HwTaskSkins`): shields, divert power, asteroids, garbage, fuel.
//! They only lay pictures over the game and swap pictures: how a task is played stays the same.
use crate::shared::*;
use hw_base::options::tasks::SKINS;
use season::art::cut;
use std::collections::HashSet;

/// Child of a task that has been dressed.
const MARKER: &str = "HwTaskSkin";
const LANTERN_HEIGHT: f32 = 1.6;
const BREW_LEVELS: usize = 24;
const BREW_BOTTOM: f32 = 55.0;
const BREW_TOP: f32 = 300.0;

enum Kind {
    Shields { game: Gc<ShieldMinigame>, own: Vec<(u32, Gc<SpriteRenderer>, Gc<SpriteRenderer>, Gc<Sprite>, Gc<Sprite>)> },
    Divert { game: Gc<DivertPowerMinigame>, own: Vec<(usize, Gc<SpriteRenderer>, Gc<SpriteRenderer>, Gc<Sprite>, Gc<Sprite>)> },
    Weapons { game: Gc<WeaponsMinigame>, done: HashSet<i32> },
    Garbage { game: Gc<EmptyGarbageMinigame>, names: Vec<String>, done: HashSet<i32>, swapped: u32 },
    Fuel { gauge: Gc<VerticalGauge>, brew: Gc<SpriteRenderer>, levels: Vec<Gc<Sprite>>, last: i32 },
}
struct Skin { owner: Gc<Minigame>, kind: Kind }
struct State { live: RefCell<Vec<Skin>>, seen: Cell<i32>, frames: Cell<u32>, off: Cell<bool>, applied: Cell<u32>, last: RefCell<String>, material: Held<Material> }
static S: MainCell<std::cell::OnceCell<State>> = MainCell::new(std::cell::OnceCell::new());
fn st() -> &'static State {
    S.get_or_init(|| State { live: Default::default(), seen: Cell::new(0), frames: Cell::new(0), off: Cell::new(false), applied: Cell::new(0), last: Default::default(), material: Held::new(Material::NULL) })
}
/// `off` is the test switch for a picture of the plain task.
fn enabled() -> bool { !st().off.get() && SKINS.bool() && SEASON.host_has() }

fn name(file: &str) -> String { format!("hw2026.tasks.{file}") }
fn has(file: &str) -> bool { SEASON.has(&name(file)) }
/// As large as fits into the box, held in the middle.
fn fit(file: &str, w: f32, h: f32) -> Option<Sprite> {
    let t = SEASON.texture(&name(file)).live()?;
    let (dw, dh) = (t.width() as f32, t.height() as f32);
    if dw <= 0.0 || w <= 0.0 || h <= 0.0 { return None; }
    SEASON.sprite(&name(file), dw * (w / dw).min(h / dh), v2(0.5, 0.5)).live()
}
fn plain(width: f32, file: &str) -> Option<Sprite> { SEASON.sprite(&name(file), width, v2(0.5, 0.5)).live() }
fn size_of(r: SpriteRenderer) -> Vector2 { r.sprite().live().map_or(Vector2::ZERO, |s| s.bounds().extents.xy() * 2.0) }
fn material() -> Material {
    let s = st();
    s.material.get().live().unwrap_or_else(|| {
        let Some(shader) = Shader::Find("Sprites/Default").live() else { return Material::NULL };
        let m = Material::new(shader);
        game::keep(m);
        s.material.set(m);
        m
    })
}
/// The depth in front of the black quad of the task.
fn overlay_z(game: Minigame) -> f32 {
    let quad = |g: Minigame| g.gameObject().all_in_children::<Renderer>(true).slice().iter().find(|r| r.alive() && r.name().to_string() == "FillQuad").map(|r| r.transform().position().z - 0.5);
    let above = || {
        let mut t = game.transform().parent();
        while t.alive() {
            if let Some(g) = t.gameObject().get::<Minigame>().live() { return quad(g); }
            t = t.parent();
        }
        None
    };
    guard(|| quad(game).or_else(above)).ok().flatten().unwrap_or(game.transform().position().z - 10.5)
}
fn marker(under: Transform, layer: i32) -> GameObject {
    let go = GameObject::named(MARKER);
    go.set_layer(layer);
    go.transform().SetParent_Transform_Boolean(under, false);
    go
}
/// A renderer of ours as a child of `under`, at `at` in its space and at the depth `z`.
fn part(name: &str, under: Transform, sprite: Sprite, at: Vector2, z: f32, order: i32) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(under.gameObject().layer());
    go.transform().SetParent_Transform_Boolean(under, false);
    go.transform().set_localPosition(at.xy0());
    let world = go.transform().position();
    go.transform().set_position(world.with_z(z));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r.set_sortingOrder(order);
    let m = material();
    if m.alive() { r.set_sharedMaterial(m); }
    r
}
/// Our picture over the middle of a picture of the game.
fn overlay(host: SpriteRenderer, sprite: Sprite, z: f32) -> SpriteRenderer {
    let middle = guard(|| host.transform().InverseTransformPoint(host.bounds().center).xy()).unwrap_or(Vector2::ZERO);
    let r = part(MARKER, host.transform(), sprite, middle, z, host.sortingOrder() + 1);
    r.set_sortingLayerID(host.sortingLayerID());
    r
}
/// True: this task is ours to dress, once.
fn claim(game: Minigame) -> bool {
    if !enabled() || game.transform().Find(MARKER).alive() { return false; }
    marker(game.transform(), game.gameObject().layer());
    true
}
fn done_with(game: Minigame, kind: Kind, what: String) {
    let s = st();
    let mut skin = Skin { owner: game.into(), kind };
    update(&mut skin);
    s.live.borrow_mut().push(skin);
    s.applied.set(s.applied.get() + 1);
    SEASON.info(format!("[Halloween/Tasks] {what}"));
    *s.last.borrow_mut() = what;
}

fn shields(game: ShieldMinigame) {
    let (off, on) = ("task_hw_pumpkin_hex_off.png", "task_hw_pumpkin_hex_on.png");
    let base: Minigame = game.up();
    if !has(off) || !has(on) || !claim(base) { return; }
    let z = overlay_z(base);
    let mut own = Vec::new();
    for (i, v) in game.Shields().slice().iter().enumerate() {
        let Some(v) = v.live() else { continue };
        let size = size_of(v);
        let (Some(dark), Some(lit)) = (fit(off, size.x, size.y), fit(on, size.x, size.y)) else { continue };
        own.push((i as u32, v.into(), overlay(v, dark, z).into(), dark.into(), lit.into()));
    }
    let n = own.len();
    done_with(base, Kind::Shields { game: game.into(), own }, format!("shields {n}"));
}
fn divert(game: DivertPowerMinigame) {
    let (off, on) = ("task_hw_lantern_off.png", "task_hw_lantern_on.png");
    let base: Minigame = game.up();
    if !has(off) || !has(on) || !claim(base) { return; }
    let z = overlay_z(base);
    let mut own = Vec::new();
    for (i, slider) in game.Sliders().slice().iter().enumerate() {
        let Some(slider) = slider.live() else { continue };
        let go = slider.gameObject();
        let Some(v) = go.get::<SpriteRenderer>().live().or_else(|| go.all_in_children::<SpriteRenderer>(false).slice().first().copied()) else { continue };
        let size = size_of(v);
        let h = size.x.max(size.y) * LANTERN_HEIGHT;
        let (Some(dark), Some(lit)) = (fit(off, h, h), fit(on, h, h)) else { continue };
        own.push((i, v.into(), overlay(v, dark, z).into(), dark.into(), lit.into()));
        for c in go.all_in_children::<SpriteRenderer>(true).slice() { if c.alive() && !c.same(v) && c.name().to_string().contains("Shadow") { c.set_enabled(false); } }
    }
    let n = own.len();
    done_with(base, Kind::Divert { game: game.into(), own }, format!("divert {n}"));
}
/// An asteroid becomes a bat: its pictures are swapped, and it no longer turns.
fn bat(a: Asteroid) {
    let images = a.AsteroidImages();
    if images.is_empty() { return; }
    let swap = |list: Arr<Sprite>, file: &dyn Fn(usize) -> String| {
        let new: Vec<Sprite> = list.slice().iter().enumerate().map(|(k, old)| {
            let Some(o) = old.live() else { return *old };
            let b = o.bounds().extents;
            let m = b.x.max(b.y) * 2.0;
            fit(&file(k), m, m).unwrap_or(o)
        }).collect();
        Arr::refs(&new)
    };
    let new = swap(images, &|k| format!("task_hw_bat_{}.png", k % 4 + 1));
    let broken = a.BrokenImages();
    let new_broken = (!broken.is_empty()).then(|| swap(broken, &|_| "task_hw_bat_poof.png".into()));
    let r = a.gameObject().get::<SpriteRenderer>().live();
    let at = a.imgIdx();
    a.set_AsteroidImages(new);
    if let Some(b) = new_broken { a.set_BrokenImages(b); }
    a.set_RotateSpeed(FloatRange::new(0.0, 0.0));
    if let Some(r) = r {
        let i = at as usize;
        if at >= 0 && i < images.len() && r.sprite().same(images.get(i)) { r.set_sprite(new.get(i)); }
    }
}
fn weapons(game: WeaponsMinigame) {
    let base: Minigame = game.up();
    if !has("task_hw_bat_1.png") || !claim(base) { return; }
    done_with(base, Kind::Weapons { game: game.into(), done: HashSet::new() }, "weapons".into());
}
fn garbage(game: EmptyGarbageMinigame) {
    let base: Minigame = game.up();
    if !has("task_hw_wrapper_1.png") || !claim(base) { return; }
    let names: Vec<String> = game.GarbagePrefabs().slice().iter().filter_map(|p| p.live()?.sprite().live()).map(|s| s.name().to_string()).collect();
    let n = names.len();
    done_with(base, Kind::Garbage { game: game.into(), names, done: HashSet::new(), swapped: 0 }, format!("garbage prefabs {n}"));
}
/// The brew in the cauldron, filled to each of the levels.
fn brew(width: f32) -> Option<Vec<Sprite>> {
    let file = name("task_hw_fuel_brew.png");
    let t = SEASON.texture(&file).live()?;
    let (w, h) = (t.width() as f32, t.height() as f32);
    let ppu = w / width.max(0.01);
    (1..=BREW_LEVELS).map(|i| {
        let high = if i == BREW_LEVELS { h } else { ((BREW_BOTTOM + (BREW_TOP - BREW_BOTTOM) * i as f32 / BREW_LEVELS as f32) * h / 400.0).min(h) };
        SEASON.made(&format!("tasks:brew {width:.3} {i}"), || Some(cut(t, Rect::new(0.0, 0.0, w, high), v2(0.5, 0.0), ppu))).live()
    }).collect()
}
/// Covers the can of the task, in the colours of the panel behind it.
fn patch_picture(top: Color, bottom: Color) -> Sprite {
    SEASON.made(&format!("tasks:patch {:.3} {:.3}", top.r, bottom.r), || {
        let t = common::ui::paint_colors(8, 32, |_, y| {
            let k = ((32.0 - y - 0.5) / 31.0).clamp(0.0, 1.0);
            Color::new(bottom.r + (top.r - bottom.r) * k, bottom.g + (top.g - bottom.g) * k, bottom.b + (top.b - bottom.b) * k, 1.0)
        });
        Some(cut(t, season::art::whole(t), v2(0.5, 0.5), 8.0))
    })
}
fn panel_at(y: f32) -> Color {
    let k = ((y + 1.6) / 3.7).clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| (a + (b - a) * k) / 255.0;
    Color::rgb(mix(66.0, 90.0), mix(66.0, 93.0), mix(66.0, 99.0))
}
struct Pot { patch_at: Vector2, patch: Vector2, at: Vector2, width: f32, turn: f32 }
fn cauldron(game: Minigame, back: SpriteRenderer, p: Pot, gauge: VerticalGauge) -> Option<Kind> {
    let levels = brew(p.width)?;
    let pot = plain(p.width, "task_hw_fuel_cauldron.png")?;
    if !gauge.alive() { return None; }
    let z = overlay_z(game);
    let layer = back.gameObject().layer();
    let root = marker(back.transform(), layer);
    let order = back.sortingOrder() + 5;
    let cover = patch_picture(panel_at(p.patch_at.y + p.patch.y / 2.0), panel_at(p.patch_at.y - p.patch.y / 2.0));
    part("patch", root.transform(), cover, p.patch_at, z, order).transform().set_localScale(v3(p.patch.x, p.patch.y / 4.0, 1.0));
    let holder = GameObject::named("pot");
    holder.set_layer(layer);
    holder.transform().SetParent_Transform_Boolean(root.transform(), false);
    holder.transform().set_localPosition(p.at.xy0());
    holder.transform().set_localEulerAngles(v3(0.0, 0.0, p.turn));
    part("cauldron", holder.transform(), pot, Vector2::ZERO, z - 0.01, order + 1);
    let full = *levels.last()?;
    let brew = part("brew", holder.transform(), full, v2(0.0, -p.width / 2.0), z - 0.02, order + 2);
    Some(Kind::Fuel { gauge: gauge.into(), brew: brew.into(), levels: levels.into_iter().map(Gc::new).collect(), last: -1 })
}
fn fuel(game: RefuelStage) {
    let base: Minigame = game.up();
    if !claim(base) { return; }
    let green = Color::rgb(0.47, 0.83, 0.27);
    let mut tinted = 0;
    for r in game.gameObject().all_in_children::<SpriteRenderer>(true).slice() {
        if r.alive() && r.name().to_string() == "BackFillColor" { r.set_color(green); tinted += 1; }
    }
    let mut kind = None;
    let mut what = "fill green only".to_string();
    if has("task_hw_fuel_cauldron.png") && has("task_hw_fuel_brew.png") {
        let back = game.transform().Find("Background").live().and_then(|t| t.gameObject().get::<SpriteRenderer>().live());
        let shown = back.and_then(|b| b.sprite().live()).map(|s| s.name().to_string()).unwrap_or_default();
        match back {
            Some(back) if shown == "engineFuel_gasCanBase" => {
                kind = cauldron(base, back, Pot { patch_at: v2(-0.19, 0.33), patch: v2(2.9, 3.6), at: v2(-0.19, 0.25), width: 2.75, turn: 0.0 }, game.destGauge());
                what = "cauldron (can)".into();
            }
            Some(back) if shown == "engineFuel_fillBase" && game.srcGauge().alive() => {
                let t = game.srcGauge().transform();
                kind = cauldron(base, back, Pot { patch_at: v2(0.47, 2.0), patch: v2(0.95, 0.72), at: t.localPosition().xy(), width: 0.9, turn: t.localEulerAngles().z }, game.srcGauge());
                what = "cauldron (pouring)".into();
            }
            _ => what = format!("fill green only (background '{shown}')"),
        }
    }
    let kind = kind.unwrap_or(Kind::Fuel { gauge: Gc::default(), brew: Gc::default(), levels: Vec::new(), last: -1 });
    done_with(base, kind, format!("fuel {what}, fills tinted {tinted}"));
}
fn lit_colour(c: Color) -> Color { Color::new(c.r.max(0.35), c.g.max(0.35), c.b.max(0.35), c.a) }
fn show(r: SpriteRenderer, s: Sprite) { if s.alive() && !r.sprite().same(s) { r.set_sprite(s); } }
fn update(skin: &mut Skin) {
    match &mut skin.kind {
        Kind::Shields { game, own } => {
            let Some(game) = game.get().live() else { return };
            let bits = game.shields() as u32;
            for (i, theirs, ours, dark, lit) in own.iter() {
                let (Some(theirs), Some(ours)) = (theirs.get().live(), ours.get().live()) else { continue };
                theirs.set_enabled(false);
                show(ours, if bits & (1 << i) != 0 { lit.get() } else { dark.get() });
            }
        }
        Kind::Divert { game, own } => {
            let Some(game) = game.get().live() else { return };
            let target = game.sliderId();
            let top = game.SliderY().max();
            let base: Minigame = game.up();
            let done = guard(|| base.MyNormTask().live().is_some_and(|t| t.IsComplete())).unwrap_or(false);
            let sliders = game.Sliders();
            for (i, theirs, ours, dark, lit) in own.iter() {
                let (Some(theirs), Some(ours)) = (theirs.get().live(), ours.get().live()) else { continue };
                theirs.set_enabled(false);
                let glows = *i as i32 == target && (done || sliders.slice().get(*i).and_then(|s| s.live()).is_some_and(|s| s.transform().localPosition().y >= top - 0.02));
                show(ours, if glows { lit.get() } else { dark.get() });
                ours.set_color(lit_colour(theirs.color()));
            }
        }
        Kind::Weapons { game, done } => {
            let Some(pool) = game.get().live().and_then(|g| g.asteroidPool().live()) else { return };
            for (list, active) in [(pool.activeChildren(), true), (pool.inactiveChildren(), false)] {
                for a in list.copy() {
                    let Some(a) = a.live().filter(|a| a.is::<Asteroid>()) else { continue };
                    let a: Asteroid = a.cast();
                    if done.insert(a.GetInstanceID()) { if let Err(e) = guard(|| bat(a)) { SEASON.warn(format!("[Halloween/Tasks] bat: {e}")); } }
                    if active { a.transform().set_localRotation(Quaternion::euler_z(0.0)); }
                }
            }
        }
        Kind::Garbage { game, names, done, swapped } => {
            let Some(game) = game.get().live() else { return };
            for (i, o) in game.Objects().slice().iter().enumerate() {
                let Some(o) = o.live() else { continue };
                if !done.insert(o.GetInstanceID()) { continue; }
                let Some(old) = o.sprite().live().filter(|s| names.contains(&s.name().to_string())) else { continue };
                let size = old.bounds().extents.xy() * 2.0;
                let Some(w) = fit(&format!("task_hw_wrapper_{}.png", i % 6 + 1), size.x * 1.1, size.y * 1.1) else { continue };
                o.set_sprite(w);
                *swapped += 1;
            }
        }
        Kind::Fuel { gauge, brew, levels, last } => {
            let (Some(gauge), Some(brew)) = (gauge.get().live(), brew.get().live()) else { return };
            let v = (gauge.value() / gauge.MaxValue().max(0.01)).clamp(0.0, 1.0);
            let i = (v * BREW_LEVELS as f32).round_ties_even() as i32;
            if i == *last { return; }
            *last = i;
            brew.set_enabled(i > 0);
            if i > 0 { if let Some(s) = levels.get(i as usize - 1) { brew.set_sprite(s.get()); } }
        }
    }
}
fn dress(game: Minigame) {
    if game.transform().Find(MARKER).alive() { return; }
    if game.is::<ShieldMinigame>() { shields(game.cast()); }
    else if game.is::<DivertPowerMinigame>() { divert(game.cast()); }
    else if game.is::<WeaponsMinigame>() { weapons(game.cast()); }
    else if game.is::<EmptyGarbageMinigame>() { garbage(game.cast()); }
    else if game.is::<RefuelStage>() { fuel(game.cast()); }
}
/// A task that was opened some other way than through `Begin` is found in its first frames.
fn poll() {
    let s = st();
    let Some(now) = Minigame::Instance().live() else { s.seen.set(0); return };
    let id = now.GetInstanceID();
    if id != s.seen.get() { s.seen.set(id); s.frames.set(10); }
    if s.frames.get() == 0 { return; }
    s.frames.set(s.frames.get() - 1);
    if !enabled() { s.frames.set(0); return; }
    for m in now.gameObject().all_in_children::<Minigame>(false).slice().to_vec() {
        if m.alive() { dress(m); }
    }
}
every_frame! { TICK; while { SKINS.bool() || !st().live.borrow().is_empty() } { tick() } }
fn tick() {
    let s = st();
    if let Err(e) = guard(poll) { SEASON.warn(format!("[Halloween/Tasks] poll: {e}")); s.frames.set(0); }
    let mut list = s.live.take();
    list.retain_mut(|skin| {
        if !skin.owner.alive() { return false; }
        guard(|| update(skin)).map_err(|e| SEASON.warn(format!("[Halloween/Tasks] update: {e}"))).is_ok()
    });
    s.live.borrow_mut().extend(list);
}
patch! { SHIELDS = ShieldMinigame::M_Begin, (this: ShieldMinigame, task: PlayerTask); while { SKINS.bool() } postfix { shields(this) } }
patch! { DIVERT = DivertPowerMinigame::M_Begin, (this: DivertPowerMinigame, task: PlayerTask); while { SKINS.bool() } postfix { divert(this) } }
patch! { WEAPONS = WeaponsMinigame::M_Begin, (this: WeaponsMinigame, task: PlayerTask); while { SKINS.bool() } postfix { weapons(this) } }
patch! { GARBAGE = EmptyGarbageMinigame::M_Begin, (this: EmptyGarbageMinigame, task: PlayerTask); while { SKINS.bool() } postfix { garbage(this) } }
patch! { FUEL = RefuelStage::M_Begin, (this: RefuelStage, task: PlayerTask); while { SKINS.bool() } postfix { fuel(this) } }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { st().live.borrow_mut().clear() } }

il2::on_test! {
    // hskins: state | hskins off <0|1> (the plain task for a picture)
    "hskins" => |a| {
        let s = st();
        if a.first() == Some(&"off") { s.off.set(a.get(1) != Some(&"0")); }
        format!(
            "on {} applied {} live {} last '{}' game {}", enabled(), s.applied.get(), s.live.borrow().len(), s.last.borrow(),
            Minigame::Instance().live().map_or(String::new(), |g| g.class_name())
        )
    };
}
