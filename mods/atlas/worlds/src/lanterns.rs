//! Forest: lanterns beside the paths. Everybody can light one, whoever stands in its light sees further, also while the lights are out. Impostors snuff them.
use crate::air::{self, Dice};
use crate::birds::WINGS as OFF;
use atlas_base::prelude::*;
use uses::Spot;

const OP: u8 = 26;
const REQUEST: u8 = 0;
const STATE: u8 = 1;
const REACH: f32 = 1.0;
const LIGHT: f32 = 3.0;
const BURNS: f32 = 90.0;
static ON: Cue = Cue::stored(&maps::STORE, "sfx_pop");
struct Lantern { at: Vector2, lit: Cell<bool>, until: Cell<f32>, glass: Gc<SpriteRenderer>, glow: Gc<SpriteRenderer>, seed: f32, spot: Spot, left: Cell<i32> }
static ALL: MainCell<RefCell<Vec<Lantern>>> = MainCell::new(RefCell::new(Vec::new()));
static F: Feature = Feature::new("lanterns", |d| d.key == "wald" && options::lanterns(), built, || ALL.borrow_mut().clear());
pub fn start() {
    place::add(&F);
    rpc::register(OP, |r, from| match r.ReadByte() {
        REQUEST if rpc::to_host() => asked(from, r.ReadByte(), r.ReadBoolean()),
        STATE if rpc::from_host(from) => show(r.ReadByte(), r.ReadBoolean(), r.ReadByte()),
        _ => (),
    });
}

