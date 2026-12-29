//! Rex: turn the projector until its stars lie on the rings that drift, the wilder the more awake he is. A camera shows him meanwhile.
use crate::{crank::Grace, music_box::{sleep, Station, SLEEP}, tools::*};
use atlas_base::{kit::Rotary, prelude::*};
use games::Input;

const SKY: Vector2 = v2(-1.0, 0.05);
const R: f32 = 1.85;
const VIEW: Vector2 = v2(2.05, 0.55);
const SIZE: Vector2 = v2(2.3, 1.55);
static STARS: [Vector2; 7] = [v2(-1.15, 0.35), v2(-0.7, 0.6), v2(-0.2, 0.5), v2(0.3, 0.65), v2(0.8, 0.4), v2(1.2, 0.05), v2(0.35, -0.25)];
static LINKS: [(usize, usize); 6] = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (3, 6)];
fn turned(degrees: f32) -> [Vector2; 7] { let x = to(degrees); STARS.map(|p| SKY + v2(p.x * x.x - p.y * x.y, p.x * x.y + p.y * x.x)) }
/// The goal wanders.
#[derive(Default)]
struct Goal { at: f32, speed: f32 }
impl Goal {
    /// `chance` -0.5 to 0.5, `awake` 0 to 1.
    fn tick(&mut self, dt: f32, awake: f32, chance: f32) {
        let max = 4.0 + 12.0 * awake;
        self.speed = ((self.speed + chance * 70.0 * dt * (0.35 + awake)) * (-0.9 * dt).exp()).clamp(-max, max);
        self.at += self.speed * dt;
        if self.at.abs() > 60.0 { self.at = self.at.clamp(-60.0, 60.0); self.speed = -self.at.signum() * self.speed.abs(); }
    }
    fn roar(&mut self, by: f32, side: f32) { self.at = (self.at + by * if self.at.abs() > 30.0 { -self.at.signum() } else { side }).clamp(-60.0, 60.0); }
}
/// Tells the others that somebody looks: the light on the camera.
struct Watched;
impl Watched { fn new() -> Self { sabotage::update(SystemTypes::Security, 1); Watched } }
impl Drop for Watched { fn drop(&mut self) { sabotage::update(SystemTypes::Security, 2); } }
/// The picture of the camera in the rotunda.
#[derive(Default)]
struct Eye { camera: Gc<Camera>, picture: Gc<Material>, screen: Gc<RenderTexture>, noise: Gc<Texture2D>, seed: u32, next: f32, off: bool, _watched: Option<Watched> }
impl Eye {
    fn new(k: &Kit) -> Option<Eye> {
        let main = Camera::main().live()?;
        let model = UObject::find_all::<SystemConsole>(false).iter().filter_map(|c| c.live()?.MinigamePrefab().live()?.cast::<SurveillanceMinigame>().some()?.CameraPrefab().live()).next();
        let camera = match model {
            Some(m) => instantiate_free(m),
            None => {
                let c = GameObject::named("Atlas_RexCamera").add::<Camera>();
                c.set_orthographic(true);
                c.set_cullingMask(main.cullingMask() & !(1 << place::UI) & !(1 << place::SHADOW));
                c.set_clearFlags(CameraClearFlags::SolidColor);
                c.set_backgroundColor(Color::BLACK);
                c
            }
        };
        let camera_object = k.temp(camera.gameObject());
        let screen = k.temp(RenderTexture::new_Int32_Int32_Int32(320, 216, 16));
        camera.set_orthographicSize(2.3);
        camera.set_targetTexture(screen);
        camera.set_depth(main.depth() - 5.0);
        camera_object.transform().set_position(k.map.views.get(&0).copied().unwrap_or(v2(-2.8, 5.6)).xy0().with_z(main.transform().position().z));
        let q = GameObject::CreatePrimitive(PrimitiveType::Quad);
        q.set_layer(place::UI);
        q.transform().SetParent_Transform_Boolean(k.root.transform(), false);
        q.transform().set_localPosition(VIEW.xy0().with_z(-0.03));
        q.transform().set_localScale(v3(SIZE.x, SIZE.y, 1.0));
        UObject::Destroy(q.get::<Collider>());
        let picture = k.temp(Material::new(Shader::Find("Sprites/Default")));
        picture.set_mainTexture(screen);
        let r = q.get::<MeshRenderer>();
        r.set_sharedMaterial(picture);
        r.set_sortingOrder(3);
        Some(Eye { camera: Gc::new(camera), picture: Gc::new(picture), screen: Gc::new(screen), seed: 1, _watched: Some(Watched::new()), ..Eye::default() })
    }
    fn tick(&mut self, k: &Kit, dt: f32) {
        if !self.picture.alive() { return; }
        let off = sabotage::system::<HudOverrideSystemType>(SystemTypes::Comms).is_some_and(|c| c.IsActive());
        if core::mem::replace(&mut self.off, off) != off {
            self.camera.set_enabled(!off);
            if off && !self.noise.alive() { let t = k.temp(Texture2D::new_Int32_Int32_TextureFormat_Boolean(80, 54, TextureFormat::RGBA32, false)); t.set_filterMode(FilterMode::Point); self.noise = Gc::new(t); }
            if off { self.picture.set_mainTexture(self.noise.get()); } else { self.picture.set_mainTexture(self.screen.get()); }
        }
        self.next -= dt;
        if !off || self.next > 0.0 { return; }
        self.next = 0.08;
        let seed = &mut self.seed;
        let Some(dots) = dots(self.noise.get()) else { return };
        for d in dots { *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); let g = 20 + ((*seed >> 16) % 180) as u8; *d = [g, g, g, 255]; }
        self.noise.Apply_Boolean(false);
    }
}

