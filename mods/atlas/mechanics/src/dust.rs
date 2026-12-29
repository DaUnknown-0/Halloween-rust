//! Museum: brushing the dust off a fossil. Also the candy of the carnival.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

const PPU: f32 = 50.0;
const RADIUS: f32 = 22.0;
const MIDDLE: Vector2 = v2(0.0, -0.1);
/// Alpha above which a dot counts as dusty.
const DUSTY: u8 = 60;

#[derive(Default)]
pub struct Dust { dino: Gc<SpriteRenderer>, brush: Gc<Transform>, tex: Gc<Texture2D>, w: i32, h: i32, left: usize, all: usize, last: Option<Vector2>, clock: f32, done: bool }
/// Wipes a round spot free, soft at its rim. Gives how many dots are clean now, and whether one changed.
fn wipe(dots: &mut [[u8; 4]], w: i32, h: i32, c: Vector2) -> (usize, bool) {
    let (mut clean, mut changed) = (0, false);
    for y in ((c.y - RADIUS) as i32).max(0)..=((c.y + RADIUS) as i32).min(h - 1) {
        for x in ((c.x - RADIUS) as i32).max(0)..=((c.x + RADIUS) as i32).min(w - 1) {
            let a = &mut dots[(y * w + x) as usize][3];
            if *a == 0 { continue; }
            let f = (v2(x as f32, y as f32) - c).magnitude() / RADIUS;
            if f > 1.0 { continue; }
            let now = if f < 0.65 { 0 } else { (*a as f32 * (f - 0.65) / 0.35) as u8 }.min(*a);
            if *a > DUSTY && now <= DUSTY { clean += 1; }
            changed |= *a != now;
            *a = now;
        }
    }
    (clean, changed)
}
impl Mechanic for Dust {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_museum_panel.png", Vector2::ZERO, 0);
        let dino = k.sprite(root, "task_museum_dino.png", MIDDLE, 1);
        dino.set_color(Color::rgb(0.86, 0.86, 0.86));
        self.dino = Gc::new(dino);
        let file = k.temp(art::task_copy(&k.art("task_museum_dust.png")));
        (self.w, self.h) = (file.width(), file.height());
        let t = k.temp(Texture2D::new_Int32_Int32_TextureFormat_Boolean(self.w, self.h, TextureFormat::RGBA32, false));
        t.set_filterMode(FilterMode::Bilinear);
        t.set_wrapMode(TextureWrapMode::Clamp);
        let dots = file.GetPixels32();
        t.SetPixels32(dots);
        t.Apply_Boolean(false);
        self.all = dots.slice().iter().filter(|c| c.a > DUSTY).count();
        self.left = self.all;
        self.tex = Gc::new(t);
        k.show(root, "dust", k.temp(art::cut(t, art::whole(t), v2(0.5, 0.5), PPU)), MIDDLE, 2);
        self.brush = Gc::new(k.sprite_at(root, "task_brush.png", 100.0, Vector2::ZERO, 10, v2(0.3, 0.27)).transform());
    }
    fn tick(&mut self, _: &Kit, i: Input) {
        self.clock += i.dt;
        put_at(self.brush.get(), i.at, 10);
        aim(self.brush.get(), if i.down { -12.0 + (self.clock * 30.0).sin() * 6.0 } else { 0.0 });
        if self.done { return; }
        if !i.down { self.last = None; return; }
        let p = (i.at - MIDDLE) * PPU + v2(self.w as f32, self.h as f32) * 0.5;
        let from = self.last.replace(p).unwrap_or(p);
        let n = ((p - from).magnitude() / (RADIUS * 0.4)).ceil().max(1.0) as i32;
        let Some(dots) = dots(self.tex.get()) else { return };
        let (mut clean, mut changed) = (0, false);
        for s in 1..=n {
            let (c, new) = wipe(dots, self.w, self.h, Vector2::lerp(from, p, s as f32 / n as f32));
            clean += c;
            changed |= new;
        }
        self.left -= clean;
        if changed { self.tex.Apply_Boolean(false); }
        if self.progress() >= 0.95 {
            self.done = true;
            self.dino.set_color(Color::WHITE);
            self.dino.transform().set_localScale(Vector3::ONE * 1.03);
        }
    }
    fn progress(&self) -> f32 { if self.all == 0 { 1.0 } else { 1.0 - self.left as f32 / self.all as f32 } }
    fn done(&self) -> bool { self.done }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        self.clock += dt; // twice as fast as the brush shakes, nobody minds
        let (w, h, t) = (self.w as f32 / PPU + 0.4, self.h as f32 / PPU, self.clock * 0.625);
        let (lane, u) = (t as i32 % 6, t.fract());
        (v2((if lane % 2 == 0 { u } else { 1.0 - u }) * w - w / 2.0, h / 2.0 - (lane as f32 + 0.5) * h / 6.0 + ((t / 6.0) as i32 % 2) as f32 * h / 12.0) + MIDDLE, true)
    }
}
#[test]
fn brushing() {
    let mut d = vec![[0, 0, 0, 200]; 100 * 100];
    let (n, changed) = wipe(&mut d, 100, 100, v2(50.0, 50.0));
    // clean out to 0.755 of the radius
    assert!(changed && (820..910).contains(&n), "{n}");
    assert_eq!((d[50 * 100 + 50][3], d[0][3]), (0, 200));
    assert_eq!(d.iter().filter(|c| c[3] <= DUSTY).count(), n);
    // the soft rim goes with the second stroke
    assert!((1..n).contains(&wipe(&mut d, 100, 100, v2(50.0, 50.0)).0));
    for _ in 0..200 { wipe(&mut d, 100, 100, v2(50.0, 50.0)); }
    assert_eq!(wipe(&mut d, 100, 100, v2(50.0, 50.0)), (0, false), "nothing left to send");
    wipe(&mut d, 100, 100, v2(-5.0, 120.0));
}