/// Beside the path, on the side the dice say. The trees fall into the middle.
pub fn beside(t: &atlas_base::map::Tree, dice: &mut Dice, edge: f32) -> Vector2 {
    let side = if t.horizontal { v2(0.0, 1.0) } else { v2(1.0, 0.0) };
    let side = if dice.unit() < 0.5 { side * -1.0 } else { side };
    t.at + side * (t.len * 0.5 - edge).max(0.6)
}
fn built() {
    for c in [&ON, &OFF] { c.warm(); }
    let holder = air::group("Atlas_Lanterns", place::SHORT);
    let mut dice = Dice::new(2612);
    let part = |name: &str, s: Sprite, at: Vector3| place::sprite(holder, &format!("Atlas_Lantern_{name}"), place::SHORT, s, at);
    let l = place::map().trees.iter().skip(1).step_by(2).take(8).enumerate().map(|(k, t)| {
        let p = beside(t, &mut dice, 0.7);
        place::mask(part(&format!("Post_{k}"), post(), v3(p.x, p.y, p.y / 1000.0 - 0.01)));
        let glass = part(&format!("Glass_{k}"), glass(), v3(p.x + 0.275, p.y + 1.28, p.y / 1000.0 - 0.02));
        place::mask(glass);
        let glow = part(&format!("Glow_{k}"), glow(), v3(p.x + 0.275, p.y + 1.28, -4.0));
        glow.set_sortingOrder(25);
        glow.transform().set_localScale(Vector3::ONE * (LIGHT * 2.0));
        let spot = uses::spot(p, REACH, "LIGHT", "", move || press(k as u8)).drawn(icon);
        let l = Lantern { at: p, lit: Cell::new(false), until: Cell::new(0.0), glass: Gc::new(glass), glow: Gc::new(glow), seed: dice.range(0.0, 10.0), spot, left: Cell::new(-1) };
        l.dress();
        l
    }).collect();
    *ALL.borrow_mut() = l;
}
impl Lantern {
    fn dress(&self) {
        let lit = self.lit.get();
        if self.glass.alive() { self.glass.set_color(if lit { Color::rgb(1.0, 0.85, 0.45) } else { Color::rgb(0.32, 0.34, 0.38) }); }
        if self.glow.alive() { self.glow.set_enabled(lit); }
        self.left.set(-1);
    }
    /// What the use button says to me.
    fn offer(&self, now: f32) {
        if !self.spot.within() { return; }
        let snuff = self.lit.get() && now::my_data().is_some_and(impostor);
        let left = if !self.lit.get() { -2 } else if snuff { -3 } else { (self.until.get() - now).ceil().max(0.0) as i32 };
        if self.left.replace(left) == left { return; }
        self.spot.ready(left < 0);
        self.spot.label(&match left { -2 => "LIGHT".into(), -3 => "SNUFF".into(), n => format!("LIT {n}") });
    }
}
fn impostor(d: NetworkedPlayerInfo) -> bool { d.Role().live().is_some_and(|r| r.IsImpostor()) }
fn press(i: u8) {
    let Some(light) = ALL.borrow().get(i as usize).map(|l| !l.lit.get()) else { return };
    if now::am_host() { if let Some(me) = now::me() { asked(me, i, light); } } else { rpc::send(OP, |w| { w.Write_Byte(REQUEST); w.Write_Byte(i); w.Write(light); }); }
}
/// Host.
fn asked(from: PlayerControl, i: u8, light: bool) {
    let may = ALL.borrow().get(i as usize).is_some_and(|l| l.lit.get() != light && uses::host_near(from, l.at, REACH));
    if F.live() && may && !now::meeting() && (light || now::data(from).is_some_and(impostor)) { tell(i, light); }
}
fn tell(i: u8, lit: bool) {
    let seconds = if lit { BURNS as u8 } else { 0 };
    rpc::send(OP, |w| { w.Write_Byte(STATE); w.Write_Byte(i); w.Write(lit); w.Write_Byte(seconds); });
    show(i, lit, seconds);
}
fn show(i: u8, lit: bool, seconds: u8) {
    let all = ALL.borrow();
    let Some(l) = all.get(i as usize) else { return };
    l.until.set(engine::time() + seconds as f32);
    if l.lit.replace(lit) == lit { return; }
    l.dress();
    TICK.wake();
    if frame::me().is_some_and(|m| (m.at - l.at).sqr_magnitude() < 144.0) { (if lit { &ON } else { &OFF }).play(air::volume(l.at, 0.25, 0.05, 12.0)); }
}
// In every frame only while one is lit
every_frame! { TICK @8; while { F.live() } {
    let (now, dt, meeting) = (engine::time(), engine::delta_time(), frame::meeting());
    let mut out = None;
    for (i, l) in ALL.borrow().iter().enumerate() {
        l.offer(now);
        if !l.lit.get() { continue; }
        stay();
        // the oil lasts while everybody talks
        if meeting { l.until.set(l.until.get() + dt); }
        let left = l.until.get() - now;
        if left <= 0.0 { out = Some(i as u8); }
        if !l.glow.alive() || !air::on_screen(l.at, LIGHT) { continue; }
        let weak = left < 10.0 && (now * 3.1 + l.seed).fract() < 0.25;
        let f = 0.85 + 0.1 * (now * 9.0 + l.seed).sin() + 0.05 * (now * 23.0 + l.seed * 3.0).sin();
        l.glow.set_color(Color::new(1.0, 0.74, 0.32, 0.62 * f * if weak { 0.45 } else { 1.0 }));
    }
    if let Some(i) = out.filter(|_| now::am_host()) { tell(i, false); }
} }
// After everything else that changes how far one sees
patch! { SIGHT = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (radius: f32); while { F.live() } postfix @LOW {
    let all = ALL.borrow();
    if !all.iter().any(|l| l.lit.get()) { return; }
    let Some(me) = frame::me().filter(|m| !m.dead) else { return };
    if all.iter().any(|l| l.lit.get() && (me.at - l.at).sqr_magnitude() < LIGHT * LIGHT) { radius = (radius * 1.3).max(2.5); }
} }

