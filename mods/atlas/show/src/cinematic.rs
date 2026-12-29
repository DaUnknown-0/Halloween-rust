//! The film of a map before the roles are shown. The host decides at the start of the round and tells everybody (once per evening, every round, off);
//! he skips it for all, the others vote. Whoever has no film sees the plan of the map and the lines for the same time.
use crate::film::{self, Film, Files, Shot};
use crate::{quad, size, text};
use atlas_base::{choice, prelude::*};
use il2::meta::{ClassRef, Method};
use il2::task;
use std::collections::BTreeSet;
use std::rc::Rc;

/// What comes after it: 0 played? (bool), map (text), tenths of a second (u16); 1 skipped; 2 a vote, to the host; 3 votes and how many are needed (u8, u8).
const OP: u8 = 21;
const PLAY: u8 = 0;
const SKIP: u8 = 1;
const VOTE: u8 = 2;
const VOTES: u8 = 3;

type Open = Rc<dyn Fn() -> Option<Files>>;
struct Next { key: String, seconds: f32 }
struct State {
    sources: RefCell<Vec<(&'static str, Open)>>, shown: RefCell<BTreeSet<String>>, next: RefCell<Option<Next>>, ahead: RefCell<Option<(String, Rc<Film>)>>,
    skip: Cell<bool>, voters: RefCell<BTreeSet<u8>>, votes: Cell<(u8, u8)>, voted: Cell<bool>, open: Cell<bool>,
    /// The coroutine of the game that waits until the film is over.
    steps: Held<Obj>, running: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    sources: RefCell::new(Vec::new()), shown: RefCell::new(BTreeSet::new()), next: RefCell::new(None), ahead: RefCell::new(None), skip: Cell::new(false), voters: RefCell::new(BTreeSet::new()), votes: Cell::new((0, 0)), voted: Cell::new(false),
    open: Cell::new(false), steps: Held::new(Obj::NULL), running: Cell::new(false),
});

/// A film for a map, also for one of another mod. `open` is asked whenever it is about to be shown, and says None while the film is not there.
pub fn register(key: &'static str, open: impl Fn() -> Option<Files> + 'static) {
    let mut l = S.sources.borrow_mut();
    l.retain(|s| s.0 != key);
    l.push((key, Rc::new(open)));
}
pub fn start() {
    if atlas_base::lead::here() { for (key, file) in [("train", "train_intro.cine"), ("amberhive", "amberhive_intro.cine")] { register(key, move || film::pack(&maps::STORE.path(file)?)); } }
    rpc::register(OP, receive);
}
fn german() -> bool { common::loc::game_language() == "de" }
/// Opens the film and begins to unpack it. Without a round it goes after a minute.
fn prepare(key: &str) -> Option<Rc<Film>> {
    if let Some((_, f)) = S.ahead.borrow().as_ref().filter(|a| a.0 == key) { return Some(f.clone()); }
    let open = S.sources.borrow().iter().find(|s| s.0 == key).map(|s| s.1.clone())?;
    let f = Film::new(key, &open()?, german())?;
    *S.ahead.borrow_mut() = Some((key.to_string(), f.clone()));
    let mine = Rc::downgrade(&f);
    task::spawn(async move {
        task::wait(60.0).await;
        let old = { let mut a = S.ahead.borrow_mut(); if a.as_ref().is_some_and(|a| Rc::as_ptr(&a.1) == mine.as_ptr()) { a.take() } else { None } };
        drop(old);
    });
    Some(f)
}

// ---------------------------------------------------------------------------------------------- what the host says

