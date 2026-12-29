//! The animated figure of a summoned being (C# HollowmereWorld.SummonAnim): film strips of the packages `fig_<name>`, loaded frame by
//! frame while they play and thrown away afterwards, with a jet from its mouth and a hit where it strikes.
use crate::ritual::{depth, thing, AT};
use crate::rules::Being;
use atlas_base::art;
use atlas_base::prelude::*;

const FPS: f32 = 15.0;

struct Strip {
    name: String,
    frames: Vec<Held<Sprite>>,
    ends: Vec<usize>,
    ppu: f32, pivot: Vector2,
    /// Where its jet starts, and at which frame.
    muzzle: Option<(Vector2, f32)>,
    next: Cell<usize>,
}
impl Strip {
    /// Line 1: count, pixels per unit, pivot. Line 2: where the four parts end. Line 3: muzzle and jet frame.
    fn open(name: String) -> Option<Strip> {
        let data = crate::res::read(&format!("hw2026.summon_fig.{name}.txt"))?;
        let text = String::from_utf8_lossy(&data).into_owned();
        let mut lines = text.split('\n').map(|l| l.split_whitespace().filter_map(|w| w.parse::<f32>().ok()).collect::<Vec<_>>());
        let (head, ends) = (lines.next()?, lines.next().unwrap_or_default());
        if head.len() < 4 || head[0] < 1.0 { warning!("[Halloween/Villa] summon figure {name}: bad file"); return None; }
        let muzzle = lines.next().filter(|m| m.len() >= 2).map(|m| (v2(m[0], m[1]), m.get(2).copied().unwrap_or(3.5)));
        Some(Strip { name, frames: (0..head[0] as usize).map(|_| Held::new(Sprite::NULL)).collect(), ends: ends.iter().map(|&e| e as usize).collect(), ppu: head[1], pivot: v2(head[2], head[3]), muzzle, next: Cell::new(0) })
    }
    fn len(&self) -> usize { self.frames.len() }
    fn load(&self, i: usize) {
        let Some(data) = crate::res::read(&format!("hw2026.summon_fig.{}_{i:02}.png", self.name)) else { return };
        let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::RGBA32, false);
        if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(&data), false) { UObject::Destroy(t); return; }
        t.set_wrapMode(TextureWrapMode::Clamp);
        let whole = art::whole(t);
        let t = game::blocks::pack(t, false);
        game::keep(t);
        let s = art::cut(t, whole, self.pivot, self.ppu);
        game::keep(s);
        self.frames[i].set(s);
    }
    /// One frame ahead per tick.
    fn load_next(&self) {
        let mut i = self.next.get();
        while i < self.len() && self.has(i) { i += 1; }
        if i < self.len() { self.load(i); i += 1; }
        self.next.set(i);
    }
    fn at(&self, i: usize) -> Sprite {
        let i = i.min(self.len() - 1);
        if !self.has(i) { self.load(i); }
        self.frames[i].get()
    }
    fn has(&self, i: usize) -> bool { self.frames[i].get().alive() }
    fn loaded_all(&self) -> bool { self.len() > 0 && self.has(self.len() - 1) }
}
impl Drop for Strip {
    fn drop(&mut self) {
        for f in &self.frames {
            let Some(s) = f.get().live() else { continue };
            let t = s.texture();
            UObject::Destroy(s);
            if t.alive() { UObject::Destroy(t); }
        }
    }
}

pub struct Figure {
    fig: Strip, jet: Option<Strip>, hit: Option<Strip>,
    pub strike_at: Cell<f32>,
    jet_at: Cell<f32>, hit_at: Cell<f32>, spark: Cell<f32>, flip: Cell<bool>,
    jet_r: Held<SpriteRenderer>, hit_r: Held<SpriteRenderer>,
}

/// The camera trembles for the one who stands near.
fn quake(secs: f32, power: f32) {
    let Some(me) = now::me() else { return };
    if season::calm::on() { return; }
    let Some(cam) = now::hud().and_then(|h| h.PlayerCam().live()) else { return };
    let k = (1.2 - (me.GetTruePosition() - AT).magnitude() / 9.0).clamp(0.0, 1.0);
    if k > 0.05 { cam.ShakeScreen(secs, power * k); }
}

impl Figure {
    /// None for the pact, and while the pictures are not here: then the still picture rises.
    pub fn start(being: Being, key: &str, r: SpriteRenderer) -> Option<Figure> {
        if being == Being::ShadowPact { return None; }
        let fig = Strip::open(key.to_string()).filter(|f| f.ends.len() >= 4)?;
        let jet = Strip::open(format!("{key}_jet"));
        let hit = Strip::open(format!("{key}_hit"));
        // the guardians make their gesture by themselves
        let strike = if matches!(being, Being::Tyrael | Being::Castiel | Being::Bobby) { engine::time() + fig.ends[0] as f32 / FPS } else { -10.0 };
        if r.alive() {
            r.set_sprite(fig.at(0));
            r.set_flipX(false);
            r.set_color(Color::WHITE);
            r.transform().set_localScale(Vector3::ONE);
            r.transform().set_localPosition(v3(AT.x, AT.y, depth(AT.y - 0.2)));
        }
        quake(0.45, 0.45);
        Some(Figure { fig, jet, hit, strike_at: Cell::new(strike), jet_at: Cell::new(-10.0), hit_at: Cell::new(-10.0), spark: Cell::new(0.0), flip: Cell::new(false), jet_r: Held::new(SpriteRenderer::NULL), hit_r: Held::new(SpriteRenderer::NULL) })
    }

