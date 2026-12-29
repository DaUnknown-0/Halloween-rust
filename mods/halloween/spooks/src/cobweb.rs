//! The Cobweb Trap of the Impostors (C# `Cobweb`): a web on the floor, whoever walks in is held for a moment.
use crate::art::{picture, rgb, rgba};
use crate::button::{self, Button, Spec};
use crate::art;
use crate::shared::*;
use hw_base::options::cobweb as o;
use hw_base::MECHANICS;
use season::canvas::Canvas;
use season::dice::Seeded;
use season::{kill_gate, slots};
use tor::CustomButton_ButtonPositions as Grid;

const PLACE: u8 = 8;
const CAUGHT: u8 = 9;
const RADIUS: f32 = 0.42;
const SIZE: f32 = 1.05;
const SLOW: f32 = 0.2;
const ORANGE: Color = rgb(1.0, 0.46, 0.09);

struct Web { owner: u8, slot: u8, at: Vector2, born: f32, root: Held<GameObject>, sprite: Held<SpriteRenderer> }
struct Stuck { player: u8, until: f32, root: Held<GameObject>, sprite: Held<SpriteRenderer> }
struct State { webs: RefCell<Vec<Web>>, stuck: RefCell<Vec<Stuck>>, next_slot: Cell<u8>, caught: Cell<u32>, last: RefCell<String> }
static S: MainCell<State> = MainCell::new(State { webs: RefCell::new(Vec::new()), stuck: RefCell::new(Vec::new()), next_slot: Cell::new(0), caught: Cell::new(0), last: RefCell::new(String::new()) });

fn enabled() -> bool { o::ON.bool() }
fn cooldown() -> f32 { [20.0, 30.0, 45.0, 60.0][o::COOLDOWN.sel().clamp(0, 3) as usize] }
fn hold() -> f32 { [2.0, 3.0, 4.0, 5.0][o::HOLD.sel().clamp(0, 3) as usize] }
fn most() -> usize { (o::PER_IMPOSTOR.sel() + 1).clamp(1, 3) as usize }
fn impostor(p: PlayerControl) -> bool { season::place::impostor(p) }
fn held(player: u8) -> bool { let t = engine::time(); S.stuck.borrow().iter().any(|s| s.player == player && t < s.until) }
fn held_myself() -> bool { !S.stuck.borrow().is_empty() && now::me().is_some_and(|m| held(m.PlayerId())) }

fn floor() -> Sprite { picture("cobweb", "web_floor.png", || draw(rgba(0.93, 0.94, 0.97, 0.9), 2.4, false)) }
fn icon() -> Sprite {
    SEASON.made("cobweb:button", || { let t = draw(rgb(0.95, 0.95, 1.0), 5.0, true).texture(); Some(season::art::cut(t, season::art::whole(t), v2(0.5, 0.5), 230.0)) })
}
fn draw(col: Color, width: f32, is_button: bool) -> Canvas {
    let n = 256.0f32;
    let mut c = Canvas::new(256, 256);
    let (cx, cy) = (n * 0.5, n * 0.5);
    let mut r = n * 0.46;
    let mut rng = Seeded::new(1031);
    if is_button {
        c.disc(cx, cy, n * 0.49, rgb(0.10, 0.06, 0.14));
        c.ring(cx, cy, n * 0.47, n * 0.47, 6.0, ORANGE);
        r = n * 0.40;
    }
    const SPOKES: usize = 11;
    let (mut ang, mut len) = ([0.0f32; SPOKES], [0.0f32; SPOKES]);
    for i in 0..SPOKES {
        ang[i] = (i as f32 + (rng.unit() - 0.5) as f32 * 0.35) / SPOKES as f32 * std::f32::consts::TAU;
        len[i] = r * (0.86 + rng.unit() as f32 * 0.14);
        c.line(cx, cy, cx + ang[i].cos() * len[i], cy + ang[i].sin() * len[i], width, col);
    }
    for ring in 1..=6 {
        let k = ring as f32 / 6.6;
        for i in 0..SPOKES {
            let j = (i + 1) % SPOKES;
            let a = v2(ang[i].cos(), ang[i].sin()) * (len[i] * k);
            let b = v2(ang[j].cos(), ang[j].sin()) * (len[j] * k);
            let mid = (a + b) * (0.5 * 0.93);
            c.line(cx + a.x, cy + a.y, cx + mid.x, cy + mid.y, width * 0.8, col);
            c.line(cx + mid.x, cy + mid.y, cx + b.x, cy + b.y, width * 0.8, col);
        }
    }
    if is_button {
        let body = rgb(0.08, 0.05, 0.1);
        for i in 0..4 {
            let a = 0.5 + i as f32 * 0.33;
            for side in [1.0f32, -1.0] {
                c.line(cx, cy, cx + side * a.cos() * 34.0, cy + a.sin() * 30.0, 5.0, body);
                c.line(cx, cy, cx + side * a.cos() * 30.0, cy - a.sin() * 26.0, 5.0, body);
            }
        }
        c.ellipse(cx, cy - 8.0, 20.0, 24.0, body);
        c.disc(cx, cy + 18.0, 13.0, body);
        c.disc(cx - 5.0, cy + 21.0, 3.0, ORANGE);
        c.disc(cx + 5.0, cy + 21.0, 3.0, ORANGE);
    }
    c
}

