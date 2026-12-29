//! "Halloween Corpse": a plain hat that shows the dead body of the game, standing and running, in place of the player.
use hw_base::prelude::*;
use season::wear::{self, Special, Worn};
use std::collections::BTreeMap;

const OFFSET: Vector2 = Vector2 { x: -0.0384 / 0.35, y: -0.2504 / 0.35 };
const WALK: usize = 12;
/// What the front layer of the hat was before: its size and place. And how large the body is in the world.
#[derive(Clone, Copy)]
struct Was { size: Vector3, place: Vector3, body: f32 }
static WAS: MainCell<RefCell<BTreeMap<usize, Was>>> = MainCell::new(RefCell::new(BTreeMap::new()));

/// One standing, then the steps. Empty until their package is here.
fn pictures() -> Option<std::rc::Rc<Vec<Gc<Sprite>>>> {
    static MADE: MainCell<RefCell<Option<std::rc::Rc<Vec<Gc<Sprite>>>>>> = MainCell::new(RefCell::new(None));
    static LATER: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
    if let Some(l) = &*MADE.borrow() { return Some(l.clone()); }
    if engine::real_time() < LATER.get() { return None; }
    LATER.set(engine::real_time() + 2.0);
    let one = |file: &str, x: f32, y: f32| SEASON.made(file, || { let t = SEASON.texture(&format!("hats.{file}")).live()?; Some(season::art::cut(t, season::art::whole(t), v2(x / t.width() as f32, y / t.height() as f32), 100.0)) }).live();
    let mut l = vec![Gc::new(one("hw_corpse.png", 33.5, 77.0)?)];
    let walk: Vec<_> = (1..=WALK).map_while(|i| one(&format!("hw_corpse_walk_{i}.png"), 49.5, 85.0)).collect();
    if walk.len() == WALK { l.extend(walk.into_iter().map(Gc::new)); }
    *MADE.borrow_mut() = Some(std::rc::Rc::new(l));
    MADE.borrow().clone()
}
fn key(w: &Worn) -> usize { w.hat.get().ptr() as usize }

pub struct Corpse;
impl Special for Corpse {
    fn draws(&self, w: &Worn) -> bool {
        let Some(front) = w.front() else { return true };
        if w.layer().is_none() { return true; }
        let p = w.player();
        let Some((co, body)) = wear::normal_body(w).filter(|_| !p.is_some_and(|p| p.onLadder())) else {
            // the ghost has no hat, everybody else the picture The Other Roles shows
            if p.is_some_and(now::dead) {
                WAS.borrow_mut().entry(key(w)).or_insert_with(|| Was { size: front.transform().localScale(), place: front.transform().localPosition(), body: 0.0 });
                front.transform().set_localScale(Vector3::ZERO);
            } else { self.leaves(w); }
            wear::show_body(w);
            return true;
        };
        let Some(size) = wear::hide_body(w, co, body) else { return true };
        let was = {
            let mut l = WAS.borrow_mut();
            let was = l.entry(key(w)).or_insert_with(|| Was { size: front.transform().localScale(), place: front.transform().localPosition(), body: 0.0 });
            if was.body == 0.0 { was.body = (body.transform().parent().live().map_or(1.0, |p| p.lossyScale().x) * size.x).abs(); }
            *was
        };
        let Some(l) = pictures() else { return true };
        let step = p.and_then(|p| wear::game_step(p, WALK)).and_then(|i| l.get(i + 1));
        let s = step.unwrap_or(&l[0]).get();
        if !front.sprite().same(s) { front.set_sprite(s); }
        // drawn looking the other way
        let left = body.flipX();
        if front.flipX() == left { front.set_flipX(!left); }
        let t = front.transform();
        let around = t.parent().live().map_or(1.0, |p| p.lossyScale().x.abs());
        let k = if around > 1e-5 { was.body / around } else { 1.0 };
        t.set_localScale(v3(k, k, 1.0));
        let b = body.transform().position();
        t.set_position(v3(b.x + if left { -OFFSET.x } else { OFFSET.x } * was.body, b.y + OFFSET.y * was.body, t.position().z));
        true
    }
    fn leaves(&self, w: &Worn) {
        let was = WAS.borrow_mut().remove(&key(w));
        if let (Some(was), Some(f)) = (was, w.front()) { f.transform().set_localScale(was.size); f.transform().set_localPosition(was.place); }
    }
}
