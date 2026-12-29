//! The conductor comes: hold the punch until the ticket is stamped. A map may also have it as a task.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const TICKET: Vector2 = v2(-0.9, -0.2);
const SIZE: Vector2 = v2(3.2, 1.7);
const GRIP: Vector2 = v2(2.4, 0.1);
/// Where the hole comes, seen from the ticket.
const HOLE: Vector2 = v2(1.05, -0.25);
#[derive(Default)]
pub struct Ticket { task: bool, held: f32, jaw: Gc<Transform>, hole: Gc<SpriteRenderer>, says: Say, bar: Bar, then: Option<Box<dyn Fn()>>, stamped: Option<f32>, leave: bool }
impl Ticket {
    fn show(&mut self) {
        let t = self.progress();
        aim(self.jaw.get(), -28.0 * (1.0 - t));
        let left = if self.task { -1 } else { link::TICKET.now().left.ceil() as i32 };
        self.bar.show(t, [left, 0], || if left < 0 { String::new() } else { format!("CONDUCTOR IN {left}s") });
    }
}
impl Mechanic for Ticket {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        let task = k.task.get();
        self.task = k.console.is_some() && task.alive() && k.map.games.get(&task.TaskType()).is_some_and(|g| g == k.kind);
        self.then = if self.task { None } else { link::stamp() };
        let ink = Color::rgb(0.47, 0.38, 0.24);
        let part = |p: Vector2, w: f32, h: f32, c: Color, order: i32| { k.rect(root, p, v2(w, h), c, order); };
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.text(root, v2(0.0, 2.0), "STAMP YOUR TICKET", 2.1, Color::WHITE, 6);
        part(TICKET, SIZE.x + 0.12, SIZE.y + 0.12, Color::rgb(0.11, 0.1, 0.12), 1);
        part(TICKET, SIZE.x, SIZE.y, Color::rgb(0.93, 0.83, 0.59), 2);
        part(TICKET + v2(0.0, 0.55), 2.8, 0.22, Color::rgb(0.69, 0.24, 0.2), 3);
        k.text(root, TICKET + v2(0.0, 0.55), "POLARIS EXPRESS", 1.3, Color::rgb(1.0, 0.93, 0.8), 4);
        for i in 0..3 { part(TICKET + v2(-0.55, 0.1 - i as f32 * 0.3), 1.6, 0.06, ink, 3); }
        k.text(root, TICKET + v2(-0.55, -0.65), "VALID FOR ONE JOURNEY", 0.95, ink, 4);
        k.symbol(root, TICKET + HOLE, 2, 0.46, ink.alpha(0.35), 3);
        self.hole = Gc::new(k.symbol(root, TICKET + HOLE, 2, 0.4, Color::rgb(0.08, 0.07, 0.07), 5));
        self.hole.set_enabled(false);
        part(v2(1.6, -0.95), 2.2, 0.28, Color::rgb(0.2, 0.2, 0.23), 4);
        part(v2(0.7, -0.6), 0.3, 0.5, Color::rgb(0.26, 0.26, 0.3), 4);
        let at = v2(0.95, 0.55);
        let jaw = k.group(root, "jaw", at);
        kit::set_order(jaw.transform(), 7);
        self.jaw = Gc::new(jaw.transform());
        let steel = Color::rgb(0.33, 0.33, 0.38);
        k.rect(jaw, v2(0.9, 0.0), v2(2.4, 0.26), steel, 7);
        k.rect(jaw, v2(1.55, 0.0), v2(0.9, 0.34), Color::rgb(0.76, 0.6, 0.26), 8);
        k.rect(jaw, v2(0.1, -0.3), v2(0.22, 0.5), steel, 7);
        k.symbol(root, at, 2, 0.2, Color::rgb(0.6, 0.5, 0.3), 9);
        k.text(root, GRIP - v2(0.0, 0.55), "HOLD THE GRIP", 1.1, Color::rgb(0.85, 0.85, 0.9), 6);
        self.bar = Bar::new(k, Color::rgb(0.95, 0.75, 0.35));
        self.says = Say::new(k.text(root, v2(0.0, 1.3), "", 1.7, Color::WHITE, 6));
        self.show();
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        if self.leave { return; }
        if let Some(t) = &mut self.stamped { *t += i.dt; self.leave = self.then.is_some() && *t >= 0.8; return self.show(); }
        if !self.task && !link::TICKET.now().active { self.leave = true; return; }
        let on = i.down && kit::within(i.at, GRIP, v2(0.9, 0.6));
        self.held = (self.held + if on { i.dt } else { -2.5 * i.dt }).clamp(0.0, link::PUNCH);
        let full = self.held >= link::PUNCH;
        self.says.words(if full { "STAMPED" } else if on { "PUNCHING" } else { "HOLD THE GRIP" });
        self.says.color(if full { RIGHT } else if on { Color::rgb(1.0, 0.85, 0.45) } else { Color::WHITE });
        if full { self.stamped = Some(0.0); self.hole.set_enabled(true); if let Some(f) = &self.then { f(); } }
        self.show();
    }
    fn progress(&self) -> f32 { self.held / link::PUNCH }
    fn done(&self) -> bool { self.then.is_none() && self.stamped.is_some_and(|t| !self.task || t >= 0.8) }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, _: f32) -> (Vector2, bool) { (GRIP, true) }
}
