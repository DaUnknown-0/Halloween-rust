//! Museum: press ten hieroglyphs in the order of the papyrus. A wrong one starts from the beginning. In the carnival the keys of the rides.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const COUNT: usize = 10;
struct Key { at: Vector2, glyph: usize, of: Gc<SpriteRenderer> }
#[derive(Default)]
pub struct Glyphs { order: Vec<usize>, keys: Vec<Key>, legend: Vec<Gc<SpriteRenderer>>, next: usize, red: f32, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Glyphs {
    /// How many of the order come before this one.
    fn place(&self, glyph: usize) -> usize { self.order.iter().position(|g| *g == glyph).unwrap_or(COUNT) }
    fn paint(&self) {
        for b in &self.keys { b.of.set_color(Color::lerp(if self.place(b.glyph) < self.next { Color::rgb(1.0, 0.85, 0.35) } else { Color::WHITE }, Color::rgb(1.0, 0.45, 0.45), self.red)); }
        for (i, g) in self.legend.iter().enumerate() { g.set_color(if i < self.next { Color::rgb(0.75, 0.45, 0.1) } else { Color::BLACK }); }
    }
}
impl Mechanic for Glyphs {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        k.rect(root, v2(0.0, 1.85), v2(6.1, 0.72), Color::rgb(0.87, 0.77, 0.55), 1);
        let mut l: Vec<usize> = (0..COUNT).collect();
        shuffle(&mut l, &mut pick);
        self.order = l.clone();
        self.legend = l.iter().enumerate().map(|(i, g)| { let r = k.sprite(root, &format!("task_glyph{g}.png"), v2(-2.7 + i as f32 * 0.6, 1.85), 2); grow(r.transform(), 0.62); Gc::new(r) }).collect();
        shuffle(&mut l, &mut pick);
        self.keys = l.iter().enumerate().map(|(i, g)| {
            let at = v2(-2.4 + (i % 5) as f32 * 1.2, 0.45 - (i / 5) as f32 * 1.75);
            let of = Gc::new(k.sprite(root, "task_cartouche.png", at, 2));
            k.sprite(root, &format!("task_glyph{g}.png"), at, 3);
            Key { at, glyph: *g, of }
        }).collect();
        self.paint();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if self.red > 0.0 { self.red = (self.red - i.dt * 2.5).max(0.0); self.paint(); }
        if self.done() || !i.pressed { return; }
        let Some(place) = self.keys.iter().find(|b| kit::within(i.at, b.at, v2(0.5, 0.72))).map(|b| self.place(b.glyph)) else { return };
        if place == self.next { self.next += 1; } else if place > self.next { (self.next, self.red) = (0, 1.0); self.errors += 1; } else { return; }
        self.paint();
    }
    fn progress(&self) -> f32 { self.next as f32 / COUNT as f32 }
    fn done(&self) -> bool { self.next == COUNT }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for g in &self.order[self.next..] { if let Some(b) = self.keys.iter().find(|b| b.glyph == *g) { self.script.tap(b.at); } } }
        self.script.next(dt)
    }
}
