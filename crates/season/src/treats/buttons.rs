//! The two buttons of a box: TRICK (HOME while a Homing Humbug works) and the bag (C# TreatPlus HudStartPatch, ButtonLookPatch).
use super::{bag_window, fx, Treats};
use crate::canvas::Canvas;
use crate::prelude::*;
use common::season::Sweets;
use common::ui::Kept;
use tor::{CustomButton, CustomButton_ButtonPositions as Grid};

#[derive(Clone)]
pub(crate) struct Pair { trick: CustomButton, bag: CustomButton }

fn of(t: usize) -> &'static Treats { unsafe { &*(t as *const Treats) } }
fn guarded<R>(t: &'static Treats, default: R, f: impl FnOnce() -> R) -> R {
    match guard(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(e) => { t.error(format!("button: {e}")); default }
    }
}
fn me_alive() -> Option<PlayerControl> { now::me().filter(|p| common::net::alive(*p)) }
fn free_to_snap(p: PlayerControl) -> bool { p.CanMove() && !p.inVent() && !p.onLadder() && !p.inMovingPlat() && !p.walkingToVent() }

fn trick_shown(t: &'static Treats) -> bool { now::me().is_some_and(|p| t.wants_home(p) || t.can_trick(p)) }
fn bag_shown(t: &'static Treats) -> bool { t.on() && t.bag_on() && me_alive().is_some_and(|p| t.bag_count(p.PlayerId()) > 0) }

extern "C" fn trick_click(t: usize) { let t = of(t); guarded(t, (), || t.button_pressed()) }
extern "C" fn trick_has(t: usize) -> i32 { let t = of(t); guarded(t, false, || trick_shown(t)) as i32 }
extern "C" fn trick_usable(t: usize) -> i32 {
    let t = of(t);
    guarded(t, false, || now::me().is_some_and(|p| free_to_snap(p) && !(t.wants_home(p) && super::plus::submerged()))) as i32
}
extern "C" fn trick_meeting(t: usize) { let t = of(t); guarded(t, (), || if let Some(p) = t.pair() { p.trick.set_Timer(0.0) }) }
extern "C" fn bag_click(t: usize) { let t = of(t); guarded(t, (), || bag_window::toggle(t)) }
extern "C" fn bag_has(t: usize) -> i32 { let t = of(t); guarded(t, false, || bag_shown(t)) as i32 }
extern "C" fn bag_usable(t: usize) -> i32 { let t = of(t); guarded(t, false, || !Treats::in_meeting()) as i32 }
extern "C" fn bag_meeting(t: usize) { let t = of(t); guarded(t, (), || { if let Some(p) = t.pair() { p.bag.set_Timer(0.0) } bag_window::close(t) }) }

impl Treats {
    pub(crate) fn pair(&self) -> Option<Pair> { self.buttons.borrow().clone() }

    /// With every new HUD. A second box in the same game stands one row higher (C# puts both on the same spot).
    pub(crate) fn build_buttons(&'static self, hud: HudManager) {
        let up = common::season::row(self.kind()) as f32;
        let id = self as *const Treats as usize;
        let trick = CustomButton::new(&host::action(trick_click, id), &host::func_bool(trick_has, id), &host::func_bool(trick_usable, id), &host::action(trick_meeting, id),
            trick_icon(self), Grid::lowerRowLeft() + v3(0.0, up, 0.0), hud, None, false, "TRICK");
        let bag = CustomButton::new(&host::action(bag_click, id), &host::func_bool(bag_has, id), &host::func_bool(bag_usable, id), &host::action(bag_meeting, id),
            fx::menu_icon(self), v3(-4.0, 1.0 + up, 0.0), hud, None, false, "BAG");
        for b in [&trick, &bag] { b.set_MaxTimer(0.0); b.set_Timer(0.0); }
        *self.buttons.borrow_mut() = Some(Pair { trick, bag });
    }
    /// Words and picture, after the game and The Other Roles have painted theirs.
    pub(crate) fn dress_buttons(&'static self) {
        let Some(p) = self.pair() else { return };
        let Some(me) = now::me() else { return };
        let (icon, word) = if self.wants_home(me) { (home_icon(), say("HEIM", "HOME")) } else { (trick_icon(self), "TRICK") };
        if icon.alive() { p.trick.set_Sprite(icon); }
        if !p.trick.buttonText().is(word) { p.trick.set_buttonText(word); }
        let n = self.bag_count(me.PlayerId());
        let text = format!("{} ({n})", say("TÜTE", "BAG"));
        if !p.bag.buttonText().is(&text) { p.bag.set_buttonText(text.as_str()); }
        if !bag_shown(self) { p.bag.setActive(false); }
    }
}

static ICONS: Kept = Kept::new();
fn trick_icon(t: &Treats) -> Sprite {
    ICONS.or(if t.flavor.sweet() == super::Sweet::Cookie { 1 } else { 0 }, || {
        let mut c = Canvas::new(128, 128);
        t.flavor.draw_trick(&mut c);
        c.outline(Color::new(0.08, 0.04, 0.1, 1.0), 3);
        c.sprite(1.0)
    })
}
/// The candy cane of the way home.
fn home_icon() -> Sprite {
    ICONS.or(2, || {
        let mut c = Canvas::new(128, 128);
        let (red, white) = (Color::new(0.88, 0.12, 0.16, 1.0), Color::new(0.98, 0.96, 0.94, 1.0));
        let mut path: Vec<(f32, f32)> = (0..=20).map(|i| (44.0, 14.0 + i as f32 * 3.6)).collect();
        for i in 1..=16 {
            let a = std::f32::consts::PI - i as f32 / 16.0 * std::f32::consts::PI;
            path.push((64.0 + 20.0 * a.cos(), 86.0 + 20.0 * a.sin()));
        }
        for i in 1..path.len() { c.line(path[i - 1].0, path[i - 1].1, path[i].0, path[i].1, 15.0, white); }
        for i in 1..path.len() { if (i / 3) % 2 == 0 { c.line(path[i - 1].0, path[i - 1].1, path[i].0, path[i].1, 15.0, red); } }
        c.outline(Color::new(0.08, 0.04, 0.1, 1.0), 3);
        c.sprite(1.0)
    })
}