    /// `t` seconds into the summoning of `dur` seconds: appear, wait, strike, leave.
    pub fn tick(&self, r: SpriteRenderer, now: f32, t: f32, dur: f32) {
        self.fig.load_next();
        if self.fig.loaded_all() { for s in [&self.jet, &self.hit].into_iter().flatten() { s.load_next(); } }
        let [a, b, c, d] = [self.fig.ends[0], self.fig.ends[1], self.fig.ends[2], self.fig.ends[3]];
        let strike = now - self.strike_at.get();
        let f = if t >= dur { (c + ((t - dur) * FPS) as usize).min(d.saturating_sub(1)) }
        else if strike >= 0.0 && strike * FPS < c.saturating_sub(b) as f32 { b + (strike * FPS) as usize }
        else {
            let mut f = (t * FPS) as usize;
            if f >= a {
                let rest = if strike < 0.0 { 0.0 } else { (t - a as f32 / FPS).min(strike - c.saturating_sub(b) as f32 / FPS) };
                f = a + (rest.max(0.0) * 12.0) as usize % b.saturating_sub(a).max(1);
            }
            if strike >= 0.0 { self.flip.set(false); }
            f
        };
        if r.alive() {
            r.set_sprite(self.fig.at(f));
            r.set_flipX(self.flip.get());
        }
        for (renderer, strip, at) in [(&self.jet_r, &self.jet, &self.jet_at), (&self.hit_r, &self.hit, &self.hit_at)] {
            let (renderer, Some(strip)) = (renderer.get(), strip.as_ref()) else { continue };
            if !renderer.alive() { continue; }
            let j = ((now - at.get()) * FPS) as usize;
            let on = now >= at.get() && j < strip.len();
            renderer.gameObject().SetActive(on);
            if on { renderer.set_sprite(strip.at(j)); }
        }
    }
    /// Time for another spark around it.
    pub fn spark(&self, now: f32, t: f32) -> bool {
        if now < self.spark.get() { return false; }
        self.spark.set(now + if t < 1.4 { 0.03 } else { 0.16 });
        true
    }

    /// It turns to `at` and strikes. When the victim is hit and when the smoke rises.
    pub fn strike(&self, at: Vector2, summoned: f32, root: GameObject, layer: i32) -> (f32, f32) {
        let now = engine::time();
        self.flip.set(at.x < AT.x);
        self.strike_at.set((now - 2.0 / FPS).max(summoned + self.fig.ends[0] as f32 / FPS));
        quake(0.25, 0.3);
        let mut smoke = now;
        if let Some(hit) = self.hit.as_ref().filter(|_| root.alive()) {
            if !self.hit_r.get().alive() { self.hit_r.set(thing(root, layer, "SummonHit", Sprite::NULL, Vector3::ZERO)); }
            self.hit_r.get().transform().set_localPosition(v3(at.x, at.y - 0.05, depth(at.y - 0.35)));
            self.hit_at.set(now);
            smoke = now + (hit.len() as f32 - 4.0) / FPS;
        }
        let (Some(jet), Some((muzzle, jet_frame))) = (self.jet.as_ref(), self.fig.muzzle) else { return (now, smoke) };
        if !root.alive() { return (now, smoke); }
        if !self.jet_r.get().alive() { self.jet_r.set(thing(root, layer, "SummonJet", Sprite::NULL, Vector3::ZERO)); }
        let from = AT + v2(if self.flip.get() { -muzzle.x } else { muzzle.x }, muzzle.y);
        let to = at + v2(0.0, 0.35);
        let len = (to - from).magnitude().max(0.5);
        let t = self.jet_r.get().transform();
        t.set_localPosition(v3(from.x, from.y, depth(AT.y.min(at.y) - 0.6)));
        t.set_localRotation(Quaternion::euler_z((to.y - from.y).atan2(to.x - from.x).to_degrees()));
        t.set_localScale(v3(len / 1.6, (len / 1.6).clamp(0.75, 1.1), 1.0));
        let starts = self.strike_at.get() + jet_frame / FPS;
        self.jet_at.set(starts);
        (starts + 3.0 / FPS, starts + (jet.len() as f32 - 2.0) / FPS)
    }
}
impl Drop for Figure {
    fn drop(&mut self) {
        for r in [self.jet_r.get(), self.hit_r.get()] { if r.alive() { UObject::Destroy(r.gameObject()); } }
    }
}
