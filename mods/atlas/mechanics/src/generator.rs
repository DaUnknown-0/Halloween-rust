//! Forest Station: set the choke right, then pull the cord quickly two or three times.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const LONG: f32 = 4.0;
const CHOKE: Vector2 = v2(-0.3, 1.85);
const BODY: Vector2 = v2(0.9, -0.55);
const CORD: Vector2 = v2(-2.3, 0.2);
const GREEN: (f32, f32) = (0.595, 0.786);
fn knob(s: f32) -> Vector2 { CHOKE + v2((s - 0.5) * LONG, 0.0) }
#[derive(Default, PartialEq)]
enum Hand { #[default] Free, Knob, /** where it began, how long ago */ Cord(f32, f32) }
#[derive(Default)]
pub struct Generator { knob: Gc<Transform>, handle: Gc<Transform>, body: Gc<Transform>, cord: Gc<LineRenderer>, says: Say, choke: f32, hand: Hand, pulls: usize, need: usize, clock: f32, #[cfg(feature = "play")] script: kit::Script }
impl Generator { fn handle(&self, p: Vector2) { put(self.handle.get(), p); kit::point(self.cord.get(), 1, p, 2); } }
impl Mechanic for Generator {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_wald_panel.png", Vector2::ZERO, 0);
        k.sprite(root, "task_choke_track.png", CHOKE, 1).transform().set_localScale(v3(LONG / 4.2, 1.0, 1.0));
        k.text(root, CHOKE - v2(2.6, 0.0), "CHOKE", 2.0, Color::WHITE, 3);
        self.choke = 0.1;
        self.knob = Gc::new(k.sprite(root, "task_slider_knob.png", knob(self.choke), 3).transform());
        self.body = Gc::new(k.sprite(root, "task_generator.png", BODY, 1).transform());
        self.cord = Gc::new(k.line(root, Color::rgb(0.15, 0.15, 0.17), 0.06, 2, 2));
        self.handle = Gc::new(k.sprite(root, "task_cord.png", CORD, 4).transform());
        self.says = Say::new(k.text(root, v2(0.9, -2.1), "", 2.2, Color::WHITE, 3));
        self.need = 2 + pick(2);
        kit::point(self.cord.get(), 0, BODY + v2(-1.3, 0.3), 2);
        self.handle(CORD);
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.clock += i.dt;
        if self.done() { return put(self.body.get(), BODY + v2((self.clock * 60.0).sin(), (self.clock * 47.0).cos()) * 0.03); }
        if i.pressed {
            if i.at.distance(knob(self.choke)) < 0.5 { self.hand = Hand::Knob; } else if i.at.distance(CORD) < 0.5 { self.hand = Hand::Cord(i.at.y, 0.0); }
        }
        match &mut self.hand {
            Hand::Free => {}
            Hand::Knob if i.down => { self.choke = part(i.at.x, knob(0.0).x, knob(1.0).x); put(self.knob.get(), knob(self.choke)); }
            Hand::Cord(from, t) if i.down => {
                *t += i.dt;
                if *from - i.at.y <= 1.4 { return self.handle(v2(CORD.x, i.at.y.clamp(CORD.y - 2.2, CORD.y))); }
                self.says.words(if *t > 0.6 { "PULL HARDER" }
                    else if self.choke < GREEN.0 || self.choke > GREEN.1 { self.pulls = 0; "FLOODED" }
                    else { self.pulls += 1; if self.pulls >= self.need { "RUNNING" } else { "..." } });
                self.hand = Hand::Free;
                self.handle(CORD);
            }
            _ => { self.hand = Hand::Free; self.handle(CORD); }
        }
    }
    fn progress(&self) -> f32 { self.pulls as f32 / self.need.max(1) as f32 }
    fn done(&self) -> bool { self.need > 0 && self.pulls >= self.need }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() {
            if self.choke < GREEN.0 || self.choke > GREEN.1 { self.script.drag(knob(self.choke), knob((GREEN.0 + GREEN.1) / 2.0), 0.4); }
            else { self.script.drag(CORD, CORD - v2(0.0, 1.9), 0.25).wait(CORD, 0.2); }
        }
        self.script.next(dt)
    }
}
