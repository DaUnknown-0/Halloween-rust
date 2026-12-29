//! A fuse box under ice: thaw it with the heat gun, which must not stay in one place, then push the switch up.
use crate::{parts::*, shapes::*};
use atlas_base::prelude::*;
use atlas_mechanics::tools::*;
use games::Input;

const W: i32 = 190;
const H: i32 = 150;
const PPU: f32 = 50.0;
const RADIUS: f32 = 28.0;
const RATE: f32 = 4.2;
/// Below this a dot counts as free.
const ICY: f32 = 0.15;
/// Below this one sees nothing, a little above it the ice gets clear.
const SEEN: f32 = 0.075;
const CLEAR: f32 = 0.12;
const GOAL: f32 = 0.95;
const CUT: f32 = 1.3;
const FADES: f32 = 0.35;
const BOX: Vector2 = v2(-0.6, -0.15);
const SWITCH: Vector2 = v2(-0.45, -0.35);
fn dot(p: Vector2) -> Vector2 { (p - BOX) * PPU + v2(W as f32, H as f32) / 2.0 }
/// How thick the ice is at every dot, and its colour: in the middle and along the lower rim.
#[derive(Default)]
struct Ice { thick: Vec<f32>, look: Vec<[[u8; 3]; 2]>, all: usize, left: usize }
impl Ice {
    /// A floe over the switch and five to seven more. `look`: the colour of a dot.
    fn new(roll: &mut dyn FnMut(f32, f32) -> f32, look: impl Fn(i32, i32) -> [u8; 3]) -> Ice {
        let floes: Vec<[f32; 4]> = (0..=5 + roll(0.0, 2.99) as usize).map(|n| if n == 0 { let c = dot(SWITCH); [c.x + roll(-8.0, 8.0), c.y + roll(-8.0, 8.0), roll(34.0, 47.0), roll(30.0, 43.0)] } else { [roll(18.0, W as f32 - 18.0), roll(16.0, H as f32 - 16.0), roll(20.0, 49.0), roll(16.0, 41.0)] }).collect();
        let shine = roll(0.0, 10.0);
        let mix = |c: [u8; 3], to: [f32; 3], k: f32| [0, 1, 2].map(|i| (c[i] as f32 + (to[i] - c[i] as f32) * k) as u8);
        let mut ice = Ice::default();
        for y in 0..H {
            for x in 0..W {
                let (u, v) = (x as f32, y as f32);
                let floe = floes.iter().map(|[a, b, w, h]| ((1.0 - ((u - a) / w).hypot((v - b) / h)) * 2.4).clamp(0.0, 1.0)).fold(0.0, f32::max);
                let rough = 0.85 + 0.15 * (u * 0.31 + shine).sin() * (v * 0.27 - shine).sin();
                let rim = ((u - 25.0).min(165.0 - u).min(v - 7.0).min(142.0 - v) / 6.0).clamp(0.0, 1.0);
                let t = floe * rough * rim;
                ice.thick.push(if t > 0.08 { (0.45 + t).min(1.0) } else { 0.0 });
                let (c, stripe) = (look(x, y), (u + v * 0.7 + shine * 4.0).rem_euclid(46.0));
                ice.look.push(if stripe < 3.5 || (stripe > 7.0 && stripe < 8.5) { [mix(c, [255.0; 3], 0.75); 2] } else { [c, mix(c, [120.0, 170.0, 215.0], 0.35)] });
            }
        }
        ice.all = ice.thick.iter().filter(|t| **t > ICY).count();
        ice.left = ice.all;
        ice
    }
    fn melted(&self) -> f32 { if self.all == 0 { 1.0 } else { 1.0 - self.left as f32 / self.all as f32 } }
    fn seen(&self, x: i32, y: i32) -> bool { (0..W).contains(&x) && (0..H).contains(&y) && self.thick[(y * W + x) as usize] > SEEN }
    /// Melts around a dot. Was there ice? `new`: the dots that look different now.
    fn melt(&mut self, c: Vector2, by: f32, new: &mut Vec<usize>) -> bool {
        let mut any = false;
        for y in ((c.y - RADIUS) as i32).max(0)..=((c.y + RADIUS) as i32).min(H - 1) {
            for x in ((c.x - RADIUS) as i32).max(0)..=((c.x + RADIUS) as i32).min(W - 1) {
                let n = (y * W + x) as usize;
                let (was, far) = (self.thick[n], (v2(x as f32, y as f32) - c).sqr_magnitude() / (RADIUS * RADIUS));
                if far > 1.0 || was <= 0.0 { continue; }
                let now = (was - by * (1.0 - far).sqrt()).max(0.0);
                if was > ICY && now <= ICY { self.left -= 1; }
                self.thick[n] = now;
                any = true;
                if was > SEEN && now < SEEN + CLEAR { new.push(n); }
                // the dots whose rim this one was
                if was > SEEN && now <= SEEN { new.extend([(2, 0), (-2, 0), (0, 2), (0, -2), (0, 6)].iter().filter(|(a, b)| self.seen(x + a, y + b)).map(|(a, b)| ((y + b) * W + x + a) as usize)); }
            }
        }
        any
    }
    fn fade(&mut self, by: f32) { for t in &mut self.thick { *t = (*t - by).max(0.0); } }
    fn color(&self, n: usize) -> [u8; 4] {
        let (t, x, y) = (self.thick[n], n as i32 % W, n as i32 / W);
        if t <= SEEN { return [0; 4]; }
        if !self.seen(x - 2, y) || !self.seen(x + 2, y) || !self.seen(x, y - 2) || !self.seen(x, y + 2) { return [58, 104, 158, 255]; }
        let [r, g, b] = self.look[n][!self.seen(x, y - 6) as usize];
        [r, g, b, (((t - SEEN) / CLEAR).min(1.0) * 245.0) as u8]
    }
}
#[derive(Default)]
pub struct Thaw { ice: Ice, new: Vec<usize>, tex: Gc<Texture2D>, gun: Thing, air: Thing, switch: Thing, lamp: Lamp, meter: Meter, bits: Sparks, say: Say, heat: f32, over: f32, speed: f32, last: Option<Vector2>, clock: f32, fade: Option<f32>, free: bool, flips: bool, at: f32, errors: u32, #[cfg(feature = "play")] goal: Vector2, #[cfg(feature = "play")] hand: Vector2, #[cfg(feature = "play")] pause: f32, #[cfg(feature = "play")] script: kit::Script }
impl Thaw {
    fn draw(&self, l: impl Iterator<Item = usize>) { if let Some(d) = dots(self.tex.get()) { l.for_each(|n| d[n] = self.ice.color(n)); self.tex.Apply_Boolean(false); } }
}
const ALL: core::ops::Range<usize> = 0..(W * H) as usize;
impl Mechanic for Thaw {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, MUSEUM, Vector2::ZERO, 0);
        k.sprite(root, "task_thaw_box.png", BOX, 1);
        self.lamp = Lamp::new(k, SWITCH + v2(0.75, 0.55), 0.3, LAMP_BAD, 3);
        self.switch = pivot(k, root, "task_thaw_switch.png", SWITCH, v2(0.0, 0.3), 3);
        cap(k, SWITCH, 0.24, Color::rgb(0.45, 0.47, 0.52), 4);
        self.at = 180.0;
        let file = art::task_copy(&k.art("task_thaw_ice.png"));
        let (colors, w, h) = if file.alive() { (file.GetPixels32(), file.width(), file.height()) } else { (Arr::from_ptr(core::ptr::null_mut()), 0, 0) };
        self.ice = Ice::new(&mut roll, |x, y| if w > 0 { let c = colors.get(((y * h / H) * w + x * w / W) as usize); [c.r, c.g, c.b] } else { [215, 238, 255] });
        if file.alive() { UObject::Destroy(file); }
        let t = k.temp(Texture2D::new_Int32_Int32_TextureFormat_Boolean(W, H, TextureFormat::RGBA32, false));
        t.set_filterMode(FilterMode::Bilinear);
        t.set_wrapMode(TextureWrapMode::Clamp);
        self.tex = Gc::new(t);
        self.draw(ALL);
        k.show(root, "ice", k.temp(art::cut(t, art::whole(t), MIDDLE, PPU)), BOX, 5);
        self.meter = Meter::new(k, v2(2.45, -0.15), v2(0.34, 2.8), true, 6, true);
        self.meter.zone(k, 0.8, 1.0, Color::new(1.0, 0.3, 0.2, 0.45));
        self.air = Thing::new(disc(k, root, Vector2::ZERO, 0.7, Color::rgb(1.0, 0.6, 0.25).alpha(0.0), 8));
        let g = k.group(root, "gun", v2(2.2, 1.4));
        kit::set_order(g.transform(), 12);
        k.sprite(g, "task_thaw_gun.png", v2(0.95, -0.33), 12);
        self.gun = Thing::of(g);
        self.say = head(k, "HOLD THE HEAT GUN OVER THE ICE");
        #[cfg(feature = "play")]
        { self.hand = v2(1.2, 1.0); }
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.clock += i.dt;
        self.bits.tick(i.dt);
        let last = self.last.replace(i.at).unwrap_or(i.at);
        if i.dt > 0.0 { self.speed = lerp(self.speed, i.at.distance(last) / i.dt, (i.dt * 8.0).min(1.0)); }
        self.gun.put(i.at);
        self.gun.aim(if self.over > 0.0 { (self.clock * 50.0).sin() * 4.0 } else { 0.0 });
        if let Some(t) = &mut self.fade {
            *t += i.dt / FADES;
            let over = *t >= 1.0;
            self.ice.fade(if over { 1.0 } else { i.dt / FADES });
            if over { self.fade = None; }
            self.draw(ALL);
        }
        let mut blows = false;
        if self.done() {} else if !self.free {
            if self.over > 0.0 {
                self.over -= i.dt;
                self.heat = towards(self.heat, 0.35, i.dt * 0.6);
                if Random::value() < i.dt * 10.0 { self.bits.burst(k, i.at + v2(0.4, 0.0), 1, Color::new(0.4, 0.4, 0.42, 0.8), 0.6, 13, 0.1, -1.5); }
                if self.over <= 0.0 { self.say.told(k, "HOLD THE HEAT GUN OVER THE ICE"); }
            } else if i.down {
                blows = true;
                self.new.clear();
                if self.ice.melt(dot(i.at), RATE * i.dt, &mut self.new) {
                    if !self.new.is_empty() { self.draw(self.new.iter().copied()); }
                    if Random::value() < i.dt * 14.0 { self.bits.add(Thing::new(k.rect(k.root.get(), i.at + v2(roll(-0.3, 0.3), roll(-0.2, 0.2)), v2(0.06, 0.09), Color::new(0.6, 0.85, 1.0, 0.9), 9)), v2(0.0, -0.4), 0.5, 6.0, 0.0, 0.0); }
                }
                self.heat += i.dt * if self.speed < 0.9 { 0.85 } else { 0.05 };
                if self.heat >= 1.0 { (self.heat, self.over) = (1.0, CUT); self.errors += 1; SPARK.play(0.45); self.say.told(k, "TOO HOT! KEEP IT MOVING"); }
            } else { less(&mut self.heat, i.dt * 0.5); }
            if self.ice.melted() >= GOAL { (self.free, self.over, self.fade) = (true, 0.0, Some(0.0)); POP.play(0.45); self.say.told(k, "PUSH THE SWITCH BACK UP"); }
        } else {
            less(&mut self.heat, i.dt * 0.6);
            if i.pressed && (i.at.distance(lever_tip(SWITCH, 0.5, self.at)) < 0.5 || i.at.distance(SWITCH) < 0.45) { self.flips = true; }
            self.flips &= i.down;
            self.at = if self.flips { 180.0 * (1.0 - part(i.at.y, SWITCH.y - 0.45, SWITCH.y + 0.35)) } else { towards(self.at, 180.0, i.dt * 500.0) };
            if self.at <= 20.0 { self.at = 0.0; CLICK.play(0.6); POP.play(0.4); self.say.told(k, "POWER IS BACK"); }
        }
        self.air.paint(Color::new(1.0, 0.6, 0.25, if blows { 0.35 + 0.15 * (self.clock * 30.0).sin() } else { 0.0 }));
        self.air.put(i.at);
        self.switch.aim(self.at);
        self.lamp.set(if self.done() { LAMP_GO } else { LAMP_BAD });
        self.meter.set(self.heat, if self.over > 0.0 { LAMP_BAD } else { Color::lerp(Color::rgb(1.0, 0.85, 0.3), Color::rgb(1.0, 0.35, 0.2), self.heat) });
    }
    fn progress(&self) -> f32 { if self.free { 0.85 + 0.15 * (1.0 - self.at / 180.0) } else { self.ice.melted() * 0.85 } }
    fn done(&self) -> bool { self.free && self.at == 0.0 }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.free {
            let low = SWITCH - v2(0.0, 0.4);
            if self.script.is_empty() && self.fade.is_none() { self.script.part(low, low, 0.08, true).part(low, SWITCH + v2(0.0, 0.5), 0.3, true).wait(SWITCH, 0.2); }
            return if self.fade.is_some() { (low, false) } else { self.script.next(dt) };
        }
        self.pause -= dt;
        if self.pause <= 0.0 {
            self.pause = 0.35;
            let at = |n: i32| (v2((n % W) as f32, (n / W) as f32) - v2(W as f32, H as f32) / 2.0) / PPU + BOX;
            let near = (0..W * H).filter(|n| n % W % 8 == 4 && n / W % 8 == 4 && self.ice.thick[*n as usize] > SEEN).map(at).min_by(|a, b| a.distance(self.hand).total_cmp(&b.distance(self.hand)));
            if let Some(p) = near { self.goal = p; }
        }
        self.hand = self.hand.move_towards(self.goal, 5.0 * dt);
        (self.hand + to(self.clock * 520.0) * 0.22, self.over <= 0.0)
    }
}
#[test]
fn it_melts() {
    let mut d = dice(3);
    let mut ice = Ice::new(&mut |a, b| a + (b - a) * d(1000) as f32 / 1000.0, |_, _| [200, 220, 255]);
    let on = dot(SWITCH);
    assert!(ice.all > 3000 && ice.seen(on.x as i32, on.y as i32), "the switch is under ice");
    let all = |ice: &Ice| ALL.map(|n| ice.color(n)).collect::<Vec<_>>();
    let (mut dots, mut new) = (all(&ice), Vec::new());
    assert!(dots[0] == [0; 4] && dots.contains(&[58, 104, 158, 255]), "ink around it");
    assert!(!ice.melt(v2(-100.0, 0.0), 1.0, &mut new) && new.is_empty());
    for step in 0..60 {
        assert!(ice.melt(on + v2(step as f32 * 0.7, step as f32 * 0.3), 0.07, &mut new) || step > 20);
        for n in new.drain(..) { dots[n] = ice.color(n); }
        assert!(dots == all(&ice), "only these dots changed, step {step}");
    }
    assert!(ice.left < ice.all);
    for n in 0..W * H { if n % 9 == 0 { ice.melt(v2((n % W) as f32, (n / W) as f32), 0.4, &mut new); } }
    assert_eq!((ice.left, ice.melted()), (0, 1.0));
}