fn announced(next: Option<Next>) {
    S.skip.set(false);
    S.voters.borrow_mut().clear();
    S.votes.set((0, 0));
    S.voted.set(false);
    S.open.set(next.is_some());
    let old = if S.ahead.borrow().as_ref().is_some_and(|a| next.as_ref().is_none_or(|n| n.key != a.0)) { S.ahead.take() } else { None };
    drop(old);
    *S.next.borrow_mut() = next;
}
fn wanted(mode: options::Intro, shown: bool) -> bool { match mode { options::Intro::EveryRound => true, options::Intro::OncePerEvening => !shown, options::Intro::Off => false } }
patch! { BEGIN = GameStartManager::M_BeginGame, (this: GameStartManager); prefix { if now::am_host() && now::me().is_some() { if let Err(e) = guard(decide) { warning!("[Atlas/Cinematic] host decision failed: {e}"); } } Run } }
fn mine(key: Option<&str>) -> bool { key.map_or(atlas_base::lead::here(), |k| maps::find(k).is_some_and(|e| e.of.is_none())) }
fn decide() {
    // each copy speaks for its own maps, Atlas for those of the game, too
    if !mine(choice::key()) { return announced(None); }
    let key = choice::key().unwrap_or("");
    let known = S.sources.borrow().iter().any(|s| s.0 == key);
    let play = known && wanted(options::intro(), S.shown.borrow().contains(key));
    let film = if play { prepare(key) } else { None };
    if known { info!("[Atlas/Cinematic] host: intro of '{key}' {} for this round{}", if film.is_some() { "on" } else { "off" }, if play && film.is_none() { ", the film is not here" } else { "" }); }
    let seconds = film.as_ref().map_or(0.0, |f| f.meta.seconds());
    announced(film.is_some().then(|| Next { key: key.into(), seconds }));
    rpc::send(OP, |w| { w.Write_Byte(PLAY); w.Write(film.is_some()); w.Write_String(key); w.Write_UInt16((seconds * 10.0).round() as u16); });
}
fn receive(r: MessageReader, from: PlayerControl) {
    let sub = r.ReadByte();
    if sub == VOTE { return vote(from); }
    if !common::net::is_host(from) { return; }
    match sub {
        PLAY => {
            let (play, key, seconds) = (r.ReadBoolean(), r.ReadString().to_string(), r.ReadUInt16() as f32 / 10.0);
            let play = play && mine(Some(&key));
            announced(play.then(|| Next { key: key.clone(), seconds }));
            if play { if let Err(e) = guard(|| prepare(&key)) { warning!("[Atlas/Cinematic] {e}"); } }
        }
        SKIP => { S.skip.set(true); info!("[Atlas/Cinematic] host skipped the intro"); }
        VOTES => S.votes.set((r.ReadByte(), r.ReadByte())),
        _ => {}
    }
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { announced(None); } }
/// More than half of them.
fn needed(players: usize) -> usize { players / 2 + 1 }
fn vote(from: PlayerControl) {
    if !now::am_host() || !from.alive() || S.skip.get() || !S.open.get() || !S.voters.borrow_mut().insert(from.PlayerId()) { return; }
    let there: Vec<u8> = GameData::Instance().live().map(|g| g.AllPlayers().iter().filter(|d| d.alive() && !d.Disconnected()).map(|d| d.PlayerId()).collect()).unwrap_or_default();
    let (n, need) = (S.voters.borrow().iter().filter(|v| there.contains(v)).count(), needed(there.len()));
    let count = (n.min(255) as u8, need.min(255) as u8);
    S.votes.set(count);
    rpc::send(OP, |w| { w.Write_Byte(VOTES); w.Write_Byte(count.0); w.Write_Byte(count.1); });
    if n >= need { skip(&format!("by {n} of {} players", there.len())); }
}
/// Somebody presses the key: the host decides, the others vote.
fn wish(host: bool) { if host { skip("by the host"); } else { S.voted.set(true); rpc::send(OP, |w| w.Write_Byte(VOTE)); } }
fn skip(who: &str) {
    S.skip.set(true);
    rpc::send(OP, |w| w.Write_Byte(SKIP));
    info!("[Atlas/Cinematic] intro skipped {who}");
}

// ---------------------------------------------------------------------------------------------- in front of the role reveal

