//! Forest: rain, fog and storm come and go, the host rolls them. Fog and storm shorten the sight, lightning strikes and sometimes fells a tree.
use crate::between::{set_weather, weather, Weather};
use crate::{air, ambience, dusk, trees};
use atlas_base::{peers, prelude::*};

const WEATHER: u8 = 1;
const STRIKE: u8 = 2;
/// Rain falls so fast, in metres a second.
const FALL: f32 = 14.0;
/// The rain hangs on three curtains that fall one after the other; whichever has left the screen goes up again.
const CURTAINS: usize = 3;
const DROPS: usize = 35;
struct Curtain { t: Gc<Transform>, y: Cell<f32>, drops: Vec<Gc<SpriteRenderer>> }
/// What hangs before the camera.
struct Screen { root: Gc<GameObject>, tint: Gc<SpriteRenderer>, flash: Gc<SpriteRenderer>, rain: Gc<GameObject>, curtains: Vec<Curtain>, half: Cell<Vector2>, look: Cell<i32>, tilt: Cell<f32> }
struct State { until: Cell<f32>, strike: Cell<f32>, screen: RefCell<Option<Screen>>, tint: Cell<Color>, shown: Cell<Color>, flash: Cell<f32>, wet: Cell<f32>, bolt: Held<LineRenderer>, bolt_left: Cell<f32>, last: Cell<f32> }
static S: MainCell<State> = MainCell::new(State {
    until: Cell::new(0.0), strike: Cell::new(0.0), screen: RefCell::new(None), tint: Cell::new(Color::CLEAR), shown: Cell::new(Color::CLEAR), flash: Cell::new(0.0), wet: Cell::new(0.0), bolt: Held::new(LineRenderer::NULL), bolt_left: Cell::new(0.0), last: Cell::new(0.0),
});
static F: Feature = Feature::new("weather", |d| d.key == "wald", || S.until.set(engine::time() + air::any(40.0, 70.0)), || {
    set_weather(Weather::Clear);
    if let Some(s) = S.screen.take() { if s.root.alive() { UObject::Destroy(s.root.get()); } }
    for c in [&S.tint, &S.shown] { c.set(Color::CLEAR); }
    for c in [&S.flash, &S.wet, &S.bolt_left] { c.set(0.0); }
    S.bolt.set(LineRenderer::NULL);
}).sees(|_| match weather() { Weather::Fog => 0.65, Weather::Storm => 0.85, _ => 1.0 });
pub fn start() {
    place::add(&F);
    rpc::register(WEATHER, |r, from| if F.live() && rpc::from_host(from) { change(of(r.ReadByte())); });
    rpc::register(STRIKE, |r, from| if F.live() && rpc::from_host(from) { let (x, y) = (r.ReadInt16(), r.ReadInt16()); strike(v2(x as f32 / 100.0, y as f32 / 100.0)); });
    peers::on_arrival(|| if F.live() && now::am_host() && weather() != Weather::Clear { tell(weather()); });
}
fn of(b: u8) -> Weather { match b { 1 => Weather::Rain, 2 => Weather::Fog, 3 => Weather::Storm, _ => Weather::Clear } }
fn change(w: Weather) { if w != weather() { info!("[Atlas/World] weather: {w:?}"); } set_weather(w); }
fn tell(w: Weather) { rpc::send(WEATHER, |m| m.Write_Byte(w as u8)); }

