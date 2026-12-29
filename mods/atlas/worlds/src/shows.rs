//! Pictures that are there for a moment: flashes, puffs, sparks. One line starts them, they take themselves away and end with the map.
use atlas_base::prelude::*;
use il2::task;

/// A picture of the task files in the air above the map (1 = as big as in the file at 100 pixels a metre).
pub fn picture(file: &str, at: Vector2, size: f32, color: Color) -> SpriteRenderer { put(art::task(file, 100.0, v2(0.5, 0.5)), at, size, color) }
pub fn put(s: Sprite, at: Vector2, size: f32, color: Color) -> SpriteRenderer {
    let r = place::sprite(place::world(), "Atlas_Fx", place::EFFECTS, s, v3(at.x, at.y, (at.y + 0.36) / 1000.0 - 0.002));
    r.transform().set_localScale(Vector3::ONE * size);
    r.set_color(color);
    r
}
/// `each` sees every one of them in every frame, with the seconds since the start, until `end` is over.
pub fn show(all: &[SpriteRenderer], end: impl Fn() -> f32 + 'static, each: impl Fn(usize, SpriteRenderer, f32) + 'static) {
    let (all, since): (Vec<_>, f32) = (all.iter().map(|r| Gc::new(*r)).collect(), engine::time());
    task::spawn_while(place::active, async move {
        loop {
            let t = engine::time() - since;
            if t >= end() { break; }
            for (i, r) in all.iter().enumerate().filter(|r| r.1.alive()) { each(i, r.get(), t); }
            task::next_frame().await;
        }
        for r in all.iter().filter(|r| r.alive()) { UObject::Destroy(r.gameObject()); }
    });
}
/// Fades away, and trembles upwards if it `rises`.
pub fn fade(r: SpriteRenderer, color: Color, seconds: f32, rises: bool) {
    let at = r.transform().position();
    show(&[r], move || seconds, move |_, r, t| { r.set_color(color.alpha(color.a * (1.0 - t / seconds))); if rises { r.transform().set_position(tremble(at, t, 0.0, t / seconds)); } });
}
pub fn tremble(at: Vector3, t: f32, shift: f32, k: f32) -> Vector3 { v3(at.x + (t * 30.0 + shift).sin() * 0.05, at.y + k * 0.6, at.z) }
