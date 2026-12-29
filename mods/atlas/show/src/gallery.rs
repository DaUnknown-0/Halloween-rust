//! Museum: the eyes of the portrait on the easel follow whoever walks by.
use atlas_base::prelude::*;

const EYES: [Vector2; 2] = [v2(-8.077, 7.708), v2(-7.923, 7.708)];
/// How far the pupils may go.
const REACH: Vector2 = v2(0.056 * 0.55, 0.041 * 0.55);
const FOOT: f32 = 7.0;
const FOLLOW: f32 = 7.0;
const RANGE: f32 = 14.0;
struct Eyes { pupils: [(Gc<Transform>, Gc<SpriteRenderer>); 2], easel: Gc<SpriteRenderer>, z: f32, look: Vector2, shown: Vector2, alpha: f32 }
static S: MainCell<RefCell<Option<Eyes>>> = MainCell::new(RefCell::new(None));
static F: Feature = Feature::new("gallery", |d| d.key == "museum", built, || { S.take(); });
pub fn start() { place::add(&F) }
fn built() {
    let pupil = art::task("task_museum_pupil.png", 160.0, v2(0.5, 0.5));
    if !pupil.alive() { return; }
    let easel = place::root().all_in_children::<SpriteRenderer>(true).iter().find(|r| r.alive() && r.name().to_string().starts_with("Prop_staffelei_")).unwrap_or(SpriteRenderer::NULL);
    let z = if easel.alive() { easel.transform().position().z } else { place::depth(FOOT) } - 0.0001;
    let world = place::world();
    let pupils = [0, 1].map(|i| {
        let r = place::sprite(world, &format!("Atlas_Gallery_Pupil_{i}"), place::SHORT, pupil, EYES[i].xy0().with_z(z));
        place::unscale(r.transform(), world.transform());
        place::mask(r);
        (Gc::new(r.transform()), Gc::new(r))
    });
    info!("[Atlas/Gallery] easel {}", if easel.alive() { "found" } else { "missing" });
    *S.borrow_mut() = Some(Eyes { pupils, easel: Gc::new(easel), z, look: Vector2::ZERO, shown: Vector2::ZERO, alpha: -1.0 });
}
/// Where they look when somebody stands there: 1 is the edge of the eye.
fn towards(me: Vector2) -> Vector2 {
    let d = me + v2(0.0, 0.5) - (EYES[0] + EYES[1]) * 0.5;
    let l = d.magnitude();
    if l < RANGE && l > 1e-5 { d * ((l / 1.5).min(1.0) / l) } else { Vector2::ZERO }
}
every_frame! { LOOK @8; while { F.live() } {
    let mut l = S.borrow_mut();
    let Some(e) = l.as_mut().filter(|e| e.pupils.iter().all(|p| p.1.alive())) else { return };
    let to = frame::me().map_or(Vector2::ZERO, |m| towards(m.at));
    e.look = e.look + (to - e.look) * (engine::delta_time() * FOLLOW).min(1.0);
    // the easel fades when somebody walks behind it
    let alpha = if e.easel.alive() { e.easel.color().a } else { 1.0 };
    if alpha == e.alpha && (e.look.x - e.shown.x).abs() < 0.002 && (e.look.y - e.shown.y).abs() < 0.002 { return; }
    stay();
    (e.shown, e.alpha) = (e.look, alpha);
    for ((t, r), eye) in e.pupils.iter().zip(EYES) { t.set_position(v3(eye.x + e.look.x * REACH.x, eye.y + e.look.y * REACH.y, e.z)); r.set_color(Color::WHITE.alpha(alpha)); }
} }

il2::on_test! { "gallery" => |_| S.borrow().as_ref().map_or("nothing".into(), |e| format!("look {:.2} {:.2} alpha {:.2} easel {}", e.look.x, e.look.y, e.alpha, e.easel.alive())); }

#[cfg(test)]
mod tests {
    #[test]
    fn eyes() {
        let l = |x, y| super::towards(super::v2(x, y));
        assert!(l(-6.0, 7.208).x > 0.99 && l(-10.0, 7.208).x < -0.99 && (l(-8.0, 6.0).y + 1.0).abs() < 0.2);
        assert_eq!(l(20.0, 7.0), super::Vector2::ZERO);
    }
}
