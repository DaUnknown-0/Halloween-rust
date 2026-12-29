//! The Phantom Parade of the Impostors (C# `HwPhantomParade`, `PhantomGraph`): copies of living players walk the map for a while.
//! The host sends only the seed: every client builds the same walking graph and the same ways from it, so it must not differ from C#.
use crate::art::{rgb, rgba, sized};
use crate::rays;
use crate::shared::*;
use hw_base::options::parade as o;
use hw_base::MECHANICS;
use season::canvas::Canvas;
use season::dice::Seeded;
use season::hud;
use season::place;
use std::collections::{HashMap, HashSet, VecDeque};

const REQUEST: u8 = 3;
const START: u8 = 4;
const TOUCH: u8 = 5;
const DISSOLVE: u8 = 6;
const END: u8 = 7;
const BUTTON: &str = "Hw_PhantomParade";
const REACH: f32 = 0.25;
const MAX_EDGE: f32 = 4.5;
const PUFFS: usize = 8;
const PUFF_LIFE: f32 = 0.7;

struct Leg { t0: f32, t1: f32, a: Vector2, b: Vector2, walk: bool }
struct Phantom {
    index: u8, copy: u8, legs: Vec<Leg>, gone: bool, asked: bool,
    figure: Held<PoolablePlayer>, parts: Vec<Held<SpriteRenderer>>, name: Held<TextMeshPro>,
    body: Held<SpriteAnim>, skin: Held<SpriteAnim>, skin_idle: Held<AnimationClip>, skin_run: Held<AnimationClip>,
    runs: Option<bool>, offset: Vector3, feet: f32, pos: Vector2, left: bool,
}
struct Puff { sprite: Held<SpriteRenderer>, born: f32 }
#[derive(Default)]
struct Graph { nodes: Vec<Vector2>, edges: Vec<Vec<(usize, f32)>>, main: Vec<usize>, built: (usize, String), doors: HashMap<i32, bool> }
struct State {
    phantoms: RefCell<Vec<Phantom>>, puffs: RefCell<Vec<Puff>>, graph: RefCell<Graph>, refusal: RefCell<String>,
    running: Cell<bool>, started: Cell<f32>, seconds: Cell<f32>, speed: Cell<f32>, uses: Cell<u32>, ready_at: Cell<f32>, dissolved: Cell<u32>,
    clips: RefCell<(Gc<AnimationClip>, Gc<AnimationClip>)>, root: Held<GameObject>, button: Held<SpriteRenderer>, whoosh: Held<AudioClip>,
}
static S: MainCell<std::cell::OnceCell<State>> = MainCell::new(std::cell::OnceCell::new());
fn st() -> &'static State {
    S.get_or_init(|| State {
        phantoms: Default::default(), puffs: Default::default(), graph: Default::default(), refusal: Default::default(),
        running: Cell::new(false), started: Cell::new(0.0), seconds: Cell::new(0.0), speed: Cell::new(0.0), uses: Cell::new(0), ready_at: Cell::new(0.0), dissolved: Cell::new(0),
        clips: RefCell::new((Gc::default(), Gc::default())), root: Held::new(GameObject::NULL), button: Held::new(SpriteRenderer::NULL), whoosh: Held::new(AudioClip::NULL),
    })
}

fn enabled() -> bool { o::ON.bool() }
fn duration() -> f32 { [20.0, 25.0, 30.0, 40.0][o::DURATION.sel().clamp(0, 3) as usize] }
fn cooldown() -> f32 { [30.0, 45.0, 60.0, 90.0, 120.0, 180.0][o::COOLDOWN.sel().clamp(0, 5) as usize] }
fn uses() -> u32 { let s = o::USES.sel(); if s >= 3 { u32::MAX } else { s.max(0) as u32 + 1 } }
/// -1: none left. 0: the button works now.
fn wait() -> f32 {
    let s = st();
    if s.uses.get() >= uses() { return -1.0; }
    if s.running.get() { return s.seconds.get() - (engine::time() - s.started.get()) + cooldown(); }
    (s.ready_at.get() - engine::time()).max(0.0)
}

// ---------------------------------------------------------------------------------------------- host

fn refuse(why: String) -> bool {
    SEASON.info(format!("[Halloween/Phantom] request refused ({why})."));
    *st().refusal.borrow_mut() = why;
    false
}
fn host_request(from: PlayerControl) -> bool {
    let s = st();
    if !enabled() { return refuse("off".into()); }
    if !from.alive() || !place::impostor(from) { return refuse("not an impostor".into()); }
    if !place::in_round() || crate::omens::in_meeting() { return refuse("no round / meeting".into()); }
    if s.running.get() { return refuse("already running".into()); }
    if s.uses.get() >= uses() { return refuse("no uses left".into()); }
    if engine::time() < s.ready_at.get() { return refuse(format!("cooldown {:.0} s", s.ready_at.get() - engine::time())); }
    let mut alive: Vec<u8> = now::players().into_iter().filter(|p| common::net::alive(*p)).map(|p| p.PlayerId()).collect();
    if alive.is_empty() { return refuse("nobody alive".into()); }
    let n = (alive.len() / 2).clamp(1, 15);
    for i in (1..alive.len()).rev() { alive.swap(i, Random::Range_Int32_Int32(0, i as i32 + 1) as usize); }
    alive.truncate(n);
    let seed = Random::Range_Int32_Int32(1, i32::MAX);
    let speed = guard(|| {
        let mods = GameOptionsManager::Instance().currentNormalGameOptions().PlayerSpeedMod();
        now::me().map(|m| m.MyPhysics().Speed() * mods.clamp(0.5, 3.0))
    }).ok().flatten().unwrap_or(2.5);
    let secs = duration();
    MECHANICS.send(START, |w| {
        w.Write_Int32(seed);
        w.Write_Single(speed);
        w.Write_Single(secs);
        w.Write_Byte(alive.len() as u8);
        for id in &alive { w.Write_Byte(*id); }
    });
    apply_start(seed, speed, secs, &alive);
    s.refusal.borrow_mut().clear();
    true
}
fn host_touch(from: PlayerControl, index: u8) {
    let s = st();
    if !s.running.get() || !from.alive() || !common::net::alive(from) { return; }
    let t = engine::time() - s.started.get();
    let at = s.phantoms.borrow().iter().find(|p| p.index == index && !p.gone).map(|p| evaluate(p, t).0);
    let Some(at) = at else { return };
    let d = (from.GetTruePosition() - at).magnitude();
    if d > 1.8 {
        SEASON.info(format!("[Halloween/Phantom] touch of {index} by {} refused ({d:.1} u).", from.PlayerId()));
        return;
    }
    MECHANICS.send(DISSOLVE, |w| w.Write_Byte(index));
    apply_dissolve(index);
}
/// As the button on the map.
fn request() {
    let Some(me) = now::me() else { return };
    if now::am_host() { host_request(me); } else { MECHANICS.send(REQUEST, |_| {}); }
}

