//! The spirit board shows a word letter by letter; the planchette has to go the same way and then say goodbye.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const SHOW: f32 = 0.55;
const GAP: f32 = 0.22;
const NEAR: f32 = 0.27;
static WORDS: [&str; 12] = ["LEAVE", "BELOW", "COLD", "HIDE", "SEVEN", "RUN", "DOOR", "BURN", "ALONE", "WAKE", "LIES", "MINE"];
const GOODBYE: Vector2 = v2(0.0, -1.15);
const PALE: Color = Color::new(0.6, 0.95, 0.9, 0.0);
fn letter(c: u8) -> Vector2 { let i = c - b'A'; v2(-2.7 + (i % 13) as f32 * 0.45, if i < 13 { 0.78 } else { 0.2 }) }
#[derive(Default)]
pub struct Spirit { word: &'static [u8], glow: Gc<SpriteRenderer>, hand: Gc<SpriteRenderer>, lit: Vec<Gc<SpriteRenderer>>, next: usize, clock: Option<f32>, letter: usize, red: f32, wrong: f32, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Spirit {
    /// It rests on a letter that comes later in the word, not on the next one.
    fn lost(&self, p: Vector2) -> bool { self.word[self.next..].iter().any(|c| *c != self.word[self.next] && p.distance(letter(*c)) < NEAR * 0.8) }
    fn light(&mut self, k: &Kit, p: Vector2) { let g = k.sprite(k.root.get(), "task_spirit_glow.png", p, 1); g.set_color(Color::new(0.55, 0.95, 0.85, 0.75)); self.lit.push(Gc::new(g)); self.next += 1; self.wrong = 0.0; }
}
impl Mechanic for Spirit {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_spirit_board.png", Vector2::ZERO, 0);
        self.word = WORDS[pick(WORDS.len())].as_bytes();
        self.glow = Gc::new(k.sprite(root, "task_spirit_glow.png", GOODBYE, 2));
        self.glow.set_color(PALE);
        self.hand = Gc::new(k.sprite_at(root, "task_spirit_planchette.png", 100.0, GOODBYE, 5, v2(0.5, 0.56)));
        self.hand.set_color(Color::WHITE.alpha(0.85));
        self.clock = Some(-0.8);
        self.letter = usize::MAX;
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        if self.red > 0.0 { self.red = (self.red - i.dt * 2.5).max(0.0); self.hand.set_color(Color::lerp(Color::WHITE.alpha(0.85), Color::new(1.0, 0.4, 0.4, 0.95), self.red)); }
        if let Some(t) = &mut self.clock {
            *t += i.dt;
            if *t < 0.0 { return; }
            let (n, rest) = ((*t / (SHOW + GAP)) as usize, *t % (SHOW + GAP));
            if n >= self.word.len() { self.clock = None; return self.glow.set_color(PALE); }
            if core::mem::replace(&mut self.letter, n) != n { put(self.glow.transform(), letter(self.word[n])); }
            return self.glow.set_color(PALE.alpha(0.85 * ((rest / SHOW).min(1.0) * core::f32::consts::PI).sin()));
        }
        if self.done() { return; }
        let t = self.hand.transform();
        let mut p = at(t);
        if i.down { p = Vector2::lerp(p, i.at, i.dt * 14.0); put(t, p); }
        if self.next == self.word.len() { if p.distance(GOODBYE) < NEAR + 0.1 { self.light(k, GOODBYE); } return; }
        let goal = letter(self.word[self.next]);
        if p.distance(goal) < NEAR { return self.light(k, goal); }
        self.wrong = if self.lost(p) { self.wrong + i.dt } else { 0.0 };
        if self.wrong <= 0.3 { return; }
        (self.wrong, self.next, self.red) = (0.0, 0, 1.0);
        self.errors += 1;
        for g in self.lit.drain(..) { UObject::Destroy(g.gameObject()); }
    }
    fn progress(&self) -> f32 { self.next as f32 / (self.word.len() + 1) as f32 }
    fn done(&self) -> bool { !self.word.is_empty() && self.next > self.word.len() }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.clock.is_some() { return (GOODBYE, false); }
        if self.script.is_empty() {
            let mut l = vec![at(self.hand.transform())];
            l.extend(self.word.iter().skip(self.next).map(|c| letter(*c)));
            l.push(GOODBYE);
            self.script.wait(l[0], 0.3).path(&l, 0.5);
        }
        self.script.next(dt)
    }
}
#[test]
fn letters() {
    assert_eq!((letter(b'A'), letter(b'N')), (v2(-2.7, 0.78), v2(-2.7, 0.2)));
    let s = Spirit { word: b"LEAVE", next: 1, ..Default::default() };
    // the E is next, the L is done, the V comes later
    assert!(!s.lost(letter(b'E')) && !s.lost(letter(b'L')) && s.lost(letter(b'V')) && !s.lost(letter(b'Z')));
}