fn post() -> Sprite {
    air::drawn(20, 40, 112, v2(0.3, 0.03), 60.0, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let within = |a: i32, b: i32, c: i32, d: i32| x >= a && x <= b && y >= c && y <= d;
        let (pole, arm, foot) = (within(9, 15, 2, 104), within(9, 33, 98, 103), within(5, 19, 0, 5));
        if within(27, 29, 93, 98) || (within(22, 35, 64, 96) && !within(24, 33, 67, 92)) { return Color::rgb(0.157, 0.141, 0.133); }
        if !(pole || arm || foot) { return Color::CLEAR; }
        if (pole && (x == 9 || x == 15)) || (arm && (y == 98 || y == 103)) || (foot && (y == 0 || x == 5 || x == 19)) { return Color::rgb(0.149, 0.102, 0.071); }
        let g = 0.85 + 0.15 * (y as f32 * 0.9 + x as f32 * 0.4).sin();
        Color::rgb(0.463 * g, 0.322 * g, 0.204 * g)
    })
}
fn glass() -> Sprite {
    air::drawn(21, 18, 24, v2(0.5, 0.5), 60.0, |x, y| {
        let (x, y) = (x as i32, y as i32);
        if y >= 19 && (x as f32 - 8.5).abs() <= (24 - y) as f32 * 1.8 { return Color::rgb(0.176, 0.157, 0.149); }
        if !(2..=15).contains(&x) || !(2..=18).contains(&y) { return Color::CLEAR; }
        if matches!(x, 2 | 15 | 8 | 9) || matches!(y, 2 | 18) { Color::rgb(0.216, 0.196, 0.18) } else { Color::WHITE.alpha(0.92) }
    })
}
fn glow() -> Sprite {
    air::drawn(22, 64, 64, v2(0.5, 0.5), 64.0, |x, y| { let d = (x - 32.0).hypot(y - 32.0) / 32.0; Color::WHITE.alpha((1.0 - d).max(0.0).powf(1.5) * 0.8 + 0.2 * (1.0 - d / 0.12).max(0.0)) })
}
il2::on_test! {
    // `do tormods lantern 0`: puts the player beside it
    "lantern" => |a| {
        let all = ALL.borrow();
        if let (Some(l), Some(me)) = (a.first().and_then(|n| n.parse::<usize>().ok()).and_then(|n| all.get(n)), now::me()) { me.NetTransform().RpcSnapTo(l.at + v2(0.3, place::feet() - 0.4)); }
        all.iter().map(|l| format!("{:.2}/{:.2} {}", l.at.x, l.at.y, if l.lit.get() { "lit" } else { "dark" })).collect::<Vec<_>>().join(", ")
    };
}
/// For the use button: a lantern with a dark rim.
fn icon(width: f32) -> Sprite {
    air::drawn(23, 128, 128, v2(0.5, 0.5), 128.0 / width, |x, y| {
        let solid = |x: f32, y: f32| ((x - 64.0).hypot(y - 114.0) - 8.0).abs() < 3.0 || ((92.0..=106.0).contains(&y) && (x - 64.0).abs() <= (106.0 - y) * 2.2 + 6.0)
            || ((38.0..=90.0).contains(&x) && (28.0..=94.0).contains(&y)) || ((32.0..=96.0).contains(&x) && (18.0..=28.0).contains(&y));
        if (46.0..=82.0).contains(&x) && (36.0..=86.0).contains(&y) && (x - 64.0).abs() > 2.5 {
            let k = 1.0 - (x - 64.0).hypot(y - 58.0) / 34.0;
            return Color::rgb(1.0, 0.745 + 0.235 * k, 0.314 + 0.353 * k);
        }
        if solid(x, y) { return Color::rgb(0.204, 0.173, 0.157); }
        let near = [-4.0, 0.0, 4.0].iter().any(|a| [-4.0, 0.0, 4.0].iter().any(|b| solid(x + a, y + b)));
        if near { Color::rgb(0.059, 0.047, 0.047) } else { Color::CLEAR }
    })
}
