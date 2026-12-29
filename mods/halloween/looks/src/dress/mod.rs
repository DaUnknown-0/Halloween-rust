//! The look of the evening: a meeting by candlelight, a backdrop behind the last screen, the dead as ghosts of their costumes, other words above an
//! eject. Everybody sees it on his own screen only; the host decides whether.
mod endscreen;
mod ghosts;
mod lines;
mod meeting;
use hw_base::prelude::*;
pub use lines::candy_lead;

fn on() -> bool { options::look::ON.bool() && SEASON.host_has() }
pub fn start() { SEASON.info("[Halloween/Look] registered (meeting room, end screen, costume ghosts)."); }

/// Without outline and player colours.
fn plain_material() -> Material {
    static MADE: MainCell<Held<Material>> = MainCell::new(Held::new(Material::NULL));
    MADE.get().live().unwrap_or_else(|| { let m = Material::new(Shader::Find("Sprites/Default")); keep(m); MADE.set(m); m })
}
fn renderer(name: &str, parent: Transform, sprite: Sprite, at: Vector3, layer: i32) -> SpriteRenderer {
    let go = GameObject::named(name);
    go.set_layer(layer);
    go.transform().SetParent_Transform_Boolean(parent, false);
    go.transform().set_localPosition(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(sprite);
    r
}
fn art(folder: &str, file: &str, width: f32, pivot: Vector2) -> Option<Sprite> { SEASON.sprite(&format!("hw2026.{folder}.{file}.png"), width, pivot).live() }

fn reset() { ghosts::reset(); lines::reset(); }
patch_tor! { ROUND = tor::RPCProcedure::M_resetVariables, (); postfix { reset(); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); } }
patch! { ENDED = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix { reset(); } }
