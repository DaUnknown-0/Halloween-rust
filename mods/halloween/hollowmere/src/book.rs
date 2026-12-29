//! The two spell books of the summoning (C# HollowmereWorld.Summon): where one may read them, how many may, what they show, and the
//! secret task of who has read.
use crate::ritual::painted;
use crate::rules::{self, Being};
use crate::summon::NAMES;
use crate::world::{alive_player, impostor};
use crate::{net, options, sound};
use atlas_base::art;
use atlas_base::prelude::*;
use atlas_base::uses::{self, Spot};
use hw_base::SEASON;
use common::ui;

const REACH: f32 = 1.0;
const MAIN: Vector2 = v2(5.5 - 17.0, 14.0 - 17.25);
/// The second book, only in the hard mode.
const HIDDEN: Vector2 = v2(32.3 - 17.0, 14.0 - 19.15);
const SUB_READ: u8 = 37;
const SUB_RESULT: u8 = 38;
/// The pages stay blank.
const BLANK: u8 = 255;

struct Page { title: &'static str, pics: Vec<Being>, line: String, note: String }
struct Open {
    root: Gc<GameObject>, pages: Vec<Page>, page: Cell<usize>, impostor: bool, circle: Option<usize>,
    title: Gc<TextMeshProUGUI>, line: Gc<TextMeshProUGUI>, note: Gc<TextMeshProUGUI>, nav: Gc<TextMeshProUGUI>,
    prev: Gc<GameObject>, next: Gc<GameObject>,
    pics: Vec<(Gc<Image>, Gc<TextMeshProUGUI>)>, numbers: Vec<Gc<TextMeshProUGUI>>,
}
struct State { readers: RefCell<Vec<u8>>, open: RefCell<Option<std::rc::Rc<Open>>>, spots: RefCell<Vec<Spot>>, task: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { readers: RefCell::new(Vec::new()), open: RefCell::new(None), spots: RefCell::new(Vec::new()), task: Cell::new(false) });

pub fn has_read(id: u8) -> bool { S.readers.borrow().contains(&id) }
fn is_open() -> bool { S.open.borrow().as_ref().is_some_and(|o| o.root.alive()) }

pub fn build() {
    gone();
    let spots = [MAIN, HIDDEN].iter().enumerate().map(|(i, &at)| {
        let s = uses::spot(at, REACH, "READ", "task_villa_btn_secret.png", move || request(i as u8));
        s.on(false);
        s
    }).collect();
    *S.spots.borrow_mut() = spots;
}
pub fn gone() {
    close();
    for s in S.spots.take() { s.remove(); }
    S.readers.borrow_mut().clear();
    S.task.set(false);
}
pub fn tick() {
    let open = S.open.borrow().clone().filter(|o| o.root.alive());
    let mode = options::SUMMONING.sel();
    for (i, s) in S.spots.borrow().iter().enumerate() { s.on(open.is_none() && mode != 2 && (i == 0 || mode == 1)); }
    secret_task();
    let Some(o) = open else { return };
    let me = now::me();
    let dead = !me.is_some_and(alive_player);
    if Input::GetKeyDown(KeyCode::Escape) || dead || me.is_some_and(impostor) != o.impostor { return close(); }
    if Input::GetKeyDown(KeyCode::RightArrow) || Input::GetKeyDown(KeyCode::D) { flip(1); }
    if Input::GetKeyDown(KeyCode::LeftArrow) || Input::GetKeyDown(KeyCode::A) { flip(-1); }
}

// ---------------------------------------------------------------------------------------------- who may read

fn request(book: u8) {
    let Some(me) = now::me() else { return };
    if now::am_host() { return host_read(me.PlayerId(), book); }
    net::tell(SUB_READ, |w| w.Write_Byte(book));
}
/// Host: at most half of the players may read it.
fn host_read(id: u8, book: u8) {
    let players = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).count();
    let ok = has_read(id) || S.readers.borrow().len() < (players / 2).max(1);
    if ok && !has_read(id) { S.readers.borrow_mut().push(id); }
    net::tell(SUB_RESULT, |w| { w.Write_Byte(id); w.Write_Byte(ok as u8); w.Write_Byte(book); });
    result(id, ok, book);
}
fn result(id: u8, ok: bool, book: u8) {
    if ok && !has_read(id) { S.readers.borrow_mut().push(id); }
    if now::me().is_some_and(|m| m.PlayerId() == id) { open(if ok { book } else { BLANK }); }
}
fn read_told(_: u8, m: MessageReader, from: PlayerControl) {
    let book = m.ReadByte();
    if !now::am_host() || !alive_player(from) || S.spots.borrow().is_empty() { return; }
    let spot = if book == 0 { MAIN } else { HIDDEN };
    if (from.GetTruePosition() - spot).magnitude() > REACH + 0.8 { return; }
    host_read(from.PlayerId(), book);
}
fn result_told(_: u8, m: MessageReader, from: PlayerControl) {
    let (id, ok, book) = (m.ReadByte(), m.ReadByte() != 0, m.ReadByte());
    if S.spots.borrow().is_empty() || !net::require_host(from, "Hollowmere.Read") { return; }
    result(id, ok, book);
}
pub fn start() {
    net::on(SUB_READ, read_told);
    net::on(SUB_RESULT, result_told);
}