/// What comes after this weather, and for how long. `r`: 0 to 1.
fn next(now: Weather, r: f32) -> (Weather, (f32, f32)) {
    if now != Weather::Clear { return (Weather::Clear, (45.0, 90.0)); }
    if r < 0.45 { (Weather::Rain, (35.0, 60.0)) } else if r < 0.75 { (Weather::Fog, (35.0, 60.0)) } else { (Weather::Storm, (30.0, 50.0)) }
}
every_frame! { HOST @8; while { F.live() && now::am_host() } {
    let now = engine::time();
    if frame::meeting() { return; }
    if now >= S.until.get() {
        let (w, time) = next(weather(), Random::value());
        S.until.set(now + air::any(time.0, time.1));
        S.strike.set(now + air::any(4.0, 8.0));
        change(w);
        tell(w);
    }
    if weather() != Weather::Storm || now < S.strike.get() { return; }
    S.strike.set(now + air::any(7.0, 13.0));
    let d = place::map();
    let Some(room) = d.rooms.get(Random::Range_Int32_Int32(0, d.rooms.len() as i32) as usize).filter(|r| !r.area.is_empty()) else { return };
    let at = room.area.iter().fold(Vector2::ZERO, |s, p| s + *p) * (1.0 / room.area.len() as f32) + Random::insideUnitCircle() * 2.0;
    strike(at);
    rpc::send(STRIKE, |m| for v in [at.x, at.y] { m.Write_UInt16((v * 100.0) as i16 as u16); });
    trees::by_lightning();
} }

// ---------------------------------------------------------------------------------------------- lightning

fn strike(at: Vector2) {
    S.flash.set(1.0);
    TICK.wake();
    ambience::thunder(at);
    let b = S.bolt.get().live().unwrap_or_else(|| {
        let b = place::child(place::world(), "Atlas_Bolt", place::EFFECTS).add::<LineRenderer>();
        b.set_useWorldSpace(true);
        b.set_positionCount(9);
        b.set_sharedMaterial(place::keep(Material::new(Shader::Find("Sprites/Default"))));
        b.set_startWidth(0.12);
        b.set_endWidth(0.05);
        S.bolt.set(b);
        b
    });
    let top = at + v2(air::any(-1.5, 1.5), 9.0);
    for i in 0..9 {
        let p = Vector2::lerp(top, at, i as f32 / 8.0) + if (1..8).contains(&i) { v2(air::any(-0.6, 0.6), 0.0) } else { Vector2::ZERO };
        b.SetPosition(i, p.xy0().with_z(-3.0));
    }
    S.bolt_left.set(0.35);
    b.gameObject().SetActive(true);
    if !air::on_screen(at, 2.0) { return; }
    for _ in 0..5 {
        let p = at + v2(air::any(-0.4, 0.4), air::any(-0.2, 0.4));
        let r = place::sprite(place::world(), "spark", place::EFFECTS, art::task("task_flame.png", 100.0, v2(0.5, 0.1)), p.xy0().with_z(-2.0));
        r.transform().set_localScale(Vector3::ONE * air::any(0.25, 0.45));
        UObject::Destroy_Object_Single(r.gameObject(), air::any(0.4, 0.9));
    }
}

// ---------------------------------------------------------------------------------------------- the screen