// The intro of the game is a coroutine. While the film runs its steps do nothing, afterwards it begins as if nothing had been.
static C_STEPS: ClassRef = ClassRef::nested(&C_IntroCutscene, "<CoBegin>d__35\0");
static M_NEXT: Method = Method::named(&C_STEPS, "MoveNext\0", 0);
patch! { WAIT = &M_NEXT, (this: Obj) -> (more: bool); while { S.running.get() } prefix @FIRST {
    if !this.same(S.steps.get()) { return Run; }
    more = true;
    Skip
} }
patch! { INTRO = IntroCutscene::M_CoBegin, (this: IntroCutscene) -> (steps: Obj); postfix {
    let Some(n) = S.next.take() else { return };
    if steps.is_null() || !place::is(&n.key) { S.open.set(false); return; }
    // everybody remembers it: the host may be another one in the next round
    S.shown.borrow_mut().insert(n.key.clone());
    S.steps.set(steps);
    S.running.set(true);
    task::spawn(run(n.key, n.seconds, Some(Gc::new(this)), true));
} }
struct End;
impl Drop for End { fn drop(&mut self) { S.running.set(false); S.open.set(false); S.steps.set(Obj::NULL); } }
/// Owns no object of the game in between: it ends with the intro, whatever ends that.
async fn run(key: String, seconds: f32, intro: Option<Gc<IntroCutscene>>, with_film: bool) {
    let _end = End;
    if S.skip.get() { return; }
    let film = if with_film { guard(|| prepare(&key)).unwrap_or_else(|e| { warning!("[Atlas/Cinematic] {e}"); None }) } else { None };
    drop(S.ahead.take());
    let there = || intro.as_ref().is_none_or(|i| i.alive());
    let mut stage = match guard(|| Stage::new(&key, seconds, film.clone(), intro.as_ref().map(|i| i.get()))) { Ok(s) => s, Err(e) => return error!("[Atlas/Cinematic] playback failed: {e}") };
    if let Some(f) = &film { let t = engine::real_time(); task::until(|| f.ready() || engine::real_time() - t > 2.0).await; }
    info!("[Atlas/Cinematic] playing '{key}': {} frames, {:.1} s, {}", film.as_ref().map_or(0, |f| f.meta.frames), stage.total, if stage.german { "de" } else { "en" });
    stage.begin();
    while there() {
        match guard(core::panic::AssertUnwindSafe(|| stage.step())) { Ok(true) => {} Ok(false) => return, Err(e) => return error!("[Atlas/Cinematic] playback failed: {e}") }
        task::next_frame().await;
    }
    warning!("[Atlas/Cinematic] role intro ended early, overlay removed");
}

