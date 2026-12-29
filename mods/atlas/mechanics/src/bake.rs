//! Cut out four cookies, then hold the tray in the oven until they are golden, and let go before they burn. With the pictures of the map, or plain.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const FLY: f32 = 0.35;
const SLIDE: f32 = 0.6;
const BAKE: f32 = 2.4;
/// Golden between these two.
const GOLDEN: (f32, f32) = (0.70, 0.94);
const PAUSE: f32 = 0.9;
const BAR: Vector2 = v2(0.0, -1.6);
const WIDE: f32 = 4.4;
const BOARD: Vector2 = v2(-1.55, 0.1);
const TRAY: Vector2 = v2(2.05, 0.1);
const OVEN: Vector2 = v2(0.0, 0.3);
const RAW: Color = Color::rgb(0.93, 0.85, 0.66);
const GOLD: Color = Color::rgb(0.85, 0.58, 0.25);
const BURNT: Color = Color::rgb(0.3, 0.21, 0.17);
/// The four places, seen from the middle of the board or the tray.
fn place(i: usize, x: f32, y: f32) -> Vector2 { v2(if i % 2 == 0 { -x } else { x }, if i < 2 { y } else { -y }) }
fn cut(i: usize) -> Vector2 { BOARD + place(i, 0.72, 0.55) }
fn smooth(t: f32) -> f32 { t * t * (3.0 - 2.0 * t) }
#[derive(Default, Clone, Copy, PartialEq)]
enum Stage { #[default] Cut, Slide(f32), Bake, Burnt(f32), Done }
#[derive(Default)]
pub struct Bake {
    plain: bool, stage: Stage, tray: Gc<Transform>, glow: Gc<SpriteRenderer>, cutter: Gc<SpriteRenderer>, fill: Gc<SpriteRenderer>, mark: Gc<SpriteRenderer>, board: Vec<(Gc<SpriteRenderer>, f32)>, bar: Vec<Gc<SpriteRenderer>>,
    /// What lies on the board, and what flies to the tray.
    holes: Vec<Gc<SpriteRenderer>>, cookies: [Option<(Gc<SpriteRenderer>, f32)>; 4], heat: f32, held: bool, hint: f32, says: Say, clock: f32, errors: u32, #[cfg(feature = "play")] script: kit::Script,
}
/// `task_bake_raw_2.png` where there is one, else the same for all.
fn picture(k: &Kit, what: &str, i: usize) -> String { let own = format!("task_bake_{what}_{i}.png"); if i > 0 && k.has(&own) { own } else { format!("task_bake_{what}.png") } }
impl Bake {
    fn cookie(&self, k: &Kit, parent: GameObject, p: Vector2, order: i32, i: usize) -> SpriteRenderer { if self.plain { k.symbol(parent, p, 2, 0.85, RAW, order) } else { k.sprite(parent, &picture(k, "raw", i), p, order) } }
    fn paint(&self, k: &Kit, plain: Color, tint: Color, done: bool) {
        for (i, (c, _)) in self.cookies.iter().enumerate().filter_map(|(i, c)| c.as_ref().map(|c| (i, c))) {
            if !self.plain { c.set_sprite(k.picture(&picture(k, if done { "done" } else { "raw" }, i))); }
            c.set_color(if self.plain { plain } else { tint });
        }
    }
    fn bar(&self) {
        let w = WIDE * self.heat.clamp(0.0, 1.0);
        self.fill.transform().set_localScale(v3(w.max(0.01) / 0.16, 0.1 / 0.16, 1.0));
        put(self.fill.transform(), BAR + v2((w - WIDE) / 2.0, 0.0));
        put(self.mark.transform(), BAR + v2(w - WIDE / 2.0, 0.0));
        self.glow.set_color(Color::new(1.0, 0.45, 0.1, 0.08 + 0.3 * self.heat.clamp(0.0, 1.0) * if self.held { 1.0 } else { 0.5 }));
    }
    fn count(&self) -> usize { self.cookies.iter().flatten().count() }
    fn cut(&mut self, k: &Kit, i: Input) {
        if let Some(n) = (0..4).find(|n| i.pressed && self.cookies[*n].is_none() && i.at.distance(cut(*n)) <= 0.6) {
            self.holes[n].set_color(if self.plain { Color::rgb(0.62, 0.5, 0.32) } else { Color::new(0.5, 0.4, 0.27, 0.9) });
            self.cookies[n] = Some((Gc::new(self.cookie(k, self.tray.gameObject(), cut(n) - TRAY, 5, n)), 0.0));
            self.told(k);
        }
        if self.cookies.iter().flatten().filter(|c| c.1 >= 1.0).count() == 4 {
            self.stage = Stage::Slide(0.0);
            if self.cutter.alive() { self.cutter.set_enabled(false); }
        }
    }
    fn told(&mut self, k: &Kit) { let n = self.count(); self.says.number(n as i64, || format!("{}  {n}/4", k.t("CUT OUT THE COOKIES"))); }
    fn slide(&mut self, k: &Kit, t: f32) {
        self.stage = Stage::Slide(t);
        let by = smooth(t);
        for (r, a) in &self.board { r.set_color(r.color().alpha(a.min(1.0 - by))); }
        put(self.tray.get(), Vector2::lerp(TRAY, OVEN, by));
        grow(self.tray.get(), 1.0 + 0.2 * by);
        self.glow.set_color(Color::new(1.0, 0.45, 0.1, 0.08 * by));
        if t < 1.0 { return; }
        self.stage = Stage::Bake;
        for r in &self.bar { r.set_enabled(true); }
        self.says.told(k, "HOLD TO BAKE");
    }
    fn bake(&mut self, k: &Kit, i: Input) {
        let over = i.down && kit::within(i.at, OVEN, v2(1.9, 1.6));
        self.held |= i.pressed && over;
        if !i.down && core::mem::take(&mut self.held) && self.heat > 0.0 {
            if self.heat < GOLDEN.0 { self.hint = 1.2; self.says.told(k, "NOT GOLDEN YET"); } else {
                self.stage = Stage::Done;
                self.paint(k, GOLD, Color::WHITE, true);
                self.says.told(k, "FRESH FROM THE OVEN");
                return put(self.tray.get(), OVEN);
            }
        }
        if !self.held || !over {
            if self.hint > 0.0 { self.hint -= i.dt; if self.hint <= 0.0 { self.says.told(k, "HOLD TO BAKE"); } }
            return;
        }
        let raw = self.heat < GOLDEN.0;
        self.heat += i.dt / BAKE;
        if self.heat > GOLDEN.1 {
            self.errors += 1;
            (self.stage, self.held) = (Stage::Burnt(PAUSE), false);
            self.paint(k, BURNT, Color::rgb(BURNT.r + 0.1, BURNT.g + 0.1, BURNT.b + 0.1), true);
            return self.says.told(k, "BURNT! NEW BATCH");
        }
        let t = self.heat / GOLDEN.0;
        if t < 1.0 { self.paint(k, Color::lerp(RAW, GOLD, t * 0.7), Color::lerp(Color::WHITE, Color::rgb(1.0, 0.93, 0.8), t), false); } else if raw { self.paint(k, GOLD, Color::WHITE, true); }
        self.says.told(k, if t < 1.0 { "BAKING" } else { "GOLDEN! LET GO" });
        put(self.tray.get(), OVEN + v2((self.clock * 41.0).sin() * 0.012, 0.0));
    }
}
impl Mechanic for Bake {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        self.plain = !k.has("task_bake_raw.png") || !k.has("task_bake_done.png");
        self.glow = Gc::new(k.rect(root, OVEN, v2(4.6, 3.3), Color::new(1.0, 0.45, 0.1, 0.0), 1));
        let board = if k.has("task_bake_board.png") { k.sprite(root, "task_bake_board.png", BOARD, 2) } else { k.rect(root, BOARD, v2(3.3, 2.6), Color::rgb(0.9, 0.8, 0.58), 2) };
        let tray = k.group(root, "tray", TRAY);
        self.tray = Gc::new(tray.transform());
        if k.has("task_bake_tray.png") { k.sprite(tray, "task_bake_tray.png", Vector2::ZERO, 2); } else { k.rect(tray, Vector2::ZERO, v2(2.5, 2.3), Color::rgb(0.27, 0.29, 0.33), 2); }
        self.holes = (0..4).map(|i| { let r = self.cookie(k, root, cut(i), 3, i); r.set_color(if self.plain { Color::rgb(0.78, 0.67, 0.45) } else { Color::new(0.82, 0.74, 0.58, 0.8) }); Gc::new(r) }).collect();
        self.board = self.holes.iter().map(|h| (h.clone(), if self.plain { 1.0 } else { 0.9 })).chain([(Gc::new(board), 1.0)]).collect();
        let bar = [
            k.rect(root, BAR, v2(WIDE + 0.12, 0.36), Color::new(0.08, 0.07, 0.07, 0.9), 6),
            k.rect(root, BAR + v2(WIDE * ((GOLDEN.0 + GOLDEN.1) / 2.0 - 0.5), 0.0), v2(WIDE * (GOLDEN.1 - GOLDEN.0), 0.24), Color::rgb(0.35, 0.8, 0.4), 7),
            k.rect(root, BAR - v2(WIDE / 2.0, 0.0), v2(0.01, 0.1), Color::rgb(1.0, 0.62, 0.2), 8), k.rect(root, BAR - v2(WIDE / 2.0, 0.0), v2(0.07, 0.42), Color::WHITE, 9),
        ];
        for r in bar { r.set_enabled(false); }
        self.bar = bar.map(Gc::new).into();
        (self.fill, self.mark) = (Gc::new(bar[2]), Gc::new(bar[3]));
        if k.has("task_bake_cutter.png") { self.cutter = Gc::new(k.sprite(root, "task_bake_cutter.png", Vector2::ZERO, 10)); }
        self.says = Say::new(k.text(root, v2(0.0, 2.25), "", 2.2, Color::WHITE, 11));
        self.told(k);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        for (n, c) in self.cookies.iter_mut().enumerate() {
            let Some((c, t)) = c.as_mut().filter(|c| c.1 < 1.0) else { continue };
            *t = (*t + i.dt / FLY).min(1.0);
            let by = smooth(*t);
            put(c.transform(), Vector2::lerp(cut(n) - TRAY, place(n, 0.55, 0.48), by) + v2(0.0, (by * core::f32::consts::PI).sin() * 0.45));
        }
        match self.stage {
            Stage::Cut => { if self.cutter.alive() { put(self.cutter.transform(), i.at); } self.cut(k, i); }
            Stage::Slide(t) => self.slide(k, (t + i.dt / SLIDE).min(1.0)),
            Stage::Bake => { self.bake(k, i); self.bar(); }
            Stage::Burnt(t) if t > i.dt => self.stage = Stage::Burnt(t - i.dt),
            Stage::Burnt(_) => { (self.stage, self.heat) = (Stage::Bake, 0.0); self.paint(k, RAW, Color::WHITE, false); self.says.told(k, "HOLD TO BAKE"); self.bar(); }
            Stage::Done => {}
        }
    }
    fn progress(&self) -> f32 { match self.stage { Stage::Done => 1.0, Stage::Cut | Stage::Slide(_) => self.count() as f32 / 8.0, _ => 0.5 + (self.heat / GOLDEN.0).min(1.0) * 0.4 } }
    fn done(&self) -> bool { self.stage == Stage::Done }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            for n in (0..4).filter(|n| self.cookies[*n].is_none()) { self.script.tap(cut(n)); }
            if self.stage == Stage::Bake { self.script.hold(OVEN, BAKE * ((GOLDEN.0 + GOLDEN.1) / 2.0 - self.heat)); } else { self.script.wait(OVEN, 0.2); }
        }
        self.script.next(dt)
    }
}
