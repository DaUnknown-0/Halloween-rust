//! What a ray or a circle meets on its way. `Physics2D.RaycastAll` and `CircleCastAll` with a length and a mask are not part
//! of the game's own code, so this calls the engine, as the interop of C# does.
use crate::shared::*;

il2::icall! { fn rays(scene: *const i32, from: *const Vector2, way: *const Vector2, len: f32, filter: *const ContactFilter2D) -> Arr<RaycastHit2D> = "UnityEngine.Physics2D::RaycastAll_Internal_Injected" }
il2::icall! { fn circles(scene: *const i32, from: *const Vector2, r: f32, way: *const Vector2, len: f32, filter: *const ContactFilter2D) -> Arr<RaycastHit2D> = "UnityEngine.Physics2D::CircleCastAll_Internal_Injected" }
il2::icall! { fn circle(scene: *const i32, from: *const Vector2, r: f32, way: *const Vector2, len: f32, filter: *const ContactFilter2D, hit: *mut RaycastHit2D) = "UnityEngine.PhysicsScene2D::CircleCast_Internal_Injected" }
il2::icall! { fn object(id: i32) -> Obj = "UnityEngine.Object::FindObjectFromInstanceID" }

/// Solid things of these layers, no triggers.
fn solid(mask: i32) -> ContactFilter2D {
    ContactFilter2D { useTriggers: false, useLayerMask: true, useDepth: false, useOutsideDepth: false, useNormalAngle: false, useOutsideNormalAngle: false, layerMask: LayerMask { m_Mask: mask }, minDepth: 0.0, maxDepth: 0.0, minNormalAngle: 0.0, maxNormalAngle: 0.0 }
}
pub(crate) fn collider(hit: &RaycastHit2D) -> Collider2D { if hit.m_Collider == 0 { Collider2D::NULL } else { object(hit.m_Collider).cast() } }
/// Everything solid on the way of a ray, the nearest first.
pub(crate) fn ray(from: Vector2, way: Vector2, len: f32, mask: i32) -> Arr<RaycastHit2D> { rays(&0, &from, &way, len, &solid(mask)) }
/// The nearest solid thing on the way of a circle.
pub(crate) fn first_circle(from: Vector2, r: f32, way: Vector2, len: f32, mask: i32) -> Option<RaycastHit2D> {
    let mut hit = RaycastHit2D { m_Centroid: Vector2::ZERO, m_Point: Vector2::ZERO, m_Normal: Vector2::ZERO, m_Distance: 0.0, m_Fraction: 0.0, m_Collider: 0 };
    circle(&0, &from, r, &way, len, &solid(mask), &mut hit);
    (hit.m_Collider != 0).then_some(hit)
}
/// Everything solid on the way of a circle.
pub(crate) fn circle_all(from: Vector2, r: f32, way: Vector2, len: f32, mask: i32) -> Arr<RaycastHit2D> { circles(&0, &from, r, &way, len, &solid(mask)) }
