//! Unknown's Halloween: Trick or Treat. The box itself (effects, cabinets, the bag, the menu) is `season::treats`; here is what only the
//! candies have: names, pictures, switches and the places of Hollowmere Manor.
use game::*;
use hw_base::ports;
use il2::prelude::*;
use season::canvas::Canvas;
use season::treats::{self, Cabinets, Files, Flavor, Sweet, Treats};
use season::Season;

il2::cfg! {
    ENABLED: bool = ("@treats|Trick or Treat", "Enabled", false, "Candies on the map (host setting, sent to everyone).");
    COUNT: i32 = ("@treats|Trick or Treat", "Candies Per Meeting", 6, "How many candies the host scatters at the start and after every meeting (1-20).");
    MEETINGS: i32 = ("@treats|Trick or Treat", "Round Effects Last Meetings", 1, "Whole-round effects end with this meeting after eating (1-3).");
    RANGE: i32 = ("@treats|Trick or Treat", "Pickup Range", 1, "0 short, 1 normal, 2 long.");
    POISON: bool = ("@treats|Trick or Treat", "Deadly Candy", true, "One Midnight Bonbon per spawn: whoever eats it dies.");
    BAG: bool = ("@treats|Trick or Treat", "Candy Bag", true, "Players carry up to two candies and eat them later.");
    TRICK: bool = ("@treats|Trick or Treat", "Trick Candy", true, "Impostors lay one Trick Candy between two meetings: it always hinders.");
    SHOCK: bool = ("@treats|Trick or Treat", "Sugar Shock", true, "The third candy between two meetings brings a Sugar Crash on top.");
    KINDS_OFF: String = ("@treats|Trick or Treat", "Disabled Candies", "", "Candy kinds that do not show up, comma separated.");
    EFFECTS_OFF: String = ("@treats|Trick or Treat", "Disabled Effects", "", "Effects that are not in the pot, comma separated.");
}
static FILES: Files = Files { enabled: &ENABLED, count: &COUNT, meetings: &MEETINGS, range: &RANGE, poison: &POISON, bag: &BAG, trick: &TRICK, shock: &SHOCK, kinds_off: &KINDS_OFF, effects_off: &EFFECTS_OFF };

const NAMES: [&str; 13] = ["Pumpkin Caramel", "Spider Lolly", "Bat Gummy", "Eyeball Gum", "Tombstone Truffle", "Witch Licorice", "Ghost Floss", "Moon Drop", "Bone Biscuit", "Sour Worm", "Candy Apple", "Zombie Tooth", "Midnight Bonbon"];

pub struct Candies;
pub static BOX: Treats = Treats::new(&Candies);

impl Flavor for Candies {
    fn season(&self) -> &'static Season { &hw_base::SEASON }
    fn sweet(&self) -> Sweet { Sweet::Candy }
    fn module(&self) -> &'static season::net::Module { &hw_base::TREATS }
    fn base(&self) -> u8 { 0 }
    fn files(&self) -> &'static Files { &FILES }
    fn kind_names(&self) -> &'static [&'static str; 13] { &NAMES }
    fn color(&self) -> Color { Color::new(1.0, 0.55, 0.12, 1.0) }
    fn tag(&self) -> &'static str { "[Halloween/Treats]" }
    // in the Zombie Outbreak the zombies kill too
    fn may_kill(&self, p: PlayerControl) -> bool { ports::outbreak_runs() || season::kill_gate::may_kill(p) }
    fn count_factor(&self) -> f32 { ports::candy_factor() }
    fn eaten(&self, player: u8, deadly: bool) { hw_base::titles::candy_eaten(player, deadly) }
    fn art(&self) -> &'static str { "treats.candy_" }
    fn draw(&self, kind: u8, c: &mut Canvas) { draw(kind, c) }
    fn draw_trick(&self, c: &mut Canvas) { draw_lolly(c) }
    fn word(&self, _de: bool) -> &'static str { "Candy" }
    fn bag_word(&self, de: bool) -> &'static str { if de { "der Tüte" } else { "the bag" } }
    fn bag_texts(&self, de: bool) -> (&'static str, &'static str) {
        if de { ("Süßigkeiten-Tüte", "Klick auf eine Süßigkeit, um sie zu essen.") } else { ("Candy Bag", "Click a candy to eat it.") }
    }
    fn cabinets(&self) -> Option<&'static dyn Cabinets> { Some(&Manor) }
    // a use spot of an Unknown's Atlas map owns the button
    fn use_taken(&self) -> bool { common::atlas::owns_button() }
}