fn secret_task() {
    let Some(me) = now::me().filter(|m| !S.task.get() && has_read(m.PlayerId())) else { return };
    let list = me.myTasks();
    if list.is_null() { return; }
    S.task.set(true);
    let task = GameObject::named("HollowmereSecretTask").add::<ImportantTextTask>();
    task.transform().SetParent_Transform_Boolean(me.transform(), false);
    task.set_Text(Str::new("<color=#d4a017>Secret: light the five candles of the pentagram (Seance Parlour) in the right order</color>"));
    list.insert(0, task.up());
}

// ---------------------------------------------------------------------------------------------- what stands in them

fn pages(book: u8, traitor: bool) -> (Vec<Page>, Option<usize>) {
    let mut l = Vec::new();
    let mut add = |title: &'static str, pics: &[Being], line: String, note: &str| l.push(Page { title, pics: pics.to_vec(), line, note: note.into() });
    let kills = options::UNREAD_SUMMON.sel() == 0;
    let warning = if kills { "It will tear them apart." } else { "It appears without harming them." };
    let circle = (book != BLANK).then_some(0);
    if book != BLANK {
        add("The Candle Circle", &[], "Top = 1, then clockwise".into(), "Five candles stand on the pentagram in the Seance Parlour. Count from the top candle clockwise. Only the right order calls a guardian; any other wakes a demon.");
    }
    if book == BLANK {
        add("The pages are blank", &[], String::new(), "The ink fades before your eyes. Too many have read this book already.");
    } else if options::SUMMONING.sel() == 0 {
        add("The Guardians", &[Being::Tyrael, Being::Castiel, Being::Bobby], "4 - 1 - 3 - 5 - 2".into(), "Light the candles in this order and one of them will answer.");
        add("The Demons", &[Being::Diablo, Being::Baal, Being::Mephisto], "any other order".into(), "Diablo and Baal burn whoever comes close, Mephisto poisons them.");
        add("Cthulhu", &[Being::Cthulhu], "An uncertain call".into(), "A failed ritual can also call Cthulhu. His stormfire flashes like lightning and leaves its victims charred.");
        add("The Restless Ghost", &[Being::Ghost], "Read before you call".into(), &format!("Whoever lights the last candle without having read this book calls a restless ghost. {warning}"));
    } else {
        let list: &[Being] = if book == 0 { &[Being::Diablo, Being::Baal, Being::Mephisto, Being::Cthulhu, Being::Tyrael] } else { &[Being::Castiel, Being::Bobby] };
        for &b in list {
            let note = match b {
                Being::Diablo => "Lord of Terror. Burns whoever comes too close and armours the traitors.",
                Being::Baal => "Lord of Destruction. Burns whoever comes too close and armours the traitors.",
                Being::Mephisto => "Lord of Hatred. Poisons whoever comes too close and armours the traitors.",
                Being::Tyrael => "The Archangel of Justice. Armours the innocent until the next meeting.",
                Being::Castiel => "An angel of the Lord. His grace shields the innocent from the next vote.",
                Being::Bobby => "An old hunter's ghost. He keeps the stone angels asleep until the next meeting.",
                Being::Cthulhu => "An ancient horror. Stormfire strikes like lightning, chars nearby victims, and armours the traitors.",
                _ => "",
            };
            add(NAMES[b as usize], &[b], code_line(rules::code(b)), note);
        }
        add("The Restless Ghost", &[Being::Ghost], "Any other order wakes a demon".into(), &format!("Whoever lights the last candle without having read a book calls a restless ghost. {warning}"));
    }
    if rules::show_pact_page(traitor, book != BLANK) {
        let tail = if kills { "The restless ghost ignores this ward." } else { "An unread summoning calls a harmless ghost." };
        add("The Shadow Pact", &[], code_line(Some(rules::PACT_CODE)), &format!("Traitors only. Once per game: absorb one demonic attack before the next meeting. No killer is summoned. Reading is still required. {tail}"));
    }
    (l, circle)
}
fn code_line(c: Option<[u8; 5]>) -> String { c.map_or_else(String::new, |c| c.map(|n| n.to_string()).join(" - ")) }

