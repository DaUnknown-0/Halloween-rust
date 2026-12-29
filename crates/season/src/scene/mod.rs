//! Kill scenes of the costumes, drawn picture by picture: instead of the scene of the game, for the one who is killed. They wait in a queue, play on
//! the hud and end with the round or a meeting.
//! Layers of a scene `key`, `hats.hk_<key>_<layer>_<frame from 01>.png`: `u..`/`o..` the killer below and above the back, `v..` the victim (`rest`
//! as drawn, `body` and `shade` in the colours of the player), `back`, `front`, `glow`. Cut out pictures say where they belong.
mod figure;
mod pictures;
use crate::prelude::*;
use crate::wear::{self, Wardrobe};
use common::assets::Cue;
use common::season::SCENE;
use figure::Figure;
use pictures::Film;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Scene {
    pub key: &'static str, pub frames: i32,
    /// Frames at which the band lights up.
    pub flashes: &'static [i32],
    /// Seconds the last picture stays.
    pub hold: f32, pub fps: f32,
    /// The killer is drawn as well, in his colours.
    pub killer: bool,
    /// The band lights up and fades over several frames instead of one.
    pub flows: bool,
}
impl Scene {
    pub const fn new(key: &'static str, frames: i32, flashes: &'static [i32]) -> Scene { Scene { key, frames, flashes, hold: 0.0, fps: 15.0, killer: false, flows: false } }
    pub const fn hold(self, hold: f32) -> Scene { Scene { hold, ..self } }
    pub const fn fps(self, fps: f32) -> Scene { Scene { fps, ..self } }
    pub const fn killer(self) -> Scene { Scene { killer: true, ..self } }
    pub const fn flows(self) -> Scene { Scene { flows: true, ..self } }
    fn flash(&self, frame: i32) -> f32 { let reach = if self.flows { 4.0 } else { 1.0 }; self.flashes.iter().map(|f| 1.0 - (frame - f).abs() as f32 / reach).fold(0.0, f32::max) }
    fn file(&self, layer: &str, frame: i32) -> String { format!("hats.hk_{}_{layer}_{:02}.png", self.key, frame + 1) }
}
const LAYERS: [&str; 12] = ["urest", "ubody", "ushade", "back", "orest", "obody", "oshade", "vrest", "vbody", "vshade", "front", "glow"];
const FIRST_FRONT: usize = 10;
const BAND: Color = Color::rgb(0.588, 0.055, 0.078);
const BAND_HIT: Color = Color::rgb(0.925, 0.235, 0.204);
/// Seconds a kill waits for the one before, and for its first picture.
const PATIENCE: f32 = 20.0;
const FIRST_PICTURE: f32 = 1.0;

struct Next { home: &'static Wardrobe, scene: Scene, victim: i32, killer: i32, glow: bool, sound: Option<&'static Cue>, until: f32 }
struct Playing {
    home: &'static Wardrobe, scene: Scene, film: Film, figure: Option<Figure>, root: Gc<GameObject>, dim: Gc<SpriteRenderer>, band: Gc<SpriteRenderer>, layers: Vec<Gc<SpriteRenderer>>,
    sound: Cell<Option<&'static Cue>>, sounding: Cell<Option<&'static Cue>>, begun: f32, start: Cell<Option<f32>>, frame: Cell<i32>, left_out: Cell<i32>,
    /// The dark lies in front until the figure has its clothes on: so many frames so far.
    curtain: Cell<Option<u8>>,
}
static QUEUE: MainCell<RefCell<VecDeque<Next>>> = MainCell::new(RefCell::new(VecDeque::new()));
static NOW: MainCell<RefCell<Option<std::rc::Rc<Playing>>>> = MainCell::new(RefCell::new(None));

