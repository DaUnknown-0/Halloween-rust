//! Take the card with your own name and punch it when the hand stands at the full hour.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const CLOCK: Vector2 = v2(1.3, 0.45);
const LEVER: Vector2 = v2(1.3, -1.75);
/// Seconds the hand needs once around.
const ROUND: f32 = 2.4;
const HALF: Vector2 = v2(0.55, 0.85);
static STRANGERS: [&str; 7] = ["RANGER", "WARDEN", "SCOUT", "KEEPER", "FORESTER", "TRACKER", "HIKER"];
/// What fits on a card: no `<color>`, ten characters.
fn name(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some((before, tag)) = rest.split_once('<') { out += before; match tag.split_once('>') { Some((_, after)) => rest = after, None => { rest = tag; break } } }
    out += rest;
    out.replace(['<', '>'], "").trim().chars().take(10).collect()
}
/// The own name first, then three that nobody has.
fn cards(own: String, others: &[String]) -> Vec<String> {
    let own = if own.is_empty() { "YOU".into() } else { own };
    let free = STRANGERS.iter().map(|s| s.to_string()).chain((1..).map(|n| format!("GUEST {n}"))).filter(|s| own.to_uppercase() != *s && others.iter().all(|o| o.to_uppercase() != *s)).take(3).collect::<Vec<_>>();
    core::iter::once(own).chain(free).collect()
}
#[derive(Default)]
pub struct Timecard { cards: Vec<(Vector2, Gc<Transform>, bool)>, hand: Gc<Transform>, clock: Red, says: Say, angle: f32, inserted: bool, errors: u32, done: bool, #[cfg(feature = "play")] script: kit::Script }
impl Timecard { fn off(&self) -> f32 { kit::turn(self.angle, 0.0).abs() } fn wrong(&mut self) { self.clock.hit(); self.errors += 1; } }
impl Mechanic for Timecard {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        let clock = k.sprite(root, "task_clock.png", CLOCK, 1);
        grow(clock.transform(), 0.95);
        self.clock = Red::new(clock, Color::rgb(1.0, 0.5, 0.5));
        self.hand = Gc::new(k.sprite_at(root, "task_hand.png", 100.0, CLOCK, 3, v2(0.5, 0.08)).transform());
        k.sprite(root, "task_button.png", LEVER, 2);
        k.text(root, LEVER + v2(0.95, 0.0), "PUNCH", 2.0, Color::WHITE, 3);
        let called = |d: NetworkedPlayerInfo| name(&d.PlayerName().to_string());
        let names = cards(now::my_data().map_or(String::new(), called), &now::players().into_iter().filter_map(now::data).map(called).collect::<Vec<_>>());
        let mut order = [0, 1, 2, 3];
        shuffle(&mut order, &mut pick);
        for (i, n) in order.into_iter().enumerate() {
            let at = v2(-2.85 + (i % 2) as f32 * 1.35, 1.05 - (i / 2) as f32 * 2.1);
            let card = k.sprite(root, "task_timecard.png", at, 2).gameObject();
            grow(card.transform(), 0.85);
            k.text(card, v2(0.0, 0.6), &names[n], 1.4, Color::BLACK, 3);
            self.cards.push((at, Gc::new(card.transform()), n == 0));
        }
        self.says = Say::new(k.text(root, v2(1.3, 2.2), "TAKE YOUR CARD", 2.2, Color::WHITE, 4));
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.clock.tick(i.dt);
        if self.done { return; }
        self.angle = (self.angle + 360.0 / ROUND * i.dt) % 360.0;
        aim(self.hand.get(), -self.angle);
        if !i.pressed { return; }
        if self.inserted {
            if i.at.distance(LEVER) >= 0.55 { return; }
            if self.off() < 20.0 { self.done = true; self.says.words("PUNCHED"); } else { self.wrong(); }
            return;
        }
        let Some((_, card, own)) = self.cards.iter().find(|c| kit::within(i.at, c.0, HALF)) else { return };
        if !own { return self.wrong(); }
        put(card.get(), CLOCK - v2(1.35, 0.2));
        self.inserted = true;
        self.says.words("PUNCH AT THE FULL HOUR");
    }
    fn progress(&self) -> f32 { if self.inserted { 0.5 } else { 0.0 } }
    fn done(&self) -> bool { self.done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.inserted { return (LEVER, self.off() < 8.0); }
        if self.script.is_empty() { if let Some(c) = self.cards.iter().find(|c| c.2) { self.script.tap(c.0); } }
        self.script.next(dt)
    }
}
#[test]
fn names_on_cards() {
    assert_eq!(name("<color=#ff0000>Long player</color> name"), "Long playe");
    assert_eq!((name("a<b"), name("  x> "), name("")), ("ab".into(), "x".into(), "".into()));
    assert_eq!(cards("Scout".into(), &["Ranger".into(), "scout".into()]), ["Scout", "WARDEN", "KEEPER", "FORESTER"]);
    let all: Vec<String> = STRANGERS.iter().map(|s| s.to_string()).collect();
    assert_eq!(cards(String::new(), &all), ["YOU", "GUEST 1", "GUEST 2", "GUEST 3"]);
}