fn world_sprite(name: &str, s: Sprite) -> (GameObject, SpriteRenderer) {
    let go = GameObject::named(name);
    go.set_layer(11);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    (go, r)
}
fn destroy(o: &Held<GameObject>) { if let Some(g) = o.get().live() { UObject::Destroy(g); } }
fn apply_place(owner: u8, slot: u8, at: Vector2) {
    while S.webs.borrow().iter().filter(|w| w.owner == owner).count() >= most() {
        let i = S.webs.borrow().iter().position(|w| w.owner == owner);
        let Some(i) = i else { break };
        let old = S.webs.borrow_mut().remove(i);
        destroy(&old.root);
    }
    let (go, r) = world_sprite(&format!("Cobweb_{owner}_{slot}"), floor());
    go.transform().set_position(v3(at.x, at.y, (at.y + 0.6) / 1000.0 + 0.001));
    go.transform().set_localScale(Vector3::ONE * 0.1);
    S.webs.borrow_mut().push(Web { owner, slot, at, born: engine::time(), root: Held::new(go), sprite: Held::new(r) });
    SEASON.info(format!("[Halloween/Cobweb] web {owner}/{slot} at {:.2},{:.2} ({} on the map)", at.x, at.y, S.webs.borrow().len()));
}
fn apply_caught(owner: u8, slot: u8, victim: u8) {
    let i = S.webs.borrow().iter().position(|w| w.owner == owner && w.slot == slot);
    let Some(i) = i else { return };
    let web = S.webs.borrow_mut().remove(i);
    destroy(&web.root);
    let (go, r) = world_sprite(&format!("CobwebStuck_{victim}"), floor());
    S.stuck.borrow_mut().retain(|s| { if s.player == victim { destroy(&s.root); false } else { true } });
    S.stuck.borrow_mut().push(Stuck { player: victim, until: engine::time() + hold(), root: Held::new(go), sprite: Held::new(r) });
    S.caught.set(S.caught.get() + 1);
    let line = format!("{} in web {owner}/{slot} at {:.2},{:.2} for {:.0} s", now::player(victim).map_or_else(|| victim.to_string(), common::people::name), web.at.x, web.at.y, hold());
    SEASON.info(format!("[Halloween/Cobweb] caught: {line}"));
    *S.last.borrow_mut() = line;
}
fn place_mine() {
    let Some(me) = now::me() else { return };
    if !enabled() || !impostor(me) { return; }
    let slot = (S.next_slot.get() + 1) % 250;
    S.next_slot.set(slot);
    let (owner, at) = (me.PlayerId(), me.GetTruePosition());
    apply_place(owner, slot, at);
    MECHANICS.send(PLACE, |w| { w.Write_Byte(owner); w.Write_Byte(slot); w.Write_Single(at.x); w.Write_Single(at.y); });
}
fn check_my_catch() {
    let Some(me) = now::me() else { return };
    if !common::net::alive(me) || me.inVent() || impostor(me) || held_myself() || crate::omens::in_meeting() { return; }
    let feet = me.GetTruePosition();
    let t = engine::time();
    let hit = S.webs.borrow().iter().find(|w| t - w.born >= 0.6 && (feet - w.at).sqr_magnitude() <= RADIUS * RADIUS).map(|w| (w.owner, w.slot));
    let Some((owner, slot)) = hit else { return };
    let id = me.PlayerId();
    apply_caught(owner, slot, id);
    MECHANICS.send(CAUGHT, |w| { w.Write_Byte(owner); w.Write_Byte(slot); w.Write_Byte(id); });
}
every_frame! { TICK; while { !S.webs.borrow().is_empty() || !S.stuck.borrow().is_empty() } { tick() } }
fn tick() {
    if crate::omens::in_meeting() || !season::place::in_round() { return reset(); }
    let t = engine::time();
    for w in S.webs.borrow().iter() {
        let (Some(go), Some(r)) = (w.root.get().live(), w.sprite.get().live()) else { continue };
        let k = ((t - w.born) / 0.6).clamp(0.0, 1.0);
        go.transform().set_localScale(Vector3::ONE * (SIZE * art::lerp(0.1, 1.0, k * k * (3.0 - 2.0 * k))));
        r.set_color(Color::WHITE.alpha(0.75 * k));
    }
    check_my_catch();
    S.stuck.borrow_mut().retain(|s| {
        let (p, go, r) = (now::player(s.player), s.root.get().live(), s.sprite.get().live());
        let (Some(p), Some(go), Some(r)) = (p, go, r) else { destroy(&s.root); return false };
        if t >= s.until { destroy(&s.root); return false; }
        let at = p.GetTruePosition() + v2(0.0, 0.35);
        go.transform().set_position(v3(at.x, at.y, p.transform().position().z - 0.005));
        go.transform().set_localScale(Vector3::ONE * (0.85 * (1.0 + 0.04 * (t * 9.0).sin())));
        r.set_color(Color::WHITE.alpha(0.85 * ((s.until - t) / 0.8).clamp(0.0, 1.0)));
        let show = p.Visible() && !p.inVent();
        if go.activeSelf() != show { go.SetActive(show); }
        true
    });
}
fn reset() {
    for w in S.webs.take() { destroy(&w.root); }
    for s in S.stuck.take() { destroy(&s.root); }
}