#[derive(Default)]
pub struct NightLight { station: Station, grace: Grace, goal: Goal, at: f32, roars: i32, turn: Rotary, rings: Vec<Gc<Transform>>, stars: Vec<Gc<Transform>>, dim: Vec<Gc<LineRenderer>>, bright: Vec<Gc<LineRenderer>>, right: bool, off: Say, says: Say, bar: Bar, eye: Option<Eye>, leave: bool, #[cfg(feature = "play")] hand: f32 }
impl NightLight {
    fn show(&mut self, right: bool) {
        let (goal, now) = (turned(self.goal.at), turned(self.at));
        for (t, p) in self.rings.iter().zip(goal) { t.set_localPosition(p.xy0().with_z(-0.02)); }
        for (t, p) in self.stars.iter().zip(now) { t.set_localPosition(p.xy0().with_z(-0.05)); }
        for (n, (a, b)) in LINKS.into_iter().enumerate() {
            kit::point(self.dim[n].get(), 0, goal[a], 2);
            kit::point(self.dim[n].get(), 1, goal[b], 2);
            kit::point(self.bright[n].get(), 0, now[a], 4);
            kit::point(self.bright[n].get(), 1, now[b], 4);
        }
        if core::mem::replace(&mut self.right, right) != right {
            for t in &self.stars { grow(t.get(), if right { 0.5 } else { 0.42 }); }
            let c = Color::new(1.0, 0.92, 0.62, if right { 0.85 } else { 0.3 });
            for l in &self.bright { l.set_startColor(c); l.set_endColor(c); }
        }
        sleep(&mut self.bar);
    }
}
impl Mechanic for NightLight {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        self.station = Station::new(rex::LIGHT);
        self.roars = rex::now().roars;
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        k.text(root, v2(0.0, 2.0), "ALIGN THE NIGHT LIGHT", 2.1, Color::WHITE, 6);
        grow(k.sprite(root, "task_sky.png", SKY, 1).transform(), R * 2.0 / 4.4);
        self.goal.at = roll(-40.0, 40.0);
        self.at = self.goal.at + sign() * roll(35.0, 60.0);
        for _ in LINKS {
            self.dim.push(Gc::new(k.line(root, Color::new(0.56, 0.79, 0.86, 0.35), 0.03, 2, 2)));
            self.bright.push(Gc::new(k.line(root, Color::new(1.0, 0.92, 0.62, 0.3), 0.04, 4, 2)));
        }
        for _ in STARS {
            let ring = k.symbol(root, Vector2::ZERO, 2, 0.36, Color::new(0.56, 0.79, 0.86, 0.75), 2).gameObject();
            k.symbol(ring, Vector2::ZERO, 2, 0.75, Color::rgb(0.07, 0.1, 0.2), 3);
            self.rings.push(Gc::new(ring.transform()));
            let star = k.sprite(root, "task_star.png", Vector2::ZERO, 5).transform();
            grow(star, 0.42);
            self.stars.push(Gc::new(star));
        }
        self.turn = Rotary::new(SKY, 0.1, R + 0.4);
        k.rect(root, VIEW, SIZE + v2(0.14, 0.14), Color::rgb(0.04, 0.05, 0.06), 2);
        k.text(root, VIEW + v2(0.0, SIZE.y / 2.0 + 0.2), "CAM K1  ROTUNDA", 1.2, Color::rgb(0.75, 0.85, 0.8), 6);
        self.eye = Eye::new(k);
        self.off = Say::new(k.text(root, VIEW - v2(0.0, 1.25), "", 1.7, Color::WHITE, 6));
        self.says = Say::new(k.text(root, VIEW - v2(0.0, 1.7), "", 1.5, Color::WHITE, 6));
        self.bar = Bar::new(k, SLEEP);
        self.show(false);
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        let r = rex::now();
        if self.leave || !r.awake { self.station.tell(false); self.leave = true; return; }
        if let Some(e) = &mut self.eye { e.tick(k, i.dt); }
        self.goal.tick(i.dt, 1.0 - r.sleep / 100.0, Random::value() - 0.5);
        if core::mem::replace(&mut self.roars, r.roars) != r.roars { self.goal.roar(roll(25.0, 40.0), sign()); }
        self.turn.tick(i);
        self.at += self.turn.delta;
        let key = |a: KeyCode, b: KeyCode| game::Input::GetKey(a) || game::Input::GetKey(b);
        if key(KeyCode::LeftArrow, KeyCode::A) { self.at += 70.0 * i.dt; }
        if key(KeyCode::RightArrow, KeyCode::D) { self.at -= 70.0 * i.dt; }
        self.at %= 360.0;
        let off = kit::turn(self.at, self.goal.at).abs();
        let right = off < rex::AIM;
        let on = self.grace.tick(i.dt, right);
        self.station.tell(on);
        self.off.number(off.round() as i64, || format!("OFF BY {}", off.round()));
        self.off.color(if right { RIGHT } else { NOT_YET });
        self.says.words(if right { "STARS IN PLACE" } else if r.warn > 0.0 { "HE IS ABOUT TO ROAR" } else { "TURN THE PROJECTOR" });
        self.says.color(if right { RIGHT } else if r.warn > 0.0 { Color::rgb(1.0, 0.55, 0.5) } else { Color::WHITE });
        self.show(right);
    }
    fn progress(&self) -> f32 { rex::now().sleep / 100.0 }
    fn done(&self) -> bool { false }
    fn leave(&self) -> bool { self.leave }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) { self.hand += kit::turn(self.at, self.goal.at).clamp(-80.0 * dt, 80.0 * dt); (SKY + to(90.0 + self.hand) * 1.3, true) }
}
#[test]
fn the_goal_stays_in_the_sky() {
    let mut d = dice(4);
    let mut g = Goal::default();
    for n in 0..20_000 {
        g.tick(0.016, 1.0, d(1001) as f32 / 1000.0 - 0.5);
        if n % 300 == 0 { let before = g.at; g.roar(25.0 + d(15) as f32, if d(2) == 0 { -1.0 } else { 1.0 }); assert!((g.at - before).abs() > 20.0); }
        assert!(g.at.abs() <= 60.0 && g.speed.abs() <= 16.0);
    }
}