// ---------------------------------------------------------------------------------------------- the window

const INK: Color = Color::rgb(80.0 / 255.0, 34.0 / 255.0, 22.0 / 255.0);
const RED_INK: Color = Color::rgb(140.0 / 255.0, 18.0 / 255.0, 18.0 / 255.0);
const BROWN: Color = Color::rgb(60.0 / 255.0, 45.0 / 255.0, 35.0 / 255.0);

fn paper() -> Sprite {
    const W: i32 = 900;
    const H: i32 = 520;
    SEASON.made("book_paper", || {
        // value noise in place of Mathf.PerlinNoise
        let noise = |x: f32, y: f32| {
            let value = |i: i32, j: i32| ((i.wrapping_mul(374_761_393).wrapping_add(j.wrapping_mul(668_265_263)) as u32).wrapping_mul(2_654_435_761) >> 8 & 0xFFFF) as f32 / 65535.0;
            let (i, j, f, g) = (x.floor() as i32, y.floor() as i32, x.fract(), y.fract());
            let (f, g) = (f * f * (3.0 - 2.0 * f), g * g * (3.0 - 2.0 * g));
            let low = value(i, j) + (value(i + 1, j) - value(i, j)) * f;
            let high = value(i, j + 1) + (value(i + 1, j + 1) - value(i, j + 1)) * f;
            low + (high - low) * g
        };
        let t = ui::paint_colors(W, H, |x, y| {
            let (x, y) = ((x - 0.5), (y - 0.5));
            let shade = (((x - W as f32 / 2.0).abs() / 60.0).clamp(0.0, 1.0)) * 0.25 + 0.75;
            let edge = x.min((W - 1) as f32 - x).min(y.min((H - 1) as f32 - y));
            let age = (1.0 - edge / 40.0).clamp(0.0, 1.0) * 0.25;
            let n = noise(x * 0.02, y * 0.02);
            Color::rgb((236.0 - 30.0 * n) * shade * (1.0 - age) / 255.0, (222.0 - 34.0 * n) * shade * (1.0 - age * 1.2) / 255.0, (180.0 - 40.0 * n) * shade * (1.0 - age * 1.5) / 255.0)
        });
        Some(art::cut(t, art::whole(t), v2(0.5, 0.5), 100.0))
    })
}
fn candle_picture() -> Sprite {
    let file = "hw2026.villa_extra.book_candles.png";
    if let Some(s) = SEASON.sprite_ppu(file, 100.0, v2(0.5, 0.5)).live() { return s; }
    const S_: i32 = 520;
    let c = v2(S_ as f32 / 2.0, S_ as f32 / 2.0);
    let tips: [Vector2; 5] = core::array::from_fn(|k| { let a = (90.0 - 72.0 * k as f32).to_radians(); c + v2(a.cos(), a.sin()) * 178.0 });
    painted("book_circle", S_, S_, v2(0.5, 0.5), 160.0, move |x, y| {
        let p = v2(x as f32, y as f32);
        let blood = Color::rgb(128.0 / 255.0, 20.0 / 255.0, 18.0 / 255.0);
        for t in tips {
            let d = p - t;
            if d.x.abs() <= 11.0 && (-26.0..=6.0).contains(&d.y) { return Color::rgb(236.0 / 255.0, 226.0 / 255.0, 196.0 / 255.0); }
            if d.x.abs() <= 1.5 && d.y > 6.0 && d.y <= 11.0 { return Color::rgb(40.0 / 255.0, 30.0 / 255.0, 25.0 / 255.0); }
            let (fx, fy) = (d.x / 7.0, (d.y - 20.0) / 11.0);
            if fx * fx + fy * fy <= 1.0 { return if fy > 0.2 { Color::rgb(1.0, 214.0 / 255.0, 90.0 / 255.0) } else { Color::rgb(1.0, 150.0 / 255.0, 40.0 / 255.0) }; }
        }
        let r = (p - c).magnitude();
        if (r - 205.0).abs() <= 4.0 || (r - 190.0).abs() <= 2.0 { return blood; }
        for k in 0..5 {
            let (a, b) = (tips[k], tips[(k + 2) % 5]);
            let ab = b - a;
            let u = (((p - a).x * ab.x + (p - a).y * ab.y) / ab.sqr_magnitude()).clamp(0.0, 1.0);
            if (p - (a + ab * u)).magnitude() <= 3.5 { return blood; }
        }
        Color::new(0.0, 0.0, 0.0, 0.0)
    })
}

