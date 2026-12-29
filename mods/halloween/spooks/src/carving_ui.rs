//! The windows of the pumpkins (C# `PumpkinCarvingUI`): carving, voting, the result.
use crate::carving::{self, set_bit, Face, BYTES, GRID};
use crate::carving_art as art;
use crate::shared::*;
use common::ui::{self, TOP_LEFT, TOP_RIGHT};
use hw_base::ports;

const CARVE_SECONDS: f32 = 60.0;
const PUMPKIN: Color = Color::rgb(1.0, 0.55, 0.12);
const GOLD: Color = Color::rgb(1.0, 0.85, 0.3);

#[derive(Clone, Copy, Default)]
struct Tools { erase: bool, big: bool, mirror: bool }
struct State {
    root: Held<GameObject>, grid: Held<RectTransform>, picture: Held<RawImage>, timer: Held<TextMeshProUGUI>, buttons: RefCell<Vec<(&'static str, Gc<GameObject>)>>,
    face: RefCell<Face>, tools: Cell<Tools>, ends: Cell<f32>, last: Cell<Option<(i32, i32)>>, dirty: Cell<bool>,
    vote: Held<GameObject>, built: Cell<(u32, i32)>, result_until: Cell<f32>, frozen: Cell<bool>,
}
static S: MainCell<std::cell::OnceCell<State>> = MainCell::new(std::cell::OnceCell::new());
fn st() -> &'static State {
    S.get_or_init(|| State {
        root: Held::new(GameObject::NULL), grid: Held::new(RectTransform::NULL), picture: Held::new(RawImage::NULL), timer: Held::new(TextMeshProUGUI::NULL), buttons: Default::default(),
        face: RefCell::new([0; BYTES]), tools: Cell::default(), ends: Cell::new(0.0), last: Cell::new(None), dirty: Cell::new(false),
        vote: Held::new(GameObject::NULL), built: Cell::new((0, -1)), result_until: Cell::new(-1.0), frozen: Cell::new(false),
    })
}
pub(crate) fn carve_open() -> bool { st().root.get().alive() }
pub(crate) fn open() -> bool { carve_open() || st().vote.get().alive() }
/// Who carves or votes does not walk off.
fn freeze(on: bool) {
    let s = st();
    let Some(me) = now::me() else { s.frozen.set(false); return };
    if on && !s.frozen.get() {
        if me.moveable() { me.set_moveable(false); s.frozen.set(true); }
    } else if !on && s.frozen.get() {
        me.set_moveable(true);
        s.frozen.set(false);
    }
}
fn image(parent: GameObject, sprite: Sprite, at: Vector2, size: Vector2) {
    let i = ui::image(parent, "Img", sprite, Color::WHITE);
    ui::place(i.gameObject(), TOP_LEFT, at, size);
    i.set_preserveAspect(true);
    i.set_raycastTarget(false);
}
fn raw(parent: GameObject, t: Texture2D, at: Vector2, size: Vector2) -> RawImage {
    let go = ui::child(parent, "Raw");
    ui::place(go, TOP_LEFT, at, size);
    let i = go.add::<RawImage>();
    i.set_texture(t);
    i.set_raycastTarget(false);
    i
}
fn bold(t: TextMeshProUGUI, align: TextAlignmentOptions) { t.set_fontStyle(FontStyles::Bold); t.set_alignment(align); }