/// Everything ends at once.
pub fn stop() { QUEUE.borrow_mut().clear(); drop(NOW.take()); }
pub fn playing() -> bool { NOW.borrow().is_some() }
/// Plays it as soon as nothing else does. Colours are numbers of the palette.
fn enqueue(home: &'static Wardrobe, scene: Scene, victim: i32, killer: i32, alone: bool) {
    let of = home.is.of;
    let sound = format!("hats.hk_{}_sound.ogg", scene.key);
    let sound = (alone && of.has(&sound)).then(|| of.track(&sound));
    if let Some(s) = sound { s.warm(); }
    let glow = alone && of.has(&scene.file("glow", 0));
    QUEUE.borrow_mut().push_back(Next { home, scene, victim, killer, glow, sound, until: engine::time() + PATIENCE });
    TICK.wake();
}

every_frame! { TICK @2; when { crate::any() } while { !QUEUE.borrow().is_empty() || playing() } {
    il2::frame::stay();
    let time = engine::time();
    QUEUE.borrow_mut().retain(|n| time <= n.until);
    let blocked = now::meeting_or_exile();
    let playing = NOW.borrow().clone();
    if let Some(p) = playing {
        SCENE.hold(engine::frame_count());
        if blocked || !p.root.alive() || !p.tick() { p.report(); drop(NOW.take()); }
        return;
    }
    // the other mod may be showing one
    if blocked || SCENE.taken(engine::frame_count()) { return; }
    let Some(hud) = now::hud() else { return };
    let Some(n) = QUEUE.borrow_mut().pop_front() else { return };
    let p = std::rc::Rc::new(Playing::new(hud, n));
    *NOW.borrow_mut() = Some(p.clone());
    SCENE.hold(engine::frame_count());
    p.tick();
} }
fn color(of: il2::obj::Arr<Color32>, id: i32, or: Color) -> Color { usize::try_from(id).ok().and_then(|i| of.slice().get(i).copied()).map_or(or, Color::from).alpha(1.0) }

