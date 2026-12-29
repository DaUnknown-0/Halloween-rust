//! A button on the grid of The Other Roles, built with every new HUD (C#: `new CustomButton` in the HudManager.Start patches).
use crate::shared::*;
use tor::CustomButton;

pub(crate) struct Spec {
    pub click: fn(), pub shown: fn() -> bool, pub usable: fn() -> bool, pub meeting: fn(),
    pub icon: fn() -> Sprite, pub at: fn() -> Vector3, pub key: KeyCode, pub text: fn() -> &'static str,
    /// Cooldown and the first one, when it is built.
    pub cooldown: fn() -> f32, pub first: fn() -> f32,
}
pub(crate) struct Button { spec: Spec, b: MainCell<RefCell<Option<CustomButton>>> }
static ALL: MainCell<RefCell<Vec<&'static Button>>> = MainCell::new(RefCell::new(Vec::new()));

fn of(b: usize) -> &'static Button { unsafe { &*(b as *const Button) } }
fn run<R>(b: usize, or: R, f: impl FnOnce(&Spec) -> R) -> R {
    let s = &of(b).spec;
    guard(std::panic::AssertUnwindSafe(|| f(s))).unwrap_or_else(|e| { SEASON.error(format!("[Buttons] {}: {e}", (s.text)())); or })
}
extern "C" fn click(b: usize) { run(b, (), |s| (s.click)()) }
extern "C" fn shown(b: usize) -> i32 { run(b, false, |s| (s.shown)()) as i32 }
extern "C" fn usable(b: usize) -> i32 { run(b, false, |s| (s.usable)()) as i32 }
extern "C" fn meeting(b: usize) { run(b, (), |s| (s.meeting)()) }

pub(crate) fn i_can_move() -> bool { now::me().is_some_and(|p| p.CanMove()) }

impl Button {
    pub const fn new(spec: Spec) -> Button { Button { spec, b: MainCell::new(RefCell::new(None)) } }
    /// Once, when the mod loads.
    pub fn open(&'static self) { ALL.borrow_mut().push(self) }
    fn build(&'static self, hud: HudManager) {
        let s = &self.spec;
        let icon = (s.icon)().live().or_else(|| hud.KillButton().live().and_then(|k| k.graphic().live()).map(|g| g.sprite())).unwrap_or(Sprite::NULL);
        let id = self as *const Button as usize;
        let (c, sh, us, me) = (host::action(click, id), host::func_bool(shown, id), host::func_bool(usable, id), host::action(meeting, id));
        let b = CustomButton::new(&c, &sh, &us, &me, icon, (s.at)(), hud, Some(s.key.0), false, (s.text)());
        b.set_MaxTimer((s.cooldown)());
        b.set_Timer((s.first)());
        // the label is a copy of the one on the kill button and brings its translator along
        if let Some(t) = b.actionButtonLabelText().live().and_then(|l| l.gameObject().get::<TextTranslatorTMP>().live()) { t.set_enabled(false); }
        *self.b.borrow_mut() = Some(b);
    }
    pub fn get(&self) -> Option<CustomButton> { self.b.borrow().clone() }
    pub fn with<R>(&self, f: impl FnOnce(&CustomButton) -> R) -> Option<R> { self.get().map(|b| f(&b)) }
    pub fn restart(&self) { self.with(|b| b.set_Timer(b.MaxTimer())); }
    pub fn label(&self, text: &str) { self.with(|b| if !b.buttonText().is(text) { b.set_buttonText(text) }); }
}

patch! { HUD = HudManager::M_Start, (this: HudManager); postfix @LOW {
    let l = ALL.borrow().clone();
    for b in l { if let Err(e) = guard(|| b.build(this)) { SEASON.error(format!("[Buttons] {}: {e}", (b.spec.text)())); } }
} }

il2::on_test! {
    // hsbutton <part of the text>: clicks it when the game would let him; hscool: no more waiting
    "hsbutton" => |a| {
        let word = a.first().copied().unwrap_or("?").to_lowercase();
        let Some(b) = ALL.borrow().iter().copied().find(|b| (b.spec.text)().to_lowercase().contains(&word)) else { return "no such button".into() };
        let Some(c) = b.get() else { return "not built".into() };
        let (shown, usable, before) = ((b.spec.shown)(), (b.spec.usable)(), c.Timer());
        if shown && usable && before <= 0.0 { c.set_Timer(-1.0); c.onClickEvent(); }
        format!("shown {shown} usable {usable} timer {before:.1} -> {:.1} max {:.1} says '{}'", c.Timer(), c.MaxTimer(), c.buttonText().to_string())
    };
    "hscool" => |_| { for b in ALL.borrow().iter() { b.with(|c| c.set_Timer(0.0)); } String::new() };
}