const LAYER: i32 = place::UI;
/// Far away from every map, seen by a camera of its own in front of everything.
const AT: Vector2 = v2(5000.0, 5000.0);
struct Still { plan: Gc<SpriteRenderer>, logo: Gc<SpriteRenderer>, title: Gc<TextMeshPro>, wait: Gc<TextMeshPro>, shown: i32 }
struct Stage {
    film: Option<Rc<Film>>, lines: Vec<film::Line>, german: bool, total: f32, from: f32, camera: Gc<GameObject>, view: Gc<Camera>, root: Gc<GameObject>, hidden: Vec<Gc<Renderer>>, black: Gc<SpriteRenderer>,
    frame: Gc<SpriteRenderer>, texture: Gc<Texture2D>, picture: Gc<Sprite>, still: Option<Still>, sub: Gc<TextMeshPro>, sub_back: Gc<SpriteRenderer>, note: Gc<TextMeshPro>, note_back: Gc<SpriteRenderer>,
    sound: Gc<AudioSource>, line: Option<usize>, told: Option<(u8, u8, bool)>, wide: (f32, f32),
}
impl Stage {
    fn new(key: &str, seconds: f32, film: Option<Rc<Film>>, intro: Option<IntroCutscene>) -> Stage {
        let camera = GameObject::named("Atlas_CinematicCamera");
        camera.transform().set_position(AT.xy0().with_z(-10.0));
        let view = camera.add::<Camera>();
        view.set_orthographic(true);
        view.set_orthographicSize(3.0);
        view.set_nearClipPlane(0.1);
        view.set_farClipPlane(50.0);
        view.set_clearFlags(CameraClearFlags::SolidColor);
        view.set_backgroundColor(Color::BLACK);
        view.set_cullingMask(1 << LAYER);
        view.set_depth(1000.0);
        let root = GameObject::named("Atlas_Cinematic");
        root.set_layer(LAYER);
        root.transform().set_position(AT.xy0());
        let label = |name: &str, align| { let t = text(root, name, LAYER); t.set_alignment(align); t.set_sortingOrder(3); Gc::new(t) };
        let mut s = Stage {
            german: german(), total: film.as_ref().map_or(seconds.max(1.0), |f| f.meta.seconds()), from: 0.0, camera: Gc::new(camera), view: Gc::new(view), root: Gc::new(root), hidden: Vec::new(),
            black: Gc::new(quad(root, "black", LAYER, Color::BLACK, 0)), frame: Gc::default(), texture: Gc::default(), picture: Gc::default(), still: None,
            sub: label("subtitle", TextAlignmentOptions::Center), sub_back: Gc::new(quad(root, "subtitle_bg", LAYER, Color::BLACK.alpha(0.55), 2)), note: label("note", TextAlignmentOptions::BottomRight), note_back: Gc::new(quad(root, "note_bg", LAYER, Color::BLACK.alpha(0.45), 2)),
            sound: Gc::default(), line: None, told: None, wide: (0.0, 0.0), lines: Vec::new(), film,
        };
        // from here on `s` clears up when something fails
        if let Some(i) = intro { for r in i.all_in_children::<Renderer>(true).iter().filter(|r| r.alive() && r.enabled()) { r.set_enabled(false); s.hidden.push(Gc::new(r)); } }
        s.lines = s.film.as_ref().map_or_else(|| film::known(key), |f| f.meta.lines.clone());
        if s.film.is_none() {
            warning!("[Atlas/Cinematic] the film of '{key}' is missing here, still picture for {:.1} s", s.total);
            let picture = |name: &str, p: Sprite, order: i32, c: Color| if p.alive() { let r = quad(root, name, LAYER, c, order); r.set_sprite(p); r } else { SpriteRenderer::NULL };
            let plan = picture("plan", art::overview(&place::map(), 1.0), 1, Color::new(0.62, 0.74, 0.95, 0.38));
            let logo = picture("logo", maps::find(key).and_then(|e| Some(art::button(&e, e.button?, 3.2))).unwrap_or(Sprite::NULL), 2, Color::WHITE);
            let title = if logo.is_null() { let t = label("title", TextAlignmentOptions::Center); t.set_text(format!("<b>{}</b>", place::map().name)); t } else { Gc::default() };
            let wait = label("wait", TextAlignmentOptions::Center);
            wait.set_color(Color::WHITE.alpha(0.75));
            s.still = Some(Still { plan: Gc::new(plan), logo: Gc::new(logo), title, wait, shown: -1 });
        }
        s
    }
    fn begin(&mut self) {
        let m = SoundManager::instance();
        if let Some(c) = self.film.as_ref().and_then(|f| f.sound()).filter(|_| m.alive()) { self.sound = Gc::new(m.PlaySound(c, false, 1.0, AudioMixerGroup::NULL)); }
        self.from = engine::time();
    }
    fn show(&mut self, shot: Shot) {
        let fits = |t: Texture2D, w: usize, h: usize| t.alive() && t.format() == TextureFormat::RGBA32 && (t.width(), t.height()) == (w as i32, h as i32);
        match shot {
            Shot::Dots(p) => {
                if !fits(self.texture.get(), p.w, p.h) { self.canvas(p.w as i32, p.h as i32); }
                let t = self.texture.get();
                if !fits(t, p.w, p.h) || t.GetRawImageDataSize() != p.dots.len() as u64 { return; }
                let to = t.GetWritableImageData(0) as *mut u8;
                if to.is_null() { return; }
                unsafe { core::ptr::copy_nonoverlapping(p.dots.as_ptr(), to, p.dots.len()); }
                t.Apply_Boolean_Boolean(false, false);
                if let Some(f) = &self.film { f.give(p.dots); }
            }
            Shot::Jpg(d) => {
                if !self.texture.alive() { self.canvas(2, 2); }
                let (t, old) = (self.texture.get(), self.picture.rect());
                if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(&d), false) { return; }
                if (old.width, old.height) != (t.width() as f32, t.height() as f32) { self.dress(); }
            }
        }
    }
    fn canvas(&mut self, w: i32, h: i32) {
        let old = core::mem::replace(&mut self.texture, Gc::new(Texture2D::new_Int32_Int32_TextureFormat_Boolean(w, h, TextureFormat::RGBA32, false)));
        if old.alive() { UObject::Destroy(old.get()); }
        self.texture.set_filterMode(FilterMode::Bilinear);
        self.texture.set_wrapMode(TextureWrapMode::Clamp);
        game::keep(self.texture.get());
        self.dress();
    }
    fn dress(&mut self) {
        let t = self.texture.get();
        let s = art::cut(t, art::whole(t), v2(0.5, 0.5), 100.0);
        game::keep(s);
        let old = core::mem::replace(&mut self.picture, Gc::new(s));
        if !self.frame.alive() { self.frame = Gc::new(quad(self.root.get(), "frame", LAYER, Color::WHITE, 1)); }
        self.frame.set_sprite(s);
        if old.alive() { UObject::Destroy(old.get()); }
        self.wide = (0.0, 0.0);
    }
    /// False: it is over.
    fn step(&mut self) -> bool {
        let mut t = engine::time() - self.from;
        // the sound leads, as long as it is not far away
        if self.sound.alive() && self.sound.isPlaying() { let at = self.sound.time(); if (at - t).abs() < 0.5 { t = at; } }
        if let Some(f) = self.film.clone() { if let Some(s) = f.take(((t * f.meta.fps) as usize).min(f.meta.frames - 1)) { self.show(s); } }
        let high = self.view.orthographicSize() * 2.0;
        let wide = high * self.view.aspect();
        let turned = self.wide != (wide, high);
        if turned { self.wide = (wide, high); size(self.black.get(), wide * 1.1, high * 1.1); }
        let (pw, ph) = if self.frame.alive() {
            let (w, h) = (self.texture.width() as f32 / 100.0, self.texture.height() as f32 / 100.0);
            let k = (wide / w).min(high / h);
            if turned { self.frame.transform().set_localScale(v3(k, k, 1.0)); }
            (w * k, h * k)
        } else { (wide, high) };
        if let Some(s) = &mut self.still { s.step(t, self.total, wide, high, self.german, turned); }

        let (host, votes, voted) = (now::am_host(), S.votes.get(), S.voted.get());
        if turned || self.told.replace((votes.0, votes.1, voted)) != Some((votes.0, votes.1, voted)) {
            self.note.set_text(note(host, voted, votes, self.german));
            self.note.rectTransform().set_sizeDelta(v2(pw * 0.5, ph * 0.06));
            self.note.transform().set_localPosition(v3(pw / 2.0 - pw * 0.26, ph / 2.0 - ph * 0.04, -1.0));
            self.note.set_fontSize(ph * 0.26);
            back(self.note_back.get(), self.note.get(), true, pw * 0.5, ph * 0.008);
        }
        let line = film::line_at(&self.lines, self.german, t);
        if turned || line != self.line {
            self.line = line;
            self.sub.set_text(line.map_or(String::new(), |l| self.lines[l].text(self.german)));
            self.sub.rectTransform().set_sizeDelta(v2(pw * 0.86, ph / 6.0));
            self.sub.transform().set_localPosition(v3(0.0, -ph / 2.0 + ph / 12.0, -1.0));
            self.sub.set_fontSize(ph * 0.45);
            back(self.sub_back.get(), self.sub.get(), false, pw * 0.86, ph * 0.012);
        }
        if (host || !voted) && !S.skip.get() && ([KeyCode::Space, KeyCode::Escape, KeyCode::Return].into_iter().any(Input::GetKeyDown) || (Input::GetMouseButtonDown(0) && self.on_note())) {
            wish(host);
        }
        if S.skip.get() || t >= self.total { return false; }
        if t >= self.total - 0.3 && self.frame.alive() { self.frame.set_color(Color::WHITE.alpha(((self.total - t) / 0.3).clamp(0.0, 1.0))); }
        true
    }
    /// The mouse is on the hint, with a finger's width around it.
    fn on_note(&self) -> bool {
        let r = self.note.gameObject().get::<MeshRenderer>();
        if !r.alive() { return false; }
        let (b, m) = (r.bounds(), Input::mousePosition());
        let (a, c) = (self.view.WorldToScreenPoint(b.center - b.extents), self.view.WorldToScreenPoint(b.center + b.extents));
        (a.x.min(c.x) - 20.0..=a.x.max(c.x) + 20.0).contains(&m.x) && (a.y.min(c.y) - 20.0..=a.y.max(c.y) + 20.0).contains(&m.y)
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        for r in self.hidden.iter().filter(|r| r.alive()) { r.set_enabled(true); }
        if self.sound.alive() { self.sound.Stop(); }
        for o in [self.root.get().up(), self.camera.get().up(), self.picture.get().up(), self.texture.get().up()] { let o: UObject = o; if o.alive() { UObject::Destroy(o); } }
    }
}
impl Still {
    fn step(&mut self, t: f32, total: f32, wide: f32, high: f32, german: bool, turned: bool) {
        if let Some(b) = self.plan.get().live().map(|p| p.sprite().bounds().extents * 2.0) {
            let s = (wide * 0.86 / b.x).min(high * 0.62 / b.y) * (1.0 + 0.04 * t / total);
            self.plan.transform().set_localScale(v3(s, s, 1.0));
        }
        if turned {
            if self.plan.alive() { self.plan.transform().set_localPosition(v3(0.0, high * 0.06, 0.0)); }
            if self.logo.alive() {
                let s = (wide * 0.5).min(high * 0.9) / (self.logo.sprite().bounds().extents.x * 2.0);
                self.logo.transform().set_localScale(v3(s, s, 1.0));
                self.logo.transform().set_localPosition(v3(0.0, high * 0.08, -0.5));
            }
            for (l, tall, y, font) in [(&self.title, 0.2, 0.08, 1.1), (&self.wait, 0.08, -0.12, 0.32)] {
                if !l.alive() { continue; }
                l.rectTransform().set_sizeDelta(v2(wide * 0.8, high * tall));
                l.transform().set_localPosition(v3(0.0, high * y, -1.0));
                l.set_fontSize(high * font);
            }
        }
        let left = (total - t).max(0.0).ceil() as i32;
        if core::mem::replace(&mut self.shown, left) != left { self.wait.set_text(if german { format!("Der Vorspann ist hier noch nicht geladen. Es geht weiter in {left} s.") } else { format!("The intro is not downloaded here yet. The round goes on in {left} s.") }); }
    }
}
fn note(host: bool, voted: bool, votes: (u8, u8), german: bool) -> String {
    let says = match (host, voted, german) {
        (true, _, true) => "<b>[Leertaste]</b> Vorspann für alle überspringen",
        (true, _, false) => "<b>[Space]</b> Skip the intro for everyone",
        (_, true, true) => "Für Überspringen gestimmt",
        (_, true, false) => "Voted to skip",
        (_, _, true) => "<b>[Leertaste]</b> Für Überspringen stimmen",
        _ => "<b>[Space]</b> Vote to skip",
    };
    if votes.0 > 0 { format!("{says} ({}/{})", votes.0, votes.1) } else { says.into() }
}
/// A dark plate as large as the words.
fn back(plate: SpriteRenderer, t: TextMeshPro, corner: bool, widest: f32, pad: f32) {
    let words = t.text();
    plate.set_enabled(!words.is_empty());
    if !plate.enabled() { return; }
    let (need, p, area) = (t.GetPreferredValues_String_Single_Single(words, widest, 0.0), t.transform().localPosition(), t.rectTransform().sizeDelta());
    let (w, h) = (need.x.min(widest) + pad * 4.0, need.y + pad * 2.0);
    let (x, y) = if corner { (p.x + area.x / 2.0 - w / 2.0 + pad * 2.0, p.y - area.y / 2.0 + h / 2.0 - pad) } else { (p.x, p.y) };
    plate.transform().set_localPosition(v3(x, y, p.z + 0.5));
    size(plate, w, h);
}

