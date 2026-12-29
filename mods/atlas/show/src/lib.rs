//! Opening films, eject scenes, portraits and the hint which map comes: package `show` of AUFTRAG_ATLAS.md.
//! Other mods with maps of their own use `cinematic::register` (a film before the roles), `map_hint::describe` (what the map picker says) and `engine`
//! (scenes in place of the exile).
use atlas_base::prelude::*;

pub mod cinematic;
mod eject;
pub use common::eject as engine;
pub mod film;
mod gallery;
mod jpeg;
pub mod map_hint;

pub fn start() {
    cinematic::start();
    eject::start();
    gallery::start();
    map_hint::start();
}

/// A plain plate, sized with `size`.
fn quad(parent: GameObject, name: &str, layer: i32, color: Color, order: i32) -> SpriteRenderer {
    let r = place::child(parent, name, layer).add::<SpriteRenderer>();
    r.set_sprite(common::ui::solid());
    r.set_color(color);
    r.set_sortingOrder(order);
    r
}
/// `solid` is one dot, a hundredth of a unit.
fn size(r: SpriteRenderer, w: f32, h: f32) { r.transform().set_localScale(v3(w * 100.0, h * 100.0, 1.0)); }
/// Words in the writing of the game, in lines.
fn text(parent: GameObject, name: &str, layer: i32) -> TextMeshPro {
    let t = place::child(parent, name, layer).add::<TextMeshPro>();
    kit::font(t);
    t.set_enableWordWrapping(true);
    t.set_color(Color::WHITE);
    t.set_text("");
    t
}