fn open(book: u8) {
    close();
    if now::hud().is_none() { return; }
    let traitor = now::me().is_some_and(impostor);
    let (pages, circle) = pages(book, traitor);
    let root = ui::canvas("HollowmereBook", 9400, true);
    ui::backdrop(root, close);
    let panel = ui::center_panel(root, v2(1500.0, 860.0));
    let sheet = ui::image(panel, "Paper", paper(), Color::WHITE);
    sheet.set_raycastTarget(false);
    let sheet = sheet.gameObject();
    ui::offsets(sheet, v2(ui::FRAME_W + 14.0, ui::FRAME_W + 90.0), v2(-ui::FRAME_W - 14.0, -ui::FRAME_W - 14.0));
    let label = |parent, size, colour, a, pos, extent| ui::label(parent, "", size, colour, a, pos, extent, TextAlignmentOptions::Center);
    let title = label(sheet, 54.0, INK, [v2(0.0, 1.0), v2(0.5, 1.0), v2(0.5, 1.0)], v2(0.0, -30.0), v2(-60.0, 80.0));
    ui::heading(title);
    let pics: Vec<(Gc<Image>, Gc<TextMeshProUGUI>)> = (0..3).map(|i| {
        let img = ui::image(sheet, &format!("Pic{i}"), Sprite::NULL, Color::WHITE);
        ui::rect(img.gameObject(), [v2(0.25, 0.45), v2(0.25, 0.45), v2(0.5, 0.5)]);
        img.set_preserveAspect(true);
        img.set_raycastTarget(false);
        let name = label(img.gameObject(), 30.0, INK, [v2(0.0, 0.0), v2(1.0, 0.0), v2(0.5, 1.0)], v2(0.0, -4.0), v2(40.0, 44.0));
        ui::heading(name);
        (Gc::new(img), Gc::new(name))
    }).collect();
    let line = label(sheet, 64.0, RED_INK, [v2(0.5, 0.5), v2(1.0, 0.5), v2(0.5, 0.5)], v2(0.0, 110.0), v2(-80.0, 120.0));
    ui::heading(line);
    let note = label(sheet, 34.0, BROWN, [v2(0.5, 0.5), v2(1.0, 0.5), v2(0.5, 0.5)], v2(0.0, -90.0), v2(-110.0, 260.0));
    let by = ui::FRAME_W + 18.0;
    let prev = ui::button(panel, "<", v2(-170.0, by), v2(110.0, 56.0), ui::GREY, || flip(-1));
    let next = ui::button(panel, ">", v2(170.0, by), v2(110.0, 56.0), ui::GREY, || flip(1));
    let nav = label(panel, 30.0, ui::MUTED, ui::BOTTOM, v2(0.0, by + 8.0), v2(200.0, 44.0));
    ui::close_button(panel, close);
    let numbers = (1..=5).map(|n| {
        let t = label(pics[0].0.gameObject(), 46.0, RED_INK, ui::CENTER, Vector2::ZERO, v2(60.0, 60.0));
        ui::set_text(t, &n.to_string());
        ui::heading(t);
        Gc::new(t)
    }).collect();
    let o = Open { root: Gc::new(root), pages, page: Cell::new(0), impostor: traitor, circle, title: Gc::new(title), line: Gc::new(line), note: Gc::new(note), nav: Gc::new(nav), prev: Gc::new(prev), next: Gc::new(next), pics, numbers };
    show_page(&o);
    *S.open.borrow_mut() = Some(std::rc::Rc::new(o));
    if let Some(me) = now::me() { me.set_moveable(false); }
    sound::WHOOSH.play(0.35);
}
fn show_page(o: &Open) {
    let i = o.page.get();
    let Some(p) = o.pages.get(i) else { return };
    ui::set_text(o.title.get(), p.title);
    ui::set_text(o.line.get(), &p.line);
    ui::set_text(o.note.get(), &p.note);
    ui::set_text(o.nav.get(), &if o.pages.len() > 1 { format!("{} / {}", i + 1, o.pages.len()) } else { String::new() });
    o.prev.SetActive(i > 0);
    o.next.SetActive(i + 1 < o.pages.len());
    let circle = o.circle == Some(i);
    for n in &o.numbers { n.gameObject().SetActive(circle); }
    let count = p.pics.len();
    for (k, (img, name)) in o.pics.iter().enumerate() {
        if k == 0 && circle {
            img.set_enabled(true);
            img.set_sprite(candle_picture());
            ui::set_text(name.get(), "");
            const SIZE: f32 = 500.0;
            img.rectTransform().set_sizeDelta(v2(SIZE, SIZE));
            img.rectTransform().set_anchoredPosition(v2(0.0, 10.0));
            for (n, t) in o.numbers.iter().enumerate() {
                let a = (90.0 - 72.0 * n as f32).to_radians();
                t.rectTransform().set_anchoredPosition(v2(a.cos(), a.sin()) * (SIZE * 0.5 * 1.14));
            }
            continue;
        }
        let Some(&b) = p.pics.get(k) else { img.set_enabled(false); ui::set_text(name.get(), ""); continue };
        img.set_enabled(true);
        img.set_sprite(crate::summon::being_sprite(b));
        ui::set_text(name.get(), NAMES[b as usize]);
        let (w, h) = if count == 1 { (500.0, 520.0) } else { (220.0, 380.0) };
        img.rectTransform().set_sizeDelta(v2(w, h));
        img.rectTransform().set_anchoredPosition(if count == 1 { v2(0.0, -10.0) } else { v2((k as f32 - 1.0) * 225.0, 0.0) });
    }
}
pub fn flip(by: i32) {
    let Some(o) = S.open.borrow().clone().filter(|o| o.root.alive()) else { return };
    let n = (o.page.get() as i32 + by).clamp(0, o.pages.len() as i32 - 1) as usize;
    if n == o.page.get() { return; }
    o.page.set(n);
    show_page(&o);
    sound::CLICK.play(0.4);
}
pub fn close() {
    let Some(o) = S.open.borrow_mut().take() else { return };
    if !o.root.alive() { return; }
    UObject::Destroy(o.root.get());
    if let Some(me) = now::me() { me.set_moveable(true); }
}

#[cfg(debug_assertions)]
pub fn test_read(book: u8) -> String {
    request(book);
    format!("readers {:?} open {}", S.readers.borrow(), is_open())
}