// ---------------------------------------------------------------------------------------------- the parade

fn apply_start(seed: i32, speed: f32, secs: f32, ids: &[u8]) {
    let s = st();
    apply_end("restart");
    let Some(ship) = ShipStatus::Instance().live() else { return };
    ensure_graph(ship);
    if s.graph.borrow().main.len() < 2 { SEASON.warn("[Halloween/Phantom] no walking graph on this map."); return; }
    s.running.set(true);
    s.started.set(engine::time());
    s.seconds.set(secs.clamp(5.0, 90.0));
    s.speed.set(speed.clamp(0.8, 8.0));
    s.uses.set(s.uses.get() + 1);
    s.ready_at.set(s.started.get() + s.seconds.get() + cooldown());
    let mut list = Vec::with_capacity(ids.len());
    for (i, id) in ids.iter().enumerate() {
        let mut ph = Phantom {
            index: i as u8, copy: *id, legs: timeline(seed, i as i32), gone: false, asked: false,
            figure: Held::new(PoolablePlayer::NULL), parts: Vec::new(), name: Held::new(TextMeshPro::NULL),
            body: Held::new(SpriteAnim::NULL), skin: Held::new(SpriteAnim::NULL), skin_idle: Held::new(AnimationClip::NULL), skin_run: Held::new(AnimationClip::NULL),
            runs: None, offset: Vector3::ZERO, feet: 0.36, pos: Vector2::ZERO, left: false,
        };
        if let Err(e) = guard(|| spawn(&mut ph)) { SEASON.warn(format!("[Halloween/Phantom] spawn {i} failed: {e}")); }
        place_figure(&mut ph, 0.0);
        list.push(ph);
    }
    let n = list.len();
    *s.phantoms.borrow_mut() = list;
    play_whoosh();
    SEASON.info(format!(
        "[Halloween/Phantom] parade of {n} for {:.0} s (seed {seed}, speed {:.2}, graph {} nodes); copies {}",
        s.seconds.get(), s.speed.get(), s.graph.borrow().main.len(), ids.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
    ));
}
fn destroy_figure(p: &Phantom) { if let Some(f) = p.figure.get().live() { UObject::Destroy(f.gameObject()); } }
fn apply_end(why: &str) {
    let s = st();
    let was = s.running.replace(false);
    for p in s.phantoms.take() { destroy_figure(&p); }
    if was { SEASON.info(format!("[Halloween/Phantom] parade over ({why}).")); }
}
fn apply_dissolve(index: u8) {
    let s = st();
    let puff;
    {
        let mut list = s.phantoms.borrow_mut();
        let Some(p) = list.iter_mut().find(|p| p.index == index && !p.gone) else { return };
        p.gone = true;
        let at = p.figure.get().live().map(|f| f.transform().position()).unwrap_or(v3(p.pos.x, p.pos.y, 0.0));
        puff = at;
        destroy_figure(p);
        p.parts.clear();
    }
    s.dissolved.set(s.dissolved.get() + 1);
    spawn_puff(puff);
    SEASON.info(format!("[Halloween/Phantom] {index} fell apart into mist."));
}
fn timeline(seed: i32, i: i32) -> Vec<Leg> {
    let s = st();
    let graph = s.graph.borrow();
    let g = &graph.main;
    let (seconds, speed) = (s.seconds.get(), s.speed.get());
    let mut rng = Seeded::new(seed.wrapping_mul(31).wrapping_add(i.wrapping_mul(7919)).wrapping_add(17));
    let mut cur = g[rng.below(g.len())];
    let mut t = rng.unit() as f32 * 1.2;
    let mut legs = vec![Leg { t0: 0.0, t1: t, a: graph.nodes[cur], b: graph.nodes[cur], walk: false }];
    let mut leg = 0;
    while leg < 16 && t < seconds + 1.0 {
        leg += 1;
        let mut target = cur;
        for _ in 0..6 {
            target = g[rng.below(g.len())];
            if (graph.nodes[target] - graph.nodes[cur]).magnitude() > 6.0 { break; }
        }
        let path = graph.path(cur, target);
        let Some(path) = path.filter(|p| p.len() >= 2) else { cur = target; continue };
        for k in 1..path.len() {
            let (a, b) = (graph.nodes[path[k - 1]], graph.nodes[path[k]]);
            let dt = (b - a).magnitude() / speed;
            legs.push(Leg { t0: t, t1: t + dt, a, b, walk: true });
            t += dt;
        }
        cur = target;
        let pause = 0.8 + rng.unit() as f32 * 2.6;
        let p = graph.nodes[cur];
        legs.push(Leg { t0: t, t1: t + pause, a: p, b: p, walk: false });
        t += pause;
    }
    legs
}
/// Where it is at `t`, whether it walks, and which way along x.
fn evaluate(p: &Phantom, t: f32) -> (Vector2, bool, f32) {
    for l in &p.legs {
        if t > l.t1 { continue; }
        let k = if l.t1 > l.t0 { ((t - l.t0) / (l.t1 - l.t0)).clamp(0.0, 1.0) } else { 1.0 };
        return (l.a + (l.b - l.a) * k, l.walk, l.b.x - l.a.x);
    }
    (p.legs.last().map_or(Vector2::ZERO, |l| l.b), false, 0.0)
}
fn root() -> GameObject {
    let s = st();
    s.root.get().live().unwrap_or_else(|| {
        let go = GameObject::named("Hw_Phantoms");
        UObject::DontDestroyOnLoad(go);
        s.root.set(go);
        go
    })
}
/// The layer of the living players: like them a phantom is not seen in the dark. On the layer of the ship (C#) the shadows show it in the raw
/// colours of its pictures.
const PLAYERS: i32 = 8;
fn set_layer(go: GameObject, layer: i32) {
    go.set_layer(layer);
    for t in go.all_in_children::<Transform>(true).slice() { t.gameObject().set_layer(layer); }
}
/// What the copied player looks like right now (a morphed or camouflaged one as he shows).
fn outfit_of(src: PlayerControl) -> Option<NetworkedPlayerInfo_PlayerOutfit> {
    let def = now::data(src)?.DefaultOutfit().some()?;
    let cos = src.cosmetics().live();
    let text = |s: Option<Str>, or: Str| s.filter(|s| !s.is_null()).unwrap_or(or).to_string();
    let o = NetworkedPlayerInfo_PlayerOutfit::new();
    o.set_ColorId(cos.map_or(def.ColorId(), |c| c.ColorId()));
    o.set_HatId(&text(cos.and_then(|c| c.hat().live()).and_then(|h| h.Hat().live()).map(|d| d.ProductId()), def.HatId())[..]);
    o.set_VisorId(&text(cos.and_then(|c| c.visor().live()).and_then(|v| v.visorData().cast::<CosmeticData>().some()).map(|d| d.ProductId()), def.VisorId())[..]);
    o.set_SkinId(&text(cos.and_then(|c| c.skin().live()).and_then(|k| k.data().live()).map(|d| d.ProductId()), def.SkinId())[..]);
    o.set_PetId("pet_EmptyPet");
    o.set_PlayerName(&text(cos.and_then(|c| c.nameText().live()).map(|n| n.text()), def.PlayerName())[..]);
    Some(o)
}
/// As large as the copied player, his name and the name of his colour where they stand on him. The figure of the intro is drawn more than twice as
/// large and carries its name on the belly, which gave the phantoms away at first sight (the C# version still does).
fn like_the_player(f: PoolablePlayer, src: PlayerControl) -> Option<()> {
    let (own, real) = (f.cosmetics().live()?, src.cosmetics().live()?);
    let body = |c: CosmeticsLayer| Some(c.currentBodySprite().BodySprite().live()?.transform());
    let (a, b) = (body(own)?, body(real)?);
    let grow = |t: Transform, like: Transform| {
        let k = (like.lossyScale().y / t.lossyScale().y).abs();
        if (0.05..20.0).contains(&k) { Some(k) } else { None }
    };
    let s = f.transform().localScale();
    if let Some(k) = grow(a, b) { f.transform().set_localScale(v3(s.x * k, s.y * k, s.z)); }
    for (t, like) in [(own.nameText(), real.nameText()), (own.colorBlindText(), real.colorBlindText())] {
        let (Some(t), Some(like)) = (t.live(), like.live()) else { continue };
        t.set_fontSize(like.fontSize());
        let (at, to) = (t.transform(), like.transform());
        let s = at.localScale();
        if let Some(k) = grow(at, to) { at.set_localScale(v3(s.x * k, s.y * k, s.z)); }
        at.set_position(a.position() + (to.position() - b.position()));
    }
    if let (Some(t), Some(like)) = (own.colorBlindText().live(), real.colorBlindText().live()) {
        t.set_text(like.text());
        t.set_color(like.color());
        t.gameObject().SetActive(like.gameObject().activeSelf());
    }
    Some(())
}
fn spawn(ph: &mut Phantom) {
    let src = now::player(ph.copy);
    let prefab = now::hud().and_then(|h| h.IntroPrefab().live()).and_then(|i| i.PlayerPrefab().live());
    let (Some(src), Some(prefab)) = (src, prefab) else {
        SEASON.warn(format!("[Halloween/Phantom] no {} for {}.", if src.is_none() { "player" } else { "prefab" }, ph.index));
        return;
    };
    let f = game::instantiate(prefab, root().transform());
    f.gameObject().set_name(format!("Phantom{}", ph.index).as_str());
    ph.figure.set(f);
    let outfit = outfit_of(src);
    if let Some(o) = outfit {
        if let Err(e) = guard(|| f.UpdateFromPlayerOutfit(o, PlayerMaterial_MaskType::None, false, false, Delegate::NULL, false)) { SEASON.warn(format!("[Halloween/Phantom] outfit: {e}")); }
        let _ = guard(|| {
            f.ToggleName(true);
            f.SetName(o.PlayerName());
            if let Some(n) = src.cosmetics().live().and_then(|c| c.nameText().live()) { f.SetNameColor(n.color()); }
        });
    }
    set_layer(f.gameObject(), PLAYERS);
    f.transform().set_localScale(src.transform().localScale());
    if let Err(e) = guard(|| like_the_player(f, src)) { SEASON.warn(format!("[Halloween/Phantom] size and names: {e}")); }
    ph.offset = v3(0.0, 0.36, 0.0);
    let _ = guard(|| {
        let body = src.cosmetics().currentBodySprite().BodySprite().transform().position();
        let feet = src.GetTruePosition().xy0();
        f.transform().set_position(Vector3::ZERO);
        let own = f.cosmetics().currentBodySprite().BodySprite().transform().position();
        ph.offset = ((body - feet) - (own - f.transform().position())).with_z(0.0);
    });
    ph.feet = place::feet_offset(src);
    let _ = guard(|| ph.name.set(f.cosmetics().nameText()));
    if let Err(e) = guard(|| wire_body(ph, f)) { SEASON.warn(format!("[Halloween/Phantom] body animation: {e}")); }
    ph.parts = f.gameObject().all_in_children::<SpriteRenderer>(true).slice().iter().map(|r| Held::new(*r)).collect();
    ph.runs = None;
}
fn clips() -> (AnimationClip, AnimationClip) {
    let s = st();
    let have = { let c = s.clips.borrow(); (c.0.get(), c.1.get()) };
    if have.0.alive() && have.1.alive() { return have; }
    let Some(g) = now::me().and_then(|m| m.MyPhysics().Animations().group().some()) else { return have };
    let found = (g.IdleAnim(), g.RunAnim());
    *s.clips.borrow_mut() = (found.0.into(), found.1.into());
    found
}
fn wire_body(ph: &mut Phantom, f: PoolablePlayer) {
    let Some(body) = f.cosmetics().currentBodySprite().BodySprite().live() else { return };
    if !clips().0.alive() { return; }
    let go = body.gameObject();
    let anim = go.get::<SpriteAnim>().live().unwrap_or_else(|| { if !go.get::<Animator>().alive() { go.add::<Animator>(); } go.add() });
    ph.body.set(anim);
}
/// The skin of a figure comes later than the figure.
fn wire_skin(ph: &mut Phantom, f: PoolablePlayer) {
    if ph.skin.get().alive() { return; }
    let _ = guard(|| {
        let (Some(view), Some(anim)) = (f.GetSkinView().live(), f.GetSkinSpriteAnim().live()) else { return };
        let (Some(idle), Some(run)) = (view.IdleAnim().live(), view.RunAnim().live()) else { return };
        ph.skin_idle.set(idle);
        ph.skin_run.set(run);
        ph.skin.set(anim);
        ph.runs = None;
    });
}
fn place_figure(ph: &mut Phantom, t: f32) {
    let (pos, moving, dx) = evaluate(ph, t);
    ph.pos = pos;
    let Some(f) = ph.figure.get().live() else { return };
    f.transform().set_position(v3(pos.x + ph.offset.x, pos.y + ph.offset.y, (pos.y + ph.feet) / 1000.0));
    if dx.abs() > 0.02 { ph.left = dx < 0.0; }
    let _ = guard(|| f.SetFlipX(ph.left));
    wire_skin(ph, f);
    if ph.runs != Some(moving) {
        ph.runs = Some(moving);
        let (idle, run) = clips();
        let clip = if moving { run } else { idle };
        if ph.body.get().alive() && clip.alive() { let _ = guard(|| ph.body.get().Play(clip, 1.0)); }
        let skin = if moving { ph.skin_run.get() } else { ph.skin_idle.get() };
        if ph.skin.get().alive() && skin.alive() { let _ = guard(|| ph.skin.get().Play(skin, 1.0)); }
    }
    let mut a = (t / 0.6).clamp(0.0, 1.0) * ((st().seconds.get() - t) / 0.6).clamp(0.0, 1.0);
    if now::me().is_some_and(place::impostor) { a *= 0.6; }
    set_alpha(ph, a);
}
fn set_alpha(ph: &Phantom, a: f32) {
    for r in ph.parts.iter().filter_map(|r| r.get().live()) {
        let c = r.color();
        if (c.a - a).abs() > 0.003 { r.set_color(c.alpha(a)); }
    }
    if let Some(n) = ph.name.get().live() { let c = n.color(); if (c.a - a).abs() > 0.003 { n.set_color(c.alpha(a)); } }
}
fn busy() -> bool { st().running.get() || !st().puffs.borrow().is_empty() }
every_frame! { TICK; while { busy() } { tick() } }
fn tick() {
    tick_puffs();
    let s = st();
    if !s.running.get() { return; }
    if !place::in_round() { return apply_end("no round"); }
    let t = engine::time() - s.started.get();
    if t >= s.seconds.get() {
        if now::am_host() { MECHANICS.send(END, |_| {}); apply_end("time"); }
        else if t >= s.seconds.get() + 1.5 { apply_end("time (local)"); }
        else { for p in s.phantoms.borrow().iter() { set_alpha(p, 0.0); } }
        return;
    }
    let me = now::me().filter(|m| common::net::alive(*m) && !crate::omens::in_meeting()).map(|m| (m, m.GetTruePosition()));
    let mut list = s.phantoms.take();
    let mut touched = Vec::new();
    for ph in list.iter_mut().filter(|p| !p.gone) {
        if !ph.figure.get().alive() && now::player(ph.copy).is_some() { let _ = guard(|| spawn(ph)); }
        place_figure(ph, t);
        let Some((_, at)) = me else { continue };
        if ph.asked || t < 0.6 || (ph.pos - at).magnitude() >= 0.5 { continue; }
        ph.asked = true;
        touched.push(ph.index);
    }
    *s.phantoms.borrow_mut() = list;
    for index in touched {
        let Some((me, _)) = me else { break };
        if now::am_host() { host_touch(me, index); } else { MECHANICS.send(TOUCH, |w| w.Write_Byte(index)); }
    }
}
fn on_meeting() {
    apply_end("meeting");
    st().ready_at.set(st().ready_at.get().max(engine::time() + 10.0));
}
fn reset() {
    apply_end("reset");
    st().uses.set(0);
    st().ready_at.set(engine::time() + 15.0);
    for p in st().puffs.take() { if let Some(r) = p.sprite.get().live() { UObject::Destroy(r.gameObject()); } }
    st().button.set(SpriteRenderer::NULL);
}