struct Manor;
const STYLES: [&str; 6] = ["museum", "wald", "park", "train", "villa", "graveyard"];
impl Cabinets for Manor {
    fn style(&self) -> Option<&'static str> {
        let key = common::maps::atlas()?.to_lowercase();
        STYLES.into_iter().find(|s| *s == key)
    }
    /// The secret passages of Hollowmere: the tapestry, the bookcase, the dumbwaiter, and in the large house the tunnel.
    fn keep_free(&self) -> Vec<Vector2> {
        if self.style() != Some("villa") { return Vec::new(); }
        let mut l = vec![v2(4.0, 6.9), v2(4.0, 4.55), v2(-7.0, -2.5), v2(-5.2, -2.5), v2(-10.7, 8.5), v2(9.3, 7.2)];
        let root = GameObject::Find("Atlas_Props");
        if root.alive() && root.all_in_children::<Transform>(false).iter().any(|t| t.alive() && t.name().to_string().to_lowercase().starts_with("prop_tunneleingang")) {
            l.extend([v2(27.8, -20.2), v2(-15.6, -8.7)]);
        }
        l
    }
}

/// The drawn pictures, for as long as the package is not there (C# TreatFx.Draw).
fn draw(kind: u8, c: &mut Canvas) {
    let col = |r: f32, g: f32, b: f32| Color::new(r, g, b, 1.0);
    let cola = |r: f32, g: f32, b: f32, a: f32| Color::new(r, g, b, a);
    let white = cola(1.0, 1.0, 1.0, 0.6);
    match kind {
        0 => {
            let (o, d) = (col(1.0, 0.55, 0.1), col(0.82, 0.36, 0.04));
            c.ellipse(32.0, 27.0, 22.0, 18.0, o);
            c.ring(32.0, 27.0, 12.0, 17.5, 1.6, d);
            c.line(32.0, 10.0, 32.0, 44.0, 1.8, d);
            c.rect(29.5, 43.0, 34.5, 53.0, col(0.3, 0.55, 0.15));
            c.ellipse(39.0, 50.0, 6.0, 2.6, col(0.38, 0.66, 0.2));
            c.ellipse(21.0, 33.0, 3.5, 5.0, white);
        }
        1 => {
            c.line(32.0, 3.0, 32.0, 28.0, 3.0, col(0.96, 0.93, 0.86));
            c.disc(32.0, 40.0, 18.0, col(0.6, 0.25, 0.85));
            c.ring(32.0, 40.0, 11.0, 11.0, 2.2, col(0.82, 0.55, 1.0));
            let b = col(0.06, 0.03, 0.08);
            for s in [-1.0f32, 1.0] {
                for i in 0..4 {
                    let ly = 44.0 - i as f32 * 3.2;
                    c.line(32.0, 41.0, 32.0 + s * 8.0, ly + 3.0, 1.3, b);
                    c.line(32.0 + s * 8.0, ly + 3.0, 32.0 + s * 12.0, ly - 2.0, 1.3, b);
                }
            }
            c.disc(32.0, 39.0, 4.6, b);
            c.disc(32.0, 45.0, 3.2, b);
            c.disc(31.0, 46.0, 0.9, col(1.0, 0.2, 0.2));
            c.disc(33.2, 46.0, 0.9, col(1.0, 0.2, 0.2));
        }
        2 => {
            let g = col(0.42, 0.18, 0.6);
            c.tri(32.0, 38.0, 4.0, 46.0, 14.0, 22.0, g);
            c.tri(32.0, 38.0, 60.0, 46.0, 50.0, 22.0, g);
            c.disc(12.0, 27.0, 5.0, g);
            c.disc(52.0, 27.0, 5.0, g);
            c.erase(19.0, 24.0, 4.5);
            c.erase(45.0, 24.0, 4.5);
            c.ellipse(32.0, 31.0, 7.5, 11.0, col(0.5, 0.22, 0.7));
            c.tri(27.0, 39.0, 25.0, 48.0, 31.0, 41.0, g);
            c.tri(37.0, 39.0, 39.0, 48.0, 33.0, 41.0, g);
            c.disc(29.3, 35.0, 1.8, col(1.0, 0.85, 0.2));
            c.disc(34.7, 35.0, 1.8, col(1.0, 0.85, 0.2));
            c.ellipse(29.0, 28.0, 1.8, 3.5, cola(1.0, 1.0, 1.0, 0.35));
        }
        3 => {
            c.disc(32.0, 32.0, 20.0, col(0.97, 0.95, 0.9));
            let v = col(0.85, 0.15, 0.15);
            c.line(13.0, 30.0, 22.0, 31.0, 1.1, v);
            c.line(22.0, 31.0, 25.0, 27.0, 1.0, v);
            c.line(50.0, 22.0, 42.0, 26.0, 1.1, v);
            c.line(30.0, 13.0, 31.0, 22.0, 1.1, v);
            c.line(46.0, 46.0, 41.0, 41.0, 1.0, v);
            c.disc(35.0, 35.0, 8.5, col(0.2, 0.55, 0.9));
            c.disc(35.0, 35.0, 4.2, col(0.03, 0.03, 0.06));
            c.disc(38.0, 38.5, 2.0, cola(1.0, 1.0, 1.0, 0.9));
        }
        4 => {
            c.ellipse(32.0, 12.0, 23.0, 6.5, col(0.4, 0.24, 0.12));
            let s = col(0.6, 0.62, 0.67);
            c.rect(16.0, 12.0, 48.0, 38.0, s);
            c.disc(32.0, 38.0, 16.0, s);
            let d = col(0.34, 0.35, 0.4);
            c.rect(30.0, 18.0, 34.0, 45.0, d);
            c.rect(24.5, 34.0, 39.5, 38.0, d);
            c.ellipse(21.0, 40.0, 2.4, 5.0, white);
            c.ellipse(32.0, 9.5, 18.0, 2.2, col(0.55, 0.36, 0.2));
        }
        5 => {
            c.line(13.0, 10.0, 50.0, 52.0, 8.0, col(0.13, 0.07, 0.17));
            for i in 1..7 {
                let t = i as f32 / 7.0;
                let (x, y) = (13.0 + 37.0 * t, 10.0 + 42.0 * t);
                c.line(x - 3.4, y + 2.6, x + 3.4, y - 2.6, 2.2, col(0.6, 0.22, 0.8));
            }
            c.disc(51.0, 53.0, 5.0, col(0.42, 0.92, 0.3));
            c.disc(49.5, 54.5, 1.6, cola(1.0, 1.0, 1.0, 0.7));
        }
        6 => {
            let w = col(0.97, 0.97, 1.0);
            c.line(32.0, 2.0, 32.0, 14.0, 2.6, col(0.9, 0.85, 0.7));
            c.rect(18.0, 16.0, 46.0, 36.0, w);
            c.disc(32.0, 38.0, 14.0, w);
            for x in [21.5, 42.5] { c.disc(x, 16.0, 4.2, w); }
            c.disc(32.0, 15.0, 4.2, w);
            c.disc(18.0, 30.0, 5.0, col(0.9, 0.85, 1.0));
            c.disc(46.0, 30.0, 5.0, col(0.9, 0.85, 1.0));
            let b = col(0.08, 0.06, 0.12);
            c.ellipse(27.0, 37.0, 2.6, 3.6, b);
            c.ellipse(37.0, 37.0, 2.6, 3.6, b);
            c.ellipse(32.0, 27.0, 2.2, 3.0, b);
        }
        7 => {
            c.disc(31.0, 31.0, 21.0, cola(1.0, 0.92, 0.5, 0.25));
            c.disc(31.0, 31.0, 18.0, col(1.0, 0.93, 0.55));
            c.erase(40.0, 37.0, 14.5);
            let y = col(0.92, 0.8, 0.4);
            c.disc(24.0, 24.0, 2.4, y);
            c.disc(20.0, 33.0, 1.6, y);
            let w = col(1.0, 1.0, 0.9);
            c.disc(48.0, 18.0, 2.2, w);
            c.disc(53.0, 30.0, 1.4, w);
        }
        8 => {
            let b = col(0.94, 0.88, 0.72);
            c.rect(17.0, 27.0, 47.0, 37.0, b);
            for (x, y) in [(15.0, 25.5), (15.0, 38.5), (49.0, 25.5), (49.0, 38.5)] { c.disc(x, y, 6.5, b); }
            c.line(20.0, 29.0, 44.0, 29.0, 1.6, col(0.8, 0.7, 0.52));
            for (x, y) in [(26.0, 33.0), (32.0, 34.0), (38.0, 33.0)] { c.disc(x, y, 1.1, col(0.7, 0.55, 0.35)); }
        }
        9 => {
            let at = |t: f32| (9.0 + 44.0 * t, 31.0 + 10.0 * (t * std::f32::consts::PI * 2.2).sin());
            let mut prev = at(0.0);
            for i in 1..=24 {
                let p = at(i as f32 / 24.0);
                c.line(prev.0, prev.1, p.0, p.1, 8.5, if (i / 3) % 2 == 0 { col(0.35, 0.88, 0.25) } else { col(1.0, 0.82, 0.18) });
                prev = p;
            }
            c.disc(prev.0, prev.1, 4.6, col(1.0, 0.82, 0.18));
            c.disc(prev.0 + 0.5, prev.1 + 1.6, 1.3, col(0.05, 0.05, 0.05));
            for i in 0..7 {
                let x = i as f32 * 6.5;
                c.disc(12.0 + x, 31.0 + 10.0 * ((x + 3.0) / 44.0 * std::f32::consts::PI * 2.2).sin() + 2.0, 0.8, cola(1.0, 1.0, 1.0, 0.85));
            }
        }
        10 => {
            c.rect(30.5, 40.0, 33.5, 59.0, col(0.68, 0.48, 0.27));
            c.disc(32.0, 27.0, 19.0, col(0.86, 0.1, 0.13));
            c.disc(25.0, 27.0, 12.0, col(0.95, 0.18, 0.2));
            c.ellipse(24.0, 33.0, 3.5, 6.0, cola(1.0, 1.0, 1.0, 0.65));
            c.ellipse(40.0, 46.0, 6.0, 2.8, col(0.35, 0.7, 0.2));
        }
        12 => {
            // the only wrapped one: glossy black in silver foil, a violet shimmer
            let (foil, dark) = (col(0.80, 0.82, 0.88), col(0.55, 0.57, 0.64));
            c.tri(14.0, 32.0, 1.0, 45.0, 1.0, 19.0, foil);
            c.tri(50.0, 32.0, 63.0, 45.0, 63.0, 19.0, foil);
            for (x0, y0, x1, y1) in [(4.0, 41.0, 14.0, 33.0), (4.0, 23.0, 14.0, 31.0), (60.0, 41.0, 50.0, 33.0), (60.0, 23.0, 50.0, 31.0)] { c.line(x0, y0, x1, y1, 1.2, dark); }
            c.ellipse(13.5, 32.0, 3.2, 5.0, dark);
            c.ellipse(50.5, 32.0, 3.2, 5.0, dark);
            c.disc(32.0, 32.0, 19.5, cola(0.55, 0.3, 0.95, 0.35));
            c.disc(32.0, 32.0, 17.0, col(0.06, 0.04, 0.09));
            c.ring(32.0, 32.0, 12.0, 12.0, 1.4, col(0.42, 0.22, 0.62));
            c.ellipse(25.5, 39.0, 4.5, 2.6, cola(1.0, 1.0, 1.0, 0.55));
            let sp = col(0.75, 0.6, 1.0);
            c.disc(39.0, 24.0, 1.3, sp);
            c.disc(35.0, 36.0, 0.9, sp);
            c.disc(28.0, 26.0, 0.8, sp);
        }
        _ => {
            let t = col(0.64, 0.78, 0.52);
            c.tri(17.0, 29.0, 29.0, 29.0, 22.0, 6.0, t);
            c.tri(35.0, 29.0, 47.0, 29.0, 42.0, 6.0, t);
            c.rect(17.0, 26.0, 47.0, 44.0, t);
            c.disc(24.5, 43.0, 7.5, t);
            c.disc(39.5, 43.0, 7.5, t);
            c.disc(37.0, 34.0, 4.5, col(0.36, 0.46, 0.26));
            let crack = col(0.3, 0.36, 0.22);
            c.line(26.0, 44.0, 29.0, 36.0, 1.3, crack);
            c.line(29.0, 36.0, 26.0, 30.0, 1.3, crack);
            c.ellipse(22.0, 38.0, 2.2, 4.5, white);
        }
    }
}
/// The picture of the TRICK button: a red lolly with horns.
fn draw_lolly(c: &mut Canvas) {
    let col = |r: f32, g: f32, b: f32| Color::new(r, g, b, 1.0);
    let dark = col(0.18, 0.03, 0.08);
    c.line(64.0, 6.0, 64.0, 54.0, 6.0, col(0.95, 0.92, 0.85));
    c.disc(64.0, 78.0, 36.0, col(0.62, 0.12, 0.2));
    let at = |t: f32| { let (a, r) = (t * std::f32::consts::PI * 5.0, 4.0 + t * 30.0); (64.0 + r * a.cos(), 78.0 + r * a.sin()) };
    for i in 0..60 {
        let (a, b) = (at(i as f32 / 60.0), at((i + 1) as f32 / 60.0));
        c.line(a.0, a.1, b.0, b.1, 4.0, dark);
    }
    c.tri(36.0, 104.0, 44.0, 124.0, 52.0, 108.0, dark);
    c.tri(92.0, 104.0, 84.0, 124.0, 76.0, 108.0, dark);
}

fn treats_on() -> bool { BOX.on() }
fn set_treats(on: bool) { BOX.set_enabled(on) }
fn poisoned(player: u8) -> bool { BOX.poisoned(player) }
fn lobby_candy() { BOX.lobby_popup("Lobby Candy") }
fn candy_picture(kind: i32) -> Sprite { BOX.picture(kind.clamp(0, 11) as u8) }
hw_base::provide! { treats_on = treats_on; set_treats = set_treats; poisoned = poisoned; lobby_candy = lobby_candy; candy_picture = candy_picture; }

pub fn start() {
    season::uc::needs(ports::treats_on);
    treats::open(&BOX);
}