il2::on_test! {
    // cine <map> [nofilm] [seconds]: shows it now, without an intro behind it. cine skip | state | vote <player>
    "cine" => |a| {
        match a.first().copied().unwrap_or("state") {
            "state" => {}
            "skip" => skip("by the test"),
            "wish" => wish(now::am_host()),
            "vote" => { let id = a.get(1).and_then(|n| n.parse().ok()).unwrap_or(0u8); if let Some(p) = now::players().into_iter().find(|p| p.PlayerId() == id) { S.open.set(true); vote(p); } }
            key => { announced(None); S.running.set(true); S.open.set(true); task::spawn(run(key.into(), a.last().and_then(|n| n.parse().ok()).unwrap_or(9.0), None, !a.contains(&"nofilm"))); }
        }
        format!("running {} skip {} votes {:?} open {} next {:?} ahead {:?} shown {:?} mode {}", S.running.get(), S.skip.get(), S.votes.get(), S.open.get(), S.next.borrow().as_ref().map(|n| (n.key.clone(), n.seconds)), S.ahead.borrow().as_ref().map(|a| (a.0.clone(), a.1.ready())), S.shown.borrow(), match options::intro() { options::Intro::Off => "off", options::Intro::EveryRound => "every round", options::Intro::OncePerEvening => "once" })
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_decides() {
        use options::Intro::*;
        assert_eq!([(EveryRound, true), (OncePerEvening, false), (OncePerEvening, true), (Off, false)].map(|(m, s)| wanted(m, s)), [true, true, false, false]);
        assert_eq!([1, 2, 3, 10, 15].map(needed), [1, 2, 2, 6, 8]);
        assert_eq!(note(false, true, (2, 5), false), "Voted to skip (2/5)");
        assert_eq!(note(true, false, (0, 0), true), "<b>[Leertaste]</b> Vorspann für alle überspringen");
    }
}