// ---------------------------------------------------------------------------------------------- walking graph

fn is_door(doors: &mut HashMap<i32, bool>, c: Collider2D) -> bool { *doors.entry(c.GetInstanceID()).or_insert_with(|| guard(|| crate::mirrors::is_door(c)).unwrap_or(false)) }
/// Something solid that is no door within this distance.
fn blocked(doors: &mut HashMap<i32, bool>, at: Vector2, r: f32, mask: i32) -> bool {
    Physics2D::OverlapCircleAll(at, r, mask).iter().any(|c| c.alive() && !c.isTrigger() && !is_door(doors, c))
}
/// A circle of `REACH` gets from `a` to `b`, doors aside.
fn clear(doors: &mut HashMap<i32, bool>, a: Vector2, b: Vector2, mask: i32) -> bool {
    let (d, len) = (b - a, (b - a).magnitude());
    if len < 0.01 { return true; }
    let way = d / len;
    let Some(first) = rays::first_circle(a, REACH, way, len, mask) else { return true };
    // only behind a door does the rest of the way matter
    is_door(doors, rays::collider(&first)) && rays::circle_all(a, REACH, way, len, mask).slice().iter().all(|h| is_door(doors, rays::collider(h)))
}
impl Graph {
    /// Dijkstra with the same small heap as C#: ties have to fall the same way on every client.
    fn path(&self, a: usize, b: usize) -> Option<Vec<usize>> {
        let n = self.nodes.len();
        let mut dist = vec![f32::MAX; n];
        let mut prev = vec![usize::MAX; n];
        let mut heap: Vec<(f32, usize)> = Vec::new();
        fn push(heap: &mut Vec<(f32, usize)>, d: f32, u: usize) {
            heap.push((d, u));
            let mut i = heap.len() - 1;
            while i > 0 {
                let p = (i - 1) / 2;
                if heap[p].0 <= heap[i].0 { break; }
                heap.swap(p, i);
                i = p;
            }
        }
        fn pop(heap: &mut Vec<(f32, usize)>) -> (f32, usize) {
            let top = heap.swap_remove(0);
            let mut i = 0;
            loop {
                let (l, r, mut m) = (2 * i + 1, 2 * i + 2, i);
                if l < heap.len() && heap[l].0 < heap[m].0 { m = l; }
                if r < heap.len() && heap[r].0 < heap[m].0 { m = r; }
                if m == i { break; }
                heap.swap(m, i);
                i = m;
            }
            top
        }
        dist[a] = 0.0;
        push(&mut heap, 0.0, a);
        while !heap.is_empty() {
            let (d, u) = pop(&mut heap);
            if d > dist[u] { continue; }
            if u == b { break; }
            for &(to, len) in &self.edges[u] {
                let nd = d + len;
                if nd < dist[to] { dist[to] = nd; prev[to] = u; push(&mut heap, nd, to); }
            }
        }
        if dist[b] == f32::MAX { return None; }
        let mut path = vec![b];
        let mut v = b;
        while prev[v] != usize::MAX { v = prev[v]; path.push(v); }
        path.reverse();
        Some(path)
    }
    /// The parts of the graph a vent belongs to (with 8 places or more), else the largest.
    fn keep(&mut self, vents: &[usize]) {
        let n = self.nodes.len();
        let mut part = vec![usize::MAX; n];
        let mut sizes: Vec<usize> = Vec::new();
        for s in 0..n {
            if part[s] != usize::MAX { continue; }
            let (nc, mut size) = (sizes.len(), 0);
            let mut q = VecDeque::from([s]);
            part[s] = nc;
            while let Some(u) = q.pop_front() {
                size += 1;
                for &(to, _) in &self.edges[u] { if part[to] == usize::MAX { part[to] = nc; q.push_back(to); } }
            }
            sizes.push(size);
        }
        let mut keep: HashSet<usize> = vents.iter().map(|v| part[*v]).filter(|c| sizes[*c] >= 8).collect();
        if keep.is_empty() {
            let best = sizes.iter().enumerate().fold(None, |b: Option<(usize, usize)>, (i, s)| if b.is_none_or(|b| *s > b.1) { Some((i, *s)) } else { b });
            if let Some((i, _)) = best { keep.insert(i); }
        }
        self.main = (0..n).filter(|i| keep.contains(&part[*i])).collect();
    }
}
fn ensure_graph(ship: ShipStatus) {
    let s = st();
    let map = common::atlas::key().unwrap_or_default().to_string();
    let key = (ship.ptr() as usize, map);
    { let g = s.graph.borrow(); if g.built == key && !g.main.is_empty() { return; } }
    let started = std::time::Instant::now();
    let mut g = Graph { built: key, ..Default::default() };
    let mut doors = HashMap::new();
    let mask = Constants::ShipAndObjectsMask();
    let mut at_vents = Vec::new();
    let mut vents: Vec<Vent> = ship.AllVents().iter().filter(|v| v.alive()).collect();
    vents.sort_by_key(|v| v.Id());
    for v in vents {
        let c = v.transform().position().xy();
        for off in [v2(0.7, 0.0), v2(-0.7, 0.0), v2(0.0, -0.6), v2(0.0, 0.6)] {
            if !blocked(&mut doors, c + off, 0.3, mask) && clear(&mut doors, c, c + off, mask) { at_vents.push(g.nodes.len()); g.nodes.push(c + off); }
        }
    }
    let mut rooms: Vec<(i32, Vector3, Vector3, Collider2D)> = ship.AllRooms().iter().filter(|r| r.alive() && r.roomArea().alive())
        .map(|r| { let b = r.roomArea().bounds(); (r.RoomId().0 as i32, b.center, b.extents, r.roomArea()) }).collect();
    rooms.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.x.total_cmp(&b.1.x)).then(a.1.y.total_cmp(&b.1.y)));
    for (ri, (id, center, extents, area)) in rooms.iter().enumerate() {
        let (min, max) = (*center - *extents, *center + *extents);
        let size = *extents * 2.0;
        let mut rng = Seeded::new(1009i32.wrapping_add(id.wrapping_mul(7919)).wrapping_add(ri as i32 * 131));
        let most = if *id == SystemTypes::Outside.0 as i32 { 160 } else { 70 };
        let mut want = ((size.x * size.y / 2.2).round_ties_even() as i32).clamp(6, most);
        let mut t = 0;
        // as in C# the number of tries falls with every place found
        while t < want * 4 && want > 0 {
            t += 1;
            let x = min.x + (max.x - min.x) * (rng.unit() as f32).clamp(0.0, 1.0);
            let y = min.y + (max.y - min.y) * (rng.unit() as f32).clamp(0.0, 1.0);
            let p = v2(x, y);
            if !area.OverlapPoint(p) || blocked(&mut doors, p, 0.38, mask) { continue; }
            g.nodes.push(p);
            want -= 1;
        }
    }
    let n = g.nodes.len();
    g.edges = vec![Vec::new(); n];
    for i in 0..n {
        let mut near: Vec<(usize, f32)> = (i + 1..n).map(|j| (j, (g.nodes[j] - g.nodes[i]).magnitude())).filter(|(_, d)| *d < MAX_EDGE && *d > 0.05).collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (j, d) in near.into_iter().take(10) {
            if !clear(&mut doors, g.nodes[i], g.nodes[j], mask) { continue; }
            g.edges[i].push((j, d));
            g.edges[j].push((i, d));
        }
    }
    g.keep(&at_vents);
    g.doors = doors;
    SEASON.info(format!("[Halloween/Phantom] graph {n} nodes, {} edges, {} walkable, {} ms", g.edges.iter().map(Vec::len).sum::<usize>() / 2, g.main.len(), started.elapsed().as_millis()));
    *s.graph.borrow_mut() = g;
}