pub(crate) fn start() {
    MECHANICS.on(PLACE, |_, r, from| {
        let (owner, slot) = (r.ReadByte(), r.ReadByte());
        let at = v2(r.ReadSingle(), r.ReadSingle());
        if !at.x.is_finite() || !at.y.is_finite() || !enabled() { return; }
        if !from.alive() || from.PlayerId() != owner || !impostor(from) || !kill_gate::near(from, at, 1.0) {
            SEASON.warn(format!("[Halloween/Cobweb] web of {owner} ignored."));
            return;
        }
        apply_place(owner, slot, at);
    });
    MECHANICS.on(CAUGHT, |_, r, from| {
        let (owner, slot, victim) = (r.ReadByte(), r.ReadByte(), r.ReadByte());
        if from.alive() && from.PlayerId() == victim { apply_caught(owner, slot, victim) }
    });
    BUTTON.open();
}

static BUTTON: Button = Button::new(Spec {
    click: || { place_mine(); BUTTON.restart(); },
    shown: || enabled() && now::me().is_some_and(impostor) && !now::i_am_dead(),
    usable: || button::i_can_move() && now::me().is_some_and(|p| !p.inVent()),
    meeting: || BUTTON.restart(),
    icon, at: Grid::lowerRowCenter, key: KeyCode::C, text: || "WEB",
    cooldown, first: || 10.0,
});
patch! { USES = HudManager::M_Update, (this: HudManager); while { o::ON.bool() } postfix {
    BUTTON.with(|b| { b.set_MaxTimer(cooldown()); slots::place(b); });
} }
patch! { SLOWED = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); while { !S.stuck.borrow().is_empty() } postfix {
    if this.myPlayer().live().is_some_and(|p| now::me().is_some_and(|m| m.same(p))) && held_myself() {
        if let Some(body) = this.body().live() { body.set_velocity(body.velocity() * SLOW); }
    }
} }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { reset() } }

il2::on_test! {
    // hweb: state | hweb place (as the button) | hweb at <x> <y> [owner] (a web of somebody else)
    "hweb" => |a| {
        match a.first() {
            Some(x) if *x == "place" => place_mine(),
            Some(x) if *x == "at" => {
                let n = |i: usize| a.get(i).and_then(|x| x.parse::<f32>().ok());
                if let (Some(x), Some(y)) = (n(1), n(2)) { let slot = (S.next_slot.get() + 1) % 250; S.next_slot.set(slot); apply_place(n(3).map_or(99, |v| v as u8), slot, v2(x, y)); }
            }
            _ => {}
        }
        format!("on {} webs {} stuck {} held {} caught {} '{}'", enabled(), S.webs.borrow().len(), S.stuck.borrow().len(), held_myself(), S.caught.get(), S.last.borrow())
    };
}