impl Playing {
    fn new(hud: HudManager, n: Next) -> Playing {
        let (scene, layer) = (n.scene, hud.gameObject().layer());
        let root = GameObject::named(n.home.is.root);
        root.set_layer(layer);
        root.transform().SetParent_Transform_Boolean(hud.transform(), false);
        root.transform().set_localPosition(v3(0.0, 0.0, -500.0));
        let part = |name: &str, order: i32, s: Sprite, c: Color| {
            let go = GameObject::named(name);
            go.set_layer(layer);
            go.transform().SetParent_Transform_Boolean(root.transform(), false);
            let r = go.add::<SpriteRenderer>();
            r.set_sprite(s);
            r.set_color(c);
            r.set_sortingOrder(order);
            r
        };
        let dim = part("dim", 0, crate::hud::pixel(), Color::rgb(0.04, 0.024, 0.04));
        dim.transform().set_localScale(v3(400.0, 400.0, 1.0));
        let band = part("band", 1, crate::hud::pixel(), BAND);
        band.transform().set_localScale(v3(400.0, 5.2, 1.0));
        band.transform().set_localRotation(Quaternion::euler_z(6.8));
        let (red, dark) = (Color::rgb(1.0, 0.0, 0.0), Color::rgb(0.5, 0.0, 0.0));
        let figure = Figure::new(n.home.is.of, scene.key, scene.frames, root.transform(), layer, n.victim);
        let layers = LAYERS.iter().enumerate().map(|(i, name)| {
            let who = if name.starts_with('v') { n.victim } else { n.killer };
            let c = if name.ends_with("body") { color(Palette::PlayerColors(), who, red) } else if name.ends_with("shade") { color(Palette::ShadowColors(), who, dark) } else { Color::WHITE };
            Gc::new(part(name, i as i32 + if figure.is_some() && i >= FIRST_FRONT { figure::FRONT } else { 10 }, Sprite::NULL, c))
        }).collect();
        if figure.is_some() { dim.set_sortingOrder(figure::FRONT + 100); }
        let glow = n.glow;
        let film = Film::new(n.home.is.of, scene.frames, LAYERS.len(), move |f, l| {
            let name = LAYERS[l];
            ((scene.killer || !name.starts_with(['u', 'o'])) && (glow || name != "glow")).then(|| scene.file(name, f))
        });
        Playing {
            home: n.home, scene, film, curtain: Cell::new(figure.is_some().then_some(0)), figure, root: Gc::new(root), dim: Gc::new(dim), band: Gc::new(band), layers, sound: Cell::new(n.sound), sounding: Cell::new(None),
            begun: engine::time(), start: Cell::new(None), frame: Cell::new(-1), left_out: Cell::new(0),
        }
    }
    /// False: it is over.
    fn tick(&self) -> bool {
        let time = engine::time();
        let start = match self.start.get() {
            Some(s) => s,
            None => {
                if !self.film.begins() && time - self.begun < FIRST_PICTURE { return true; }
                if self.frame.replace(0) < 0 { stinger(); }
                self.show(0);
                if let Some(n) = self.curtain.get() {
                    if !self.figure.as_ref().is_none_or(Figure::settled) && n < 4 { self.curtain.set(Some(n + 1)); return true; }
                    if self.dim.alive() { self.dim.set_sortingOrder(0); }
                    self.curtain.set(None);
                }
                self.start.set(Some(time));
                time
            }
        };
        self.sound(time - start);
        let frame = ((time - start) * self.scene.fps) as i32;
        if frame >= self.scene.frames { self.show(self.scene.frames - 1); return time - start < self.scene.frames as f32 / self.scene.fps + self.scene.hold; }
        let old = self.frame.replace(frame);
        self.left_out.set(self.left_out.get() + (frame - old - 1).max(0));
        self.show(frame);
        true
    }
    fn show(&self, frame: i32) {
        self.film.show(frame, |l, s| { let r = self.layers[l].get(); if r.alive() { r.transform().set_localScale(v3(s.scale, s.scale, 1.0)); r.set_sprite(s.sprite); } });
        if let Some(f) = &self.figure { f.show(frame); }
        if self.band.alive() { self.band.set_color(BAND.lerp(BAND_HIT, self.scene.flash(frame) * if crate::calm::on() { 0.2 } else { 1.0 })); }
    }
    /// The sound of the scene, from where the picture is when it was not ready in time.
    fn sound(&self, late: f32) {
        let Some(c) = self.sound.get() else { return };
        if c.broken() || !Constants::ShouldPlaySfx() { self.sound.set(None); return; }
        let Some(clip) = c.ready() else { return };
        self.sound.set(None);
        if let Some(s) = c.start(1.0, false) { self.sounding.set(Some(c)); if late > 0.05 && late < clip.length() { s.set_time(late); } }
    }
    fn report(&self) {
        let s = self.film.stats.get();
        self.home.info(format!("scene {}: {} of {} frames, {} pictures, {:.1} ms on the main thread, the slowest frame {:.1} ms", self.scene.key, self.frame.get() + 1 - self.left_out.get(), self.scene.frames, s.pictures, s.ms, s.slowest));
    }
}
impl Drop for Playing {
    fn drop(&mut self) {
        if let Some(c) = self.sounding.get() { c.stop(); }
        if self.root.alive() { UObject::Destroy(*self.root); }
    }
}
/// The sound every kill of the game begins with.
fn stinger() {
    if !Constants::ShouldPlaySfx() { return; }
    let Some(first) = now::hud().and_then(|h| h.KillOverlay().live()).and_then(|o| o.KillAnims().some()?.slice().first()?.live()) else { return };
    let (Some(clip), Some(m)) = (first.Stinger().live(), SoundManager::instance().live()) else { return };
    if let Some(s) = m.PlaySound(clip, false, 1.0, AudioMixerGroup::NULL).live() { s.set_volume(first.StingerVolume()); }
}

// ---------------------------------------------------------------------------------------------- which one