// ---------------------------------------------------------------------------------------------- mist, sound, button on the map

fn puff(i: usize) -> Sprite {
    sized("phantom", &format!("phantom_mist_{}.png", i + 1), 1.2, v2(0.5, 0.3), || draw_mist(i).texture())
}
fn draw_mist(i: usize) -> Canvas {
    let mut c = Canvas::new(128, 128);
    let k = i as f32 / (PUFFS - 1) as f32;
    let mut rng = Seeded::new(21);
    for _ in 0..14 {
        let (ang, rr) = (rng.unit() as f32 * std::f32::consts::TAU, rng.unit() as f32);
        let (cx, cy) = (64.0 + ang.cos() * rr * (14.0 + 34.0 * k), 50.0 + ang.sin() * rr * (10.0 + 22.0 * k) + 30.0 * k);
        let size = (10.0 + 8.0 * rng.unit() as f32) * (0.8 + 0.9 * k);
        c.disc(cx, cy, size, rgba(0.85, 0.85, 0.95, 0.5 * (1.0 - k * 0.85)));
    }
    c.disc(64.0, 50.0 + 20.0 * k, 18.0 * (1.0 - k), rgba(1.0, 1.0, 1.0, 0.6 * (1.0 - k)));
    c
}
fn spawn_puff(at: Vector3) {
    let go = GameObject::named("PhantomMist");
    go.set_layer(11);
    UObject::DontDestroyOnLoad(go);
    go.transform().set_position(v3(at.x, at.y - 0.2, at.z - 0.01));
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(puff(0));
    st().puffs.borrow_mut().push(Puff { sprite: Held::new(r), born: engine::time() });
}
fn tick_puffs() {
    st().puffs.borrow_mut().retain(|p| {
        let t = engine::time() - p.born;
        let Some(r) = p.sprite.get().live() else { return false };
        if t >= PUFF_LIFE { UObject::Destroy(r.gameObject()); return false; }
        r.set_sprite(puff(((t / PUFF_LIFE * PUFFS as f32) as usize).min(PUFFS - 1)));
        true
    });
}
fn play_whoosh() {
    let s = st();
    let clip = SEASON.cue("phantom").get().live().or_else(|| s.whoosh.get().live()).unwrap_or_else(|| {
        let mut noise = Seeded::new(7);
        let (mut low, mut lower, mut phase) = (0.0f32, 0.0f32, 0.0f64);
        let c = hud::make_clip("phantom_whoosh", 1.8, |t, len| {
            let u = t / len;
            let env = (u * std::f32::consts::PI).sin();
            let cut = 0.02 + 0.10 * env.clamp(0.0, 1.0);
            low += (noise.unit() as f32 * 2.0 - 1.0 - low) * cut;
            lower += (low - lower) * cut;
            phase += 2.0 * std::f64::consts::PI * (220.0 + 110.0 * u as f64) / 44100.0;
            env * (0.6 * lower + 0.12 * phase.sin() as f32 * (1.0 + 0.3 * (t * 30.0).sin()))
        });
        s.whoosh.set(c);
        c
    });
    hud::play(clip, 0.7, 0.0);
}
fn icon(width: f32) -> Sprite { sized("phantom", "icon_phantom_parade.png", width, v2(0.5, 0.5), || draw_icon().texture()) }
fn draw_icon() -> Canvas {
    let mut c = Canvas::new(256, 256);
    let ink = rgb(0.12, 0.08, 0.16);
    c.disc(128.0, 128.0, 122.0, ink);
    c.disc(128.0, 128.0, 112.0, rgb(0.42, 0.30, 0.62));
    c.disc(128.0, 128.0, 100.0, rgb(0.30, 0.20, 0.46));
    for (cx, cy, s, a) in [(78.0, 128.0, 0.7, 0.55), (178.0, 132.0, 0.7, 0.55), (128.0, 116.0, 1.15, 1.0f32)] {
        let w = rgba(0.95, 0.95, 1.0, a);
        c.ellipse(cx, cy + 14.0 * s, 30.0 * s, 34.0 * s, w);
        c.rect(cx - 30.0 * s, cy - 22.0 * s, cx + 30.0 * s, cy + 14.0 * s, w);
        for k in 0..4 { c.disc(cx - 22.5 * s + k as f32 * 15.0 * s, cy - 22.0 * s, 7.5 * s, w); }
        c.ellipse(cx - 11.0 * s, cy + 18.0 * s, 5.0 * s, 8.0 * s, ink);
        c.ellipse(cx + 11.0 * s, cy + 18.0 * s, 5.0 * s, 8.0 * s, ink);
        c.ellipse(cx, cy + 2.0 * s, 6.0 * s, 7.0 * s, ink);
    }
    c
}
/// Middle of the largest room: there the button stands on the map.
fn button_spot(ship: ShipStatus) -> Vector2 {
    ship.AllRooms().iter().filter(|r| r.alive() && r.roomArea().alive() && r.RoomId() != SystemTypes::Outside && r.RoomId() != SystemTypes::Hallway)
        .map(|r| { let b = r.roomArea().bounds(); (b.extents.x * b.extents.y, b.center.xy()) })
        .fold(None, |best: Option<(f32, Vector2)>, r| if best.is_none_or(|b| r.0 > b.0) { Some(r) } else { best })
        .map_or(Vector2::ZERO, |r| r.1)
}
fn bind_map(map: MapBehaviour) {
    let Some(ov) = map.infectedOverlay().live() else { return };
    let Some(ship) = ShipStatus::Instance().live() else { return };
    let under = ov.transform();
    let have = under.Find(BUTTON).live();
    let want = enabled() && now::me().is_some_and(place::impostor) && place::in_round();
    if !want {
        if let Some(t) = have { t.gameObject().SetActive(false); }
        st().button.set(SpriteRenderer::NULL);
        return;
    }
    let rooms: Vec<MapRoom> = ov.rooms().iter().filter(|r| r.alive()).collect();
    let Some(template) = rooms.iter().find_map(|r| r.special().live()) else { return };
    let t = have.unwrap_or_else(|| {
        let go = game::instantiate(template.gameObject(), under);
        go.set_name(BUTTON);
        go.transform()
    });
    t.gameObject().SetActive(true);
    let parent = map.HerePoint().live().map(|h| h.transform().parent()).unwrap_or_else(|| map.transform());
    let sx = if ship.transform().localScale().x < 0.0 { -1.0 } else { 1.0 };
    let size = template.sprite().live().map_or(0.4, |s| s.bounds().extents.x * 2.0 * template.transform().lossyScale().x);
    let world = button_spot(ship);
    let mut at = parent.TransformPoint(v3(world.x / ship.MapScale() * sx, world.y / ship.MapScale(), 0.0));
    let mut others: Vec<Vector3> = Vec::new();
    for r in &rooms {
        for p in [r.special(), r.door()] { if let Some(p) = p.live().filter(|p| p.gameObject().activeInHierarchy()) { others.push(p.transform().position()); } }
    }
    for i in 0..under.childCount() {
        let c = under.GetChild(i);
        if c.alive() && !c.same(t) && c.name().to_string().starts_with("Atlas_VCrisis") && c.gameObject().activeSelf() { others.push(c.position()); }
    }
    for _ in 0..6 {
        if !others.iter().any(|o| (o.xy() - at.xy()).magnitude() < size * 1.1) { break; }
        at.y -= size * 1.1;
    }
    t.set_position(at.with_z(template.transform().position().z));
    let Some(r) = t.gameObject().get::<SpriteRenderer>().live() else { return };
    if let Some(s) = template.sprite().live() { r.set_sprite(icon(s.bounds().extents.x * 2.0)); }
    if let Some(b) = t.gameObject().get::<ButtonBehavior>().live() {
        b.set_OnClick(Button_ButtonClickedEvent::new());
        b.OnClick().AddListener(unity_action(|| { if wait() == 0.0 && !st().running.get() { request(); } }));
    }
    st().button.set(r);
}
patch! { MAP = MapBehaviour::M_Show, (this: MapBehaviour, options: MapOptions); while { o::ON.bool() } postfix @LOW { bind_map(this) } }
patch! { MAP_TINT = MapBehaviour::M_FixedUpdate, (this: MapBehaviour); while { st().button.get().alive() } postfix {
    if let Some(r) = st().button.get().live() {
        let w = wait();
        r.set_color(if st().running.get() { rgb(1.0, 0.55, 0.55) } else if w != 0.0 { rgb(0.5, 0.5, 0.5) } else { Color::WHITE });
    }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); postfix { on_meeting() } }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset() } }