fn hang() -> Option<Screen> {
    let c = Camera(engine::main_camera().0).live()?;
    let root = place::child(c.gameObject(), "Atlas_WeatherScreen", place::UI);
    root.transform().set_localPosition(v3(0.0, 0.0, -30.0));
    let part = |of: GameObject, name: &str, s: Sprite, z: f32| { let r = place::child(of, name, place::UI).add::<SpriteRenderer>(); r.set_sprite(s); r.transform().set_localPosition(v3(0.0, 0.0, z)); r };
    let (tint, flash) = (part(root, "tint", air::white(), 0.0), part(root, "flash", air::white(), -0.02));
    tint.set_color(Color::CLEAR);
    flash.set_enabled(false);
    let rain = place::child(root, "rain", place::UI);
    let drop = art::task("task_raindrop.png", 100.0, v2(0.5, 0.5));
    let curtains = (0..CURTAINS).map(|i| {
        let o = place::child(rain, &format!("curtain_{i}"), place::UI);
        Curtain { t: Gc::new(o.transform()), y: Cell::new(0.0), drops: (0..DROPS).map(|_| Gc::new(part(o, "drop", drop, 0.0))).collect() }
    }).collect();
    rain.SetActive(false);
    Some(Screen { root: Gc::new(root), tint: Gc::new(tint), flash: Gc::new(flash), rain: Gc::new(rain), curtains, half: Cell::new(Vector2::ZERO), look: Cell::new(0), tilt: Cell::new(0.0) })
}
impl Screen {
    /// How high one curtain is: two of them cover the screen.
    fn high(&self) -> f32 { self.half.get().y + 0.5 }
    /// As big as the camera sees now: it zooms out on the raised hide.
    fn fit(&self) {
        let n = engine::frame_count();
        if (0..20).contains(&(n - self.look.get())) && self.half.get().y > 0.0 { return; }
        let k = self.root.transform().lossyScale().y.max(0.01);
        self.look.set(n);
        let (h, w) = engine::camera_half();
        let half = v2(w / k, h / k);
        if (half - self.half.get()).sqr_magnitude() < 1e-4 { return; }
        self.half.set(half);
        for r in [&self.tint, &self.flash] { r.transform().set_localScale(v3((half.x * 2.3).max(30.0), (half.y * 2.3).max(20.0), 1.0)); }
        for (i, c) in self.curtains.iter().enumerate() { c.y.set(-half.y - 0.5 + i as f32 * self.high()); self.scatter(c); }
    }
    /// New places for its drops. It drifts to the left while it falls, so it begins further to the right.
    fn scatter(&self, c: &Curtain) {
        let (w, high) = (self.half.get().x + 1.0, self.high());
        for d in c.drops.iter().filter(|d| d.alive()) {
            let t = d.transform();
            t.set_localPosition(v3(air::any(-w, w + self.tilt.get() * CURTAINS as f32 * high / FALL), air::any(0.0, high), 0.0));
            t.set_localScale(Vector3::ONE * air::any(0.5, 0.9));
        }
    }
    fn fall(&self, dt: f32) {
        let (high, bottom) = (self.high(), -self.half.get().y - 0.5);
        for c in &self.curtains {
            c.y.set(c.y.get() - FALL * dt);
            if c.y.get() + high < bottom { c.y.set((c.y.get() + CURTAINS as f32 * high).max(bottom)); self.scatter(c); }
            c.t.set_localPosition(v3(drift(c.y.get(), -bottom, self.tilt.get()), c.y.get(), -0.01));
        }
    }
    /// Another weather: more or less drops, more or less tilted.
    fn dress(&self, storm: bool) {
        let tilt = if storm { 4.0 } else { 1.8 };
        if self.tilt.replace(tilt) == tilt { return; }
        let turn = Quaternion::euler_z(f32::atan2(tilt, FALL).to_degrees());
        for c in &self.curtains { for (i, d) in c.drops.iter().enumerate().filter(|d| d.1.alive()) { d.transform().set_localRotation(turn); d.set_enabled(storm || i < DROPS * 2 / 3); } self.scatter(c); }
    }
}
/// How far to the left a curtain is at height `y`; it was in the middle at the upper edge.
fn drift(y: f32, top: f32, tilt: f32) -> f32 { (y - top).min(0.0) * tilt / FALL }
/// The veil of day and night, and of the weather before it.
fn veil(w: Weather, dark: f32) -> Color {
    let night = Color::new(0.02, 0.04 - 0.015 * dark, 0.12 + 0.04 * dark, 0.12 + 0.26 * dark);
    let c = match w { Weather::Clear => return night, Weather::Rain => Color::new(0.03, 0.06, 0.14, 0.28), Weather::Fog => Color::new(0.72, 0.76, 0.82, 0.3), Weather::Storm => Color::new(0.0, 0.02, 0.08, 0.4) };
    let k = (dark * 0.6).min(1.0);
    mix(c, night, k).alpha(c.a.max(night.a + 0.08))
}
fn mix(a: Color, b: Color, k: f32) -> Color { Color::new(air::lerp(a.r, b.r, k), air::lerp(a.g, b.g, k), air::lerp(a.b, b.b, k), air::lerp(a.a, b.a, k)) }
fn apart(a: Color, b: Color) -> bool { [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a].iter().any(|d| d.abs() > 0.001) }