pub(crate) fn open_carve() {
    if !ports::carving_on() { return; }
    close_carve();
    close_vote();
    let s = st();
    *s.face.borrow_mut() = now::me().and_then(|m| carving::face_of(m.PlayerId())).unwrap_or([0; BYTES]);
    s.tools.set(Tools::default());
    s.ends.set(engine::real_time() + CARVE_SECONDS);
    freeze(true);
    if let Err(e) = guard(build_carve) {
        SEASON.warn(format!("[Halloween/Lobby] carving window failed: {e}"));
        close_carve();
    }
}
fn build_carve() {
    let s = st();
    const W: f32 = 1340.0;
    const H: f32 = 1010.0;
    const PAD: f32 = 34.0;
    const PIC: f32 = 840.0;
    let root = ui::canvas("PumpkinCarve", 9600, true);
    s.root.set(root);
    ui::backdrop(root, || {});
    let card = ui::center_panel(root, v2(W, H));
    ui::title_at(card, "Pumpkin Carving", 16.0, 34.0, PUMPKIN);
    ui::button_at(card, "X", TOP_RIGHT, v2(-ui::FRAME_W - 12.0, -ui::FRAME_W - 12.0), v2(54.0, 54.0), ui::RED, 36.0, close_carve);
    let k = PIC / art::PUMPKIN_SIZE as f32;
    image(card, art::ui_sprite("pumpkin", art::pumpkin()), v2(PAD, -110.0), v2(PIC, PIC));
    let at = v2(PAD + art::AREA_X * k, -110.0 - art::AREA_Y * k);
    let size = v2(art::AREA_W * k, art::AREA_W * k);
    raw(card, ui::solid().texture(), at, size).set_color(Color::new(0.0, 0.0, 0.0, 0.10));
    let face = raw(card, art::face(&s.face.borrow()), at, size);
    s.picture.set(face);
    s.grid.set(face.rectTransform());
    raw(card, art::grid_lines(), at, size);
    let x = PAD + PIC + 34.0;
    let col = W - x - PAD;
    let half = col / 2.0 - 6.0;
    let mut y = -120.0;
    ui::text(card, say("Restzeit", "Time left"), 20.0, ui::MUTED, v2(x, y), v2(col, 28.0));
    let timer = ui::text(card, "60", 64.0, Color::WHITE, v2(x, y - 26.0), v2(col, 80.0));
    timer.set_fontStyle(FontStyles::Bold);
    s.timer.set(timer);
    y -= 130.0;
    s.buttons.borrow_mut().clear();
    let tool = |key: &'static str, text: &str, x: f32, y: f32, w: f32, click: fn()| {
        let b = ui::button_at(card, text, TOP_LEFT, v2(x, y), v2(w, 52.0), ui::GREY, 20.0, click).0;
        st().buttons.borrow_mut().push((key, b.into()));
    };
    tool("paint", say("Schnitzen", "Carve"), x, y, half, || choose(|t| t.erase = false));
    tool("erase", say("Radieren", "Erase"), x + col / 2.0 + 6.0, y, half, || choose(|t| t.erase = true));
    y -= 66.0;
    tool("small", say("Fein", "Thin"), x, y, half, || choose(|t| t.big = false));
    tool("big", say("Dick", "Thick"), x + col / 2.0 + 6.0, y, half, || choose(|t| t.big = true));
    y -= 66.0;
    tool("mirror", say("Spiegeln", "Mirror"), x, y, col, || choose(|t| t.mirror = !t.mirror));
    y -= 66.0;
    ui::button_at(card, say("Neu anfangen", "Start over"), TOP_LEFT, v2(x, y), v2(col, 52.0), ui::AMBER, 20.0, || { *st().face.borrow_mut() = [0; BYTES]; st().dirty.set(true); });
    y -= 84.0;
    ui::text(card, say("Linke Maustaste: Werkzeug. Rechte Maustaste: radieren. Was du ausschneidest, leuchtet auf deiner Laterne.",
        "Left mouse button: tool. Right mouse button: erase. The carved parts glow on your lantern."), 18.0, ui::MUTED, v2(x, y), v2(col, 120.0));
    ui::button_at(card, say("Fertig", "Done"), TOP_LEFT, v2(x, -H + 44.0 + 70.0), v2(col, 70.0), ui::on_color(), 30.0, submit_open);
    choose(|_| {});
}
fn choose(f: impl FnOnce(&mut Tools)) {
    let s = st();
    let mut t = s.tools.get();
    f(&mut t);
    s.tools.set(t);
    for (key, b) in s.buttons.borrow().iter() {
        let Some(b) = b.get().live() else { continue };
        let on = match *key { "paint" => !t.erase, "erase" => t.erase, "small" => !t.big, "big" => t.big, _ => t.mirror };
        ui::recolor(b, if on { ui::TEAL } else { ui::GREY });
    }
}
/// The face of the window goes to the host, and the window closes.
pub(crate) fn submit_open() {
    if !carve_open() { return; }
    let face = *st().face.borrow();
    carving::submit(face);
    close_carve();
}
pub(crate) fn close_carve() {
    let s = st();
    let Some(root) = s.root.get().live() else { return };
    UObject::Destroy(root);
    s.root.set(GameObject::NULL);
    s.grid.set(RectTransform::NULL);
    s.picture.set(RawImage::NULL);
    s.timer.set(TextMeshProUGUI::NULL);
    s.buttons.borrow_mut().clear();
    s.last.set(None);
    if !s.vote.get().alive() { freeze(false); }
}
fn stamp(col: i32, row: i32, erase: bool) {
    let s = st();
    let t = s.tools.get();
    let r = t.big as i32;
    let mut face = s.face.borrow_mut();
    for dy in -r..=r {
        for dx in -r..=r {
            if dx != 0 && dy != 0 { continue; }
            set_bit(&mut face, col + dx, row + dy, !erase);
            if t.mirror { set_bit(&mut face, GRID as i32 - 1 - (col + dx), row + dy, !erase); }
        }
    }
    s.dirty.set(true);
}
fn stroke(from: (i32, i32), to: (i32, i32), erase: bool) {
    let n = (to.0 - from.0).abs().max((to.1 - from.1).abs());
    for i in 0..=n {
        let k = if n == 0 { 0.0 } else { i as f32 / n as f32 };
        let at = |a: i32, b: i32| (a as f32 + (b - a) as f32 * k).round_ties_even() as i32;
        stamp(at(from.0, to.0), at(from.1, to.1), erase);
    }
}
/// The cell of the grid under the mouse.
fn pointed() -> Option<(i32, i32)> {
    let grid = st().grid.get().live()?;
    let mut local = Vector2::ZERO;
    if !RectTransformUtility::ScreenPointToLocalPointInRectangle(grid, Input::mousePosition().xy(), Camera::NULL, &mut local) { return None; }
    let r = grid.rect();
    let (fx, fy) = ((local.x - r.x) / r.width, (r.y + r.height - local.y) / r.height);
    ((0.0..1.0).contains(&fx) && (0.0..1.0).contains(&fy)).then(|| ((fx * GRID as f32) as i32, (fy * GRID as f32) as i32))
}
fn repaint() {
    let s = st();
    if !s.dirty.replace(false) { return; }
    if let Some(p) = s.picture.get().live() { p.set_texture(art::face(&s.face.borrow())); }
}
fn carve_tick() {
    let s = st();
    let left = s.ends.get() - engine::real_time();
    if let Some(t) = s.timer.get().live() {
        ui::set_text(t, &format!("{}", left.ceil().max(0.0) as i32));
        t.set_color(if left < 10.0 { ui::BAD } else { Color::WHITE });
    }
    if left <= 0.0 { return submit_open(); }
    if Input::GetKeyDown(KeyCode::Escape) { return close_carve(); }
    let (l, r) = (Input::GetMouseButton(0), Input::GetMouseButton(1));
    match (l || r).then(pointed).flatten() {
        Some(at) => {
            let erase = r || s.tools.get().erase;
            match s.last.get() { Some(from) => stroke(from, at, erase), None => stamp(at.0, at.1, erase) }
            s.last.set(Some(at));
        }
        None => s.last.set(None),
    }
    repaint();
}
/// For a picture of the window: a face as somebody would carve it.
pub(crate) fn test_paint() {
    if !carve_open() { return; }
    let f = art::sample(1);
    *st().face.borrow_mut() = f;
    st().dirty.set(true);
    repaint();
}

