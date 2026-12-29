//! The victim as a real figure of the game, in the clothes of the local player: `hats.hk_<key>_figur.txt` says for every frame where it stands.
use super::pictures::STAGE;
use crate::prelude::*;

const WIDE: f32 = 1280.0;
const HIGH: f32 = 800.0;
/// The figure stands on these, the layers in front of it on the other.
pub const ORDER: i32 = 100;
pub const FRONT: i32 = 200;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Step { x: f32, y: f32, height: f32, turn: f32, sx: f32, sy: f32, flip: bool, tint: Color }
/// Frame (from 1), x, y, height, turn, stretch x and y, mirrored, alpha, red, green, blue and one more. `#` begins a comment.
fn parse(text: &str, frames: i32) -> Option<Vec<Option<Step>>> {
    let mut l = vec![None; usize::try_from(frames).ok()?];
    for line in text.lines().map(|l| l.trim().trim_start_matches('\u{feff}')).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let v: Vec<f32> = line.split_whitespace().map_while(|n| n.parse().ok().filter(|n: &f32| n.is_finite())).collect();
        let &[at, x, y, height, turn, sx, sy, flip, a, r, g, b, _, ..] = &v[..] else { continue };
        if let Some(s) = (at >= 1.0).then(|| l.get_mut(at as usize - 1)).flatten() { *s = Some(Step { x, y, height, turn, sx, sy, flip: flip > 0.5, tint: Color { r, g, b, a } }); }
    }
    l.iter().any(Option::is_some).then_some(l)
}
pub struct Figure {
    track: Vec<Option<Step>>, holder: Gc<GameObject>, figure: Gc<PoolablePlayer>, body: Gc<SpriteRenderer>, still: Gc<Sprite>, parts: RefCell<Vec<Gc<SpriteRenderer>>>,
    /// Height of the body and where its feet are, in units of the stage.
    high: f32, foot: Vector2, collected: Cell<i32>, posed: Cell<bool>, ticks: Cell<u8>,
}
impl Figure {
    /// None when the scene has no such file.
    pub fn new(of: &Season, key: &str, frames: i32, root: Transform, layer: i32, color: i32) -> Option<Figure> {
        let file = format!("hats.hk_{key}_figur.txt");
        let data = of.read(&file)?;
        let Some(track) = parse(&String::from_utf8_lossy(&data), frames) else { of.warn(format!("[Costumes] {file} cannot be read")); return None };
        let prefab = now::hud()?.IntroPrefab().live()?.PlayerPrefab().live()?;
        let holder = GameObject::named("KillFigure");
        holder.set_layer(layer);
        holder.transform().SetParent_Transform_Boolean(root, false);
        let f = game::instantiate(prefab, holder.transform());
        let t = f.transform();
        t.set_localPosition(Vector3::ZERO);
        t.set_localRotation(Quaternion::euler_z(0.0));
        t.set_localScale(Vector3::ONE);
        let o = NetworkedPlayerInfo_PlayerOutfit::new();
        o.set_ColorId(color);
        o.set_PlayerName("");
        let own = now::me().and_then(now::data).map(|d| d.DefaultOutfit()).filter(|o| !o.is_null());
        let id = |s: Option<Str>| s.map_or(String::new(), |s| s.to_string());
        o.set_HatId(&id(own.map(|o| o.HatId()))[..]);
        o.set_SkinId(&id(own.map(|o| o.SkinId()))[..]);
        o.set_VisorId(&id(own.map(|o| o.VisorId()))[..]);
        o.set_PetId("pet_EmptyPet");
        f.UpdateFromPlayerOutfit(o, PlayerMaterial_MaskType::None, false, false, Delegate::NULL, false);
        let co = f.cosmetics();
        for t in [co.nameText().live(), co.colorBlindText().live()].into_iter().flatten() { t.gameObject().SetActive(false); }
        for t in holder.all_in_children::<Transform>(true).slice().to_vec() { t.gameObject().set_layer(layer); }
        let body = co.currentBodySprite().BodySprite();
        let (b, s, at) = (body.bounds(), root.lossyScale().y.abs().max(0.0001), holder.transform().position());
        let me = Figure {
            track, holder: Gc::new(holder), figure: Gc::new(f), still: Gc::new(body.sprite()), body: Gc::new(body), parts: RefCell::default(), high: (b.extents.y * 2.0 / s).max(0.05),
            foot: v2((b.center.x - at.x) / s, (b.center.y - b.extents.y - at.y) / s), collected: Cell::new(0), posed: Cell::new(false), ticks: Cell::new(0),
        };
        me.collect();
        Some(me)
    }
    fn collect(&self) {
        let l = self.holder.all_in_children::<SpriteRenderer>(true).slice().to_vec();
        for r in &l { let o = r.sortingOrder(); if o < ORDER - 20 { r.set_sortingOrder(ORDER + o.clamp(-20, 60)); } }
        *self.parts.borrow_mut() = l.into_iter().map(Gc::new).collect();
    }
    /// It stands: the body does not breathe, the skin shows its first picture.
    fn pose(&self) {
        if self.body.alive() && self.still.alive() && !self.body.sprite().same(self.still.get()) { self.body.set_sprite(self.still.get()); }
        if self.posed.get() { return; }
        let (Some(view), Some(a)) = (self.figure.GetSkinView().live(), self.figure.GetSkinSpriteAnim().live()) else { return };
        let Some(idle) = view.IdleAnim().live() else { return };
        a.Play(idle, 1.0);
        if let Some(a) = a.get::<Animator>().live() { a.Update(0.0); }
        self.posed.set(true);
    }
    pub fn show(&self, frame: i32) {
        if !self.holder.alive() || !self.figure.alive() { return; }
        let Some(s) = usize::try_from(frame).ok().and_then(|f| self.track.get(f)) else { return };
        let s = s.filter(|s| s.tint.a > 0.004);
        if self.holder.activeSelf() != s.is_some() { self.holder.SetActive(s.is_some()); }
        let Some(s) = s else { return };
        // hat, skin and visor arrive later
        if frame - self.collected.get() >= 4 && frame <= 28 { self.collected.set(frame); self.collect(); }
        let u = STAGE / WIDE;
        let k = s.height * u / self.high;
        let (h, t) = (self.holder.transform(), self.figure.transform());
        h.set_localPosition(v3((s.x - WIDE * 0.5) * u, (HIGH * 0.5 - s.y) * u, 0.0));
        h.set_localRotation(Quaternion::euler_z(s.turn));
        h.set_localScale(v3(s.sx, s.sy, 1.0));
        t.set_localScale(v3(k, k, 1.0));
        t.set_localPosition(v3(if s.flip { self.foot.x } else { -self.foot.x } * k, -self.foot.y * k, 0.0));
        self.figure.SetFlipX(s.flip);
        self.pose();
        for p in self.parts.borrow().iter().filter(|p| p.alive()) { p.set_color(s.tint); }
    }
    /// It can be looked at. Asked once a frame.
    pub fn settled(&self) -> bool {
        if !self.holder.alive() || !self.figure.alive() || !self.holder.activeSelf() { return true; }
        self.pose();
        if self.posed.get() { self.ticks.set(self.ticks.get() + 1); }
        self.ticks.get() >= 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_track() {
        let l = parse("\u{feff}# x\n1 640 400 200 0 1 1 0 1 1 1 1 1\n3\t10 20 30 5.5 1 0.9 1 0.5 1 0 0 1\n9 1 1 1 1 1 1 1 1 1 1 1 1\n2 1 2\n", 4).unwrap();
        assert_eq!((l.len(), l[0].unwrap().x, l[1], l[3]), (4, 640.0, None, None));
        let s = l[2].unwrap();
        assert!(s.flip && s.turn == 5.5 && s.tint == Color { r: 1.0, g: 0.0, b: 0.0, a: 0.5 });
        assert!(parse("1 2 3", 4).is_none() && parse("0 640 400 200 0 1 1 0 1 1 1 1 1", 4).is_none());
    }
}