every_frame! { TICK @8; while { F.live() } {
    let mut screen = S.screen.borrow_mut();
    if screen.as_ref().is_none_or(|s| !s.root.alive()) { *screen = hang(); S.shown.set(Color::CLEAR); }
    let Some(s) = &*screen else { return };
    // not before somebody who is thrown out
    let cut = frame::meeting() && now::exile();
    if s.root.activeSelf() == cut { s.root.SetActive(!cut); }
    s.fit();
    let (now, w) = (engine::time(), weather());
    let dt = (now - S.last.replace(now)).clamp(0.0, 0.2);
    let (old, goal) = (S.tint.get(), veil(w, dusk::level()));
    let fades = apart(old, goal);
    if fades { S.tint.set(mix(old, goal, (dt * 0.6).min(1.0))); }
    if apart(S.tint.get(), S.shown.get()) { S.shown.set(S.tint.get()); s.tint.set_color(S.tint.get()); }
    // on a quiet day one look now and then is enough
    if fades || matches!(w, Weather::Rain | Weather::Storm) || S.wet.get() > 0.0 || S.flash.get() > 0.0 || S.bolt_left.get() > 0.0 || frame::meeting() { stay(); }
    if S.flash.get() > 0.0 {
        let f = (S.flash.get() - dt * 2.2).max(0.0);
        S.flash.set(f);
        s.flash.set_enabled(f > 0.0);
        s.flash.set_color(Color::new(0.9, 0.95, 1.0, if calm::on() { f * 0.25 } else if f > 0.75 { 0.85 } else if f > 0.6 { 0.1 } else { f * 0.9 }));
    }
    if S.bolt_left.get() > 0.0 { if let Some(b) = S.bolt.get().live() {
        let left = S.bolt_left.get() - dt;
        S.bolt_left.set(left);
        let c = Color::new(0.85, 0.9, 1.0, (left / 0.35).clamp(0.0, 1.0));
        b.SetColors(c, c);
        if left <= 0.0 { b.gameObject().SetActive(false); }
    } }
    let (old, rains) = (S.wet.get(), matches!(w, Weather::Rain | Weather::Storm));
    if !rains && old <= 0.0 { return; }
    let wet = if rains { (old + dt * 0.8).min(0.55) } else { (old - dt * 0.8).max(0.0) };
    if rains { s.dress(w == Weather::Storm); }
    if wet != old {
        S.wet.set(wet);
        let c = Color::new(0.75, 0.85, 1.0, wet);
        for d in s.curtains.iter().flat_map(|c| &c.drops).filter(|d| d.alive()) { d.set_color(c); }
        if (old <= 0.0) != (wet <= 0.0) { s.rain.SetActive(wet > 0.0); }
    }
    s.fall(dt);
} }

il2::on_test! {
    // `do tormods weather clear|rain|fog|storm|strike|fire`
    "weather" => |a| {
        let set = |w: Weather| { S.until.set(engine::time() + 120.0); change(w); tell(w); };
        match a.first().copied().unwrap_or("") {
            "clear" => set(Weather::Clear),
            "rain" => set(Weather::Rain),
            "fog" => set(Weather::Fog),
            "storm" => { set(Weather::Storm); S.strike.set(engine::time() + 1.0); }
            "strike" => if let Some(m) = frame::me() { strike(m.at + v2(2.0, 1.0)); },
            "fire" => sabotage::update(SystemTypes::Reactor, 128),
            _ => (),
        }
        format!("weather {:?}, {:.0} s more, wet {:.2}, tint {:.2}", weather(), S.until.get() - engine::time(), S.wet.get(), S.tint.get().a)
    };
}
#[cfg(test)]
#[test]
fn forecast() {
    assert_eq!((next(Weather::Clear, 0.2).0, next(Weather::Clear, 0.5).0, next(Weather::Clear, 0.9).0, next(Weather::Storm, 0.9).0), (Weather::Rain, Weather::Fog, Weather::Storm, Weather::Clear));
    let day = veil(Weather::Clear, 0.0);
    assert_eq!((day.a, veil(Weather::Fog, 0.0).a), (0.12, 0.3));
    assert!((veil(Weather::Rain, 1.0).a - 0.46).abs() < 1e-5);
    assert_eq!((drift(3.5, 3.5, 4.0), drift(-10.5, 3.5, 4.0)), (0.0, -4.0));
}