fn color_of(d: NetworkedPlayerInfo) -> i32 { let o = d.DefaultOutfit(); if o.is_null() { 0 } else { o.ColorId() } }
fn mine() -> Option<NetworkedPlayerInfo> { now::me().and_then(now::data) }
fn color_now(d: NetworkedPlayerInfo) -> i32 { let o = d.Object().live().map(|p| p.CurrentOutfit()).filter(|o| !o.is_null()); o.map_or_else(|| color_of(d), |o| o.ColorId()) }
/// The scenes for a kill by him, the key that says whether the host wants them, and whose they are.
fn scenes_of(killer: NetworkedPlayerInfo) -> Option<Found> { found(killer).1 }
/// How good the reason is, for the wardrobe of the other mod.
pub(crate) fn reason(killer: NetworkedPlayerInfo) -> u8 { if killer.alive() { found(killer).0 } else { 0 } }
type Found = (&'static Wardrobe, String, Vec<Scene>);
fn found(killer: NetworkedPlayerInfo) -> (u8, Option<Found>) {
    let all = wear::all();
    for w in &all {
        let Some(c) = (w.is.form)(killer.PlayerId()).and_then(|k| w.costume(k)) else { continue };
        return (3, c.registered.get().then(|| (*w, c.key.to_string(), c.scenes.borrow().clone())).filter(|c| !c.2.is_empty()));
    }
    if wear::camouflaged() { return (0, None); }
    let p = killer.Object().live();
    let drawn = p.and_then(|p| p.cosmetics().live()?.hat().live()?.Hat().some());
    let text = |s: Str| (!s.is_null()).then(|| s.to_string());
    let id = match (drawn, p) { (Some(h), _) => text(h.ProductId()), (None, Some(p)) => p.CurrentOutfit().some().and_then(|o| text(o.HatId())), _ => killer.DefaultOutfit().some().and_then(|o| text(o.HatId())) };
    let c = match p { Some(p) => wear::shown(p), None => id.as_deref().and_then(wear::by_id) };
    if let Some(c) = c.filter(|c| !c.scenes.borrow().is_empty()) { return (2, Some((c.home, c.key.into(), c.scenes.borrow().clone()))); }
    let Some(id) = id else { return (0, None) };
    let hat = all.iter().find_map(|w| w.hat_scenes(true).into_iter().find(|h| h.hat == id).map(|h| (*w, h.scene.key.to_string(), vec![h.scene])));
    (hat.is_some() as u8, hat)
}
fn pick(l: &[Scene]) -> Scene { l[(Random::Range_Int32_Int32(0, l.len() as i32) as usize).min(l.len() - 1)] }

patch! { KILL = KillOverlay::M_ShowKillAnimation, (this: KillOverlay, killer: NetworkedPlayerInfo, victim: NetworkedPlayerInfo); when { wear::any() } prefix @LAST {
    // somebody else has a scene of his own for it
    if il2::hook::skipped() || !killer.alive() || !victim.alive() || killer.PlayerId() == victim.PlayerId() || now::meeting() { return Run; }
    let Some((w, key, scenes)) = scenes_of(killer) else { return Run };
    // the wardrobe of the other mod has more to do with it
    if !wear::all().iter().any(|w| common::season::scene_is_of(w.is.of.is.name, killer)) { return Run; }
    if !(w.is.allowed)("") || !(w.is.allowed)(&key) { return Run; }
    enqueue(w, pick(&scenes), color_of(victim), color_now(killer), false);
    Skip
} }

// ---------------------------------------------------------------------------------------------- asked for by name

impl Wardrobe {
    /// Plays one of the scenes that belong to no costume. False: there is none, or its pictures are not here yet.
    pub fn play_alone(&'static self, key: &str, victim: i32) -> bool {
        let Some((s, _)) = self.is.alone.iter().find(|s| s.0.key == key) else { return false };
        if !self.is.of.has(&s.file("back", 0)) { return false; }
        enqueue(self, *s, victim, victim, true);
        true
    }
    /// "key|name" of every scene there is.
    pub fn scene_list(&self) -> Vec<String> {
        let mut l = Vec::new();
        for c in self.costumes() {
            let (s, name) = (c.scenes.borrow(), self.short(c.name));
            match &s[..] {
                [] => (),
                [one] => l.push(format!("{}|{name}", one.key)),
                more => { l.extend(more.iter().enumerate().map(|(i, s)| format!("{}|{name}: {}", s.key, i + 1))); l.push(format!("{}random|{name}: Random", c.key)); }
            }
        }
        l.extend(self.hat_scenes(false).iter().map(|h| format!("{}|{}", h.scene.key, h.name)));
        l.extend(self.is.alone.iter().map(|(s, name)| format!("{}|{name}", s.key)));
        l
    }
    fn short(&self, name: &str) -> String { name.replace(&format!("{} ", self.is.word), "") }
    /// Plays a scene for this player, whatever runs. The answer is for whoever asked.
    pub fn preview(&'static self, key: &str) -> String {
        let key = key.trim().to_lowercase();
        let coming = |name: &str| if de() { format!("Szene {name}: Bilder noch nicht geladen.") } else { format!("Scene {name}: its pictures are not loaded yet.") };
        let plays = |name: &str| if de() { format!("Kill-Szene {name} wird abgespielt.") } else { format!("Playing kill scene {name}.") };
        let no_hud = say("Kein HUD, erst in eine Lobby oder Runde gehen.", "No HUD yet, join a lobby or a round first.").to_string();
        let color = mine().map_or(0, color_of);
        if let Some((s, name)) = self.is.alone.iter().find(|(s, _)| s.key == key || key.len() >= 4 && s.key.starts_with(&key)) {
            if now::hud().is_none() { return no_hud; }
            stop();
            return if self.play_alone(s.key, color) { plays(name) } else { coming(name) };
        }
        let costume = key.strip_suffix("random");
        let word = costume.unwrap_or(&key);
        let all: Vec<_> = self.costumes().into_iter().filter(|c| !c.scenes.borrow().is_empty()).map(|c| (c.key.to_string(), c.name.to_string(), c.scenes.borrow().clone(), true))
            .chain(self.hat_scenes(false).into_iter().map(|h| (h.scene.key.to_string(), h.name.clone(), vec![h.scene], self.hat_scene_ready(&h)))).collect();
        let Some((_, name, scenes, ready)) = all.into_iter().find(|c| c.0 == word || c.2.iter().any(|s| s.key == word) || word.len() >= 3 && c.0.starts_with(word)) else {
            return format!("{}{}", say("Unbekannt. Möglich: ", "Unknown. There are: "), self.scene_list().iter().map(|s| s.split('|').next().unwrap_or("")).collect::<Vec<_>>().join(", "));
        };
        if !ready { return coming(&name); }
        if now::hud().is_none() { return no_hud; }
        stop();
        let scene = scenes.iter().copied().find(|s| costume.is_none() && s.key == word).unwrap_or_else(|| pick(&scenes));
        // both in one colour could not be told apart
        let victim = if scene.killer { (color + 5) % (Palette::PlayerColors().slice().len() as i32).max(1) } else { color };
        enqueue(self, scene, victim, color, false);
        plays(&name)
    }
}
il2::on_test! {
    // hwscene [key]: plays it; without a key: what plays, or the list
    "hwscene" => |a| {
        if let Some(k) = a.first() { return wear::all().iter().filter(|w| !w.scene_list().is_empty()).map(|w| w.preview(k)).collect::<Vec<_>>().join(" | "); }
        match &*NOW.borrow() {
            Some(p) => format!("{} frame {}/{} left out {} begun {} layers {}", p.scene.key, p.frame.get(), p.scene.frames, p.left_out.get(), p.start.get().is_some(), p.layers.iter().zip(LAYERS).filter(|(r, _)| r.alive() && r.sprite().alive()).map(|l| l.1).collect::<Vec<_>>().join(",")),
            None => format!("nothing, {} waiting; {}", QUEUE.borrow().len(), wear::all().iter().flat_map(|w| w.scene_list()).map(|s| s.split('|').next().unwrap_or("").to_string()).collect::<Vec<_>>().join(" ")),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flashes() {
        let s = Scene::new("a", 46, &[14, 20]);
        assert_eq!((s.flash(14), s.flash(15), s.flash(20)), (1.0, 0.0, 1.0));
        let s = s.flows();
        assert_eq!((s.flash(14), s.flash(12), s.flash(10), s.flash(17)), (1.0, 0.5, 0.0, 0.25));
        assert_eq!(s.file("vbody", 0), "hats.hk_a_vbody_01.png");
        assert_eq!(s.file("back", 119), "hats.hk_a_back_120.png");
    }
}