pub(crate) fn start() {
    MECHANICS.on(REQUEST, |_, _, from| if now::am_host() { host_request(from); });
    MECHANICS.on(START, |_, r, from| {
        let seed = r.ReadInt32();
        let (speed, secs) = (r.ReadSingle(), r.ReadSingle());
        let n = r.ReadByte();
        let ids: Vec<u8> = (0..n).map(|_| r.ReadByte()).collect();
        if common::net::require_host(from, "Phantom.Start") && speed.is_finite() && secs.is_finite() { apply_start(seed, speed, secs, &ids); }
    });
    MECHANICS.on(TOUCH, |_, r, from| {
        let i = r.ReadByte();
        if now::am_host() { host_touch(from, i); }
    });
    MECHANICS.on(DISSOLVE, |_, r, from| {
        let i = r.ReadByte();
        if common::net::require_host(from, "Phantom.Dissolve") { apply_dissolve(i); }
    });
    MECHANICS.on(END, |_, _, from| if common::net::require_host(from, "Phantom.End") { apply_end("host") });
}

il2::on_test! {
    // hparade: state | hparade start (as the button on the map) | hparade beside (me next to one) | hparade end | hparade paths <seed>
    "hparade" => |a| {
        match a.first() {
            Some(x) if *x == "start" => request(),
            Some(x) if *x == "end" => apply_end("test"),
            Some(x) if *x == "beside" => {
                let at = st().phantoms.borrow().iter().find(|p| !p.gone).map(|p| p.pos);
                if let (Some(at), Some(me)) = (at, now::me()) { me.NetTransform().RpcSnapTo(at + v2(1.3, 0.3)); }
            }
            Some(x) if *x == "names" => {
                let list = st().phantoms.borrow();
                let Some((f, src)) = list.iter().find_map(|p| Some((p.figure.get().live()?, now::player(p.copy)?))) else { return "none".into() };
                let tell = |c: CosmeticsLayer| {
                    let body = c.currentBodySprite().BodySprite().transform();
                    [Some(c.nameText()), c.colorBlindText().live()].into_iter().flatten().map(|t| {
                        let (d, up) = (t.transform().position() - body.position(), t.transform().parent());
                        format!("'{}' {:?} on {} {:.2},{:.2},{:.3} scale {:.2} font {:.2} layer {} parent {} at {:.2},{:.2} rect {:.2},{:.2}", t.text(), t.alignment().0, t.gameObject().activeInHierarchy(), d.x, d.y, d.z,
                            t.transform().lossyScale().y, t.fontSize(), t.gameObject().layer(), up.gameObject().name(), up.localPosition().x, up.localPosition().y, t.rectTransform().rect().width, t.rectTransform().rect().height)
                    }).collect::<Vec<_>>().join(" | ")
                };
                return format!("own [{}] real [{}] layer of the player {} {}", tell(f.cosmetics()), tell(src.cosmetics()), src.gameObject().layer(), src.cosmetics().currentBodySprite().BodySprite().gameObject().layer());
            }
            Some(x) if *x == "map" => { if let Some(m) = MapBehaviour::Instance().live() { bind_map(m); } }
            Some(x) if *x == "press" => { if let Some(b) = st().button.get().live().and_then(|r| r.gameObject().get::<ButtonBehavior>().live()) { b.OnClick().Invoke(); } }
            _ => {}
        }
        let s = st();
        let t = engine::time() - s.started.get();
        let list = s.phantoms.borrow();
        format!(
            "on {} running {} phantoms {} gone {} dissolved {} uses {} wait {:.1} button {} graph {} nodes {} edges {} hash {:.3} '{}' at {}",
            enabled(), s.running.get(), list.len(), list.iter().filter(|p| p.gone).count(), s.dissolved.get(), s.uses.get(), wait(),
            s.button.get().live().is_some_and(|r| r.gameObject().activeInHierarchy()), s.graph.borrow().main.len(),
            s.graph.borrow().nodes.len(), s.graph.borrow().edges.iter().map(Vec::len).sum::<usize>() / 2, s.graph.borrow().nodes.iter().map(|p| p.x * 0.37 + p.y).sum::<f32>(), s.refusal.borrow(),
            list.iter().take(3).map(|p| { let at = evaluate(p, t).0; format!("{}:{:.2},{:.2}", p.copy, at.x, at.y) }).collect::<Vec<_>>().join(" ")
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_way_through_a_small_graph() {
        let mut g = Graph { nodes: (0..5).map(|i| v2(i as f32, 0.0)).collect(), ..Default::default() };
        g.edges = vec![vec![(1, 1.0)], vec![(0, 1.0), (2, 1.0)], vec![(1, 1.0), (3, 1.0)], vec![(2, 1.0)], vec![]];
        assert_eq!(g.path(0, 3), Some(vec![0, 1, 2, 3]));
        assert_eq!(g.path(0, 4), None);
        g.keep(&[0]);
        assert_eq!(g.main, vec![0, 1, 2, 3]);
    }
}