pub(crate) fn open_vote() {
    if carve_open() { return; }
    build_vote();
}
pub(crate) fn show_result() {
    if carve_open() { return; }
    st().result_until.set(engine::real_time() + 10.0);
    build_vote();
}
pub(crate) fn close_vote() {
    let s = st();
    s.result_until.set(-1.0);
    let Some(v) = s.vote.get().live() else { return };
    UObject::Destroy(v);
    s.vote.set(GameObject::NULL);
    if !carve_open() { freeze(false); }
}
pub(crate) fn close_all() { close_carve(); close_vote(); }
/// A lantern with this face inside a window, `size` wide from the upper left corner.
pub(crate) fn lantern_picture(parent: GameObject, face: &Face, at: Vector2, size: f32, crown: bool) {
    let k = size / art::LANTERN_SIZE as f32;
    image(parent, art::ui_sprite("glow", art::glow()), at, v2(size, size));
    image(parent, art::ui_sprite("lantern", art::lantern()), at, v2(size, size));
    raw(parent, art::face(face), at + v2(art::FACE_X as f32 * k, -art::FACE_Y as f32 * k), v2(art::FACE_W as f32 * k, art::FACE_W as f32 * k));
    if crown { image(parent, art::ui_sprite("crown", art::crown()), at + v2(size * 0.32, size * 0.14), v2(size * 0.36, size * 0.36)); }
}
fn build_vote() {
    if let Err(e) = guard(vote_window) {
        SEASON.warn(format!("[Halloween/Lobby] vote window failed: {e}"));
        close_vote();
    }
}
fn vote_window() {
    let s = st();
    if let Some(v) = s.vote.get().live() { UObject::Destroy(v); }
    let secs = carving::seconds_left();
    s.built.set((carving::version(), secs));
    freeze(true);
    let root = ui::canvas("PumpkinVote", 9600, true);
    s.vote.set(root);
    ui::backdrop(root, close_vote);
    const W: f32 = 1500.0;
    const PAD: f32 = 34.0;
    let faces = carving::faces();
    let phase = carving::phase();
    let rows = ((faces.len().min(15) + 4) / 5).clamp(1, 3);
    let h = if phase == 2 { 760.0 } else { 190.0 + rows as f32 * 246.0 + 30.0 };
    let card = ui::center_panel(root, v2(W, h));
    ui::title_at(card, say("Kürbis-Wahl", "Pumpkin Vote"), 16.0, 34.0, PUMPKIN);
    ui::button_at(card, "X", TOP_RIGHT, v2(-ui::FRAME_W - 12.0, -ui::FRAME_W - 12.0), v2(54.0, 54.0), ui::RED, 36.0, close_vote);
    let me = now::me().map_or(255, |m| m.PlayerId());
    if let Some((_, face, name, votes)) = carving::winner().filter(|_| phase == 2) {
        lantern_picture(card, &face, v2(W / 2.0 - 230.0, -130.0), 460.0, true);
        bold(ui::text(card, &name, 46.0, GOLD, v2(PAD, -610.0), v2(W - 2.0 * PAD, 60.0)), TextAlignmentOptions::Top);
        let line = if de() { format!("gewinnt mit {votes} Stimme(n). Der Kürbis steht in der nächsten Runde am Startpunkt.") }
            else { format!("wins with {votes} vote(s). The pumpkin stands at the spawn point next round.") };
        ui::text(card, &line, 24.0, ui::MUTED, v2(PAD, -680.0), v2(W - 2.0 * PAD, 40.0)).set_alignment(TextAlignmentOptions::Top);
        return;
    }
    let open = phase == 1;
    let line = if !open { say("Keine Abstimmung.", "No vote running.").to_string() }
        else if de() { format!("Wähle den besten Kürbis (nicht deinen eigenen). Noch {secs} s.") }
        else { format!("Pick the best pumpkin (not your own). {secs} s left.") };
    ui::text(card, &line, 24.0, Color::WHITE, v2(PAD, -110.0), v2(W - 2.0 * PAD - 300.0, 36.0)).set_fontStyle(FontStyles::Bold);
    if open && carving::can_edit() {
        ui::button_at(card, say("Jetzt beenden", "End now"), TOP_RIGHT, v2(-PAD, -100.0), v2(260.0, 50.0), ui::AMBER, 20.0, || carving::host_end_vote(false));
    }
    const COLS: usize = 5;
    let (tw, th) = ((W - 2.0 * PAD - (COLS - 1) as f32 * 16.0) / COLS as f32, 230.0);
    for (i, (pid, face, votes)) in faces.iter().take(15).enumerate() {
        let pid = *pid;
        let (mine, chosen) = (pid == me, pid == carving::my_ballot());
        let tile = ui::child(card, "Tile");
        ui::place(tile, TOP_LEFT, v2(PAD + (i % COLS) as f32 * (tw + 16.0), -170.0 - (i / COLS) as f32 * (th + 16.0)), v2(tw, th));
        ui::stretch(ui::rounded(tile, if chosen { ui::FIELD_LIGHT } else { ui::FIELD }, ui::RADIUS_TILE));
        if chosen { ui::stretch(ui::ring(tile, ui::GREEN, ui::RADIUS_TILE, 4)); }
        lantern_picture(tile, face, v2(tw / 2.0 - 75.0, -8.0), 150.0, false);
        bold(ui::text(tile, &carving::name_of(pid), 20.0, Color::WHITE, v2(8.0, -160.0), v2(tw - 16.0, 30.0)), TextAlignmentOptions::Top);
        let under = if mine { say("dein Kürbis", "your pumpkin").to_string() } else if de() { format!("{votes} Stimme(n)") } else { format!("{votes} vote(s)") };
        ui::text(tile, &under, 17.0, ui::MUTED, v2(8.0, -192.0), v2(tw - 16.0, 26.0)).set_alignment(TextAlignmentOptions::Top);
        if open && !mine { ui::hover(tile, ui::RADIUS_TILE, move || carving::cast(pid)); }
    }
}
fn vote_tick() {
    let s = st();
    if Input::GetKeyDown(KeyCode::Escape) { return close_vote(); }
    if s.result_until.get() > 0.0 && engine::real_time() >= s.result_until.get() { return close_vote(); }
    let (version, secs) = s.built.get();
    if version != carving::version() || (carving::phase() == 1 && secs != carving::seconds_left()) { build_vote(); }
}
pub(crate) fn tick() {
    if carve_open() { if let Err(e) = guard(carve_tick) { SEASON.warn(format!("[Halloween/Lobby] carving: {e}")); close_carve(); } }
    if st().vote.get().alive() { vote_tick(); }
}
