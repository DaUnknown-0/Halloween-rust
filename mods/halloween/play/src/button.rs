//! Our role and mode buttons on the grid of The Other Roles, built with every new HUD (C#: `new CustomButton` in the HudManager.Start patches).
use crate::shared::*;
use tor::CustomButton;

pub(crate) struct Spec {
    pub click: fn(), pub shown: fn() -> bool, pub usable: fn() -> bool, pub meeting: fn(),
    pub icon: fn() -> Sprite, pub at: fn() -> Vector3, pub key: KeyCode, pub text: fn() -> &'static str,
    /// Seconds and what happens at their end.
    pub effect: Option<(fn() -> f32, fn())>,
    /// Cooldown and the first one, when it is built.
    pub cooldown: fn() -> f32, pub first: fn() -> f32,
    /// A second listener on the button itself: The Other Roles ignores clicks while an effect runs.
    pub also: Option<fn()>,
}
pub(crate) struct Button { spec: Spec, b: MainCell<RefCell<Option<CustomButton>>>, built: MainCell<Cell<bool>> }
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
extern "C" fn over(b: usize) { run(b, (), |s| if let Some((_, f)) = s.effect { f() }) }

pub(crate) fn kill_picture() -> Sprite { now::hud().and_then(|h| h.KillButton().live()).and_then(|k| k.graphic().live()).map_or(Sprite::NULL, |g| g.sprite()) }
pub(crate) fn i_can_move() -> bool { now::me().is_some_and(|p| p.CanMove()) }

impl Button {
    pub const fn new(spec: Spec) -> Button { Button { spec, b: MainCell::new(RefCell::new(None)), built: MainCell::new(Cell::new(false)) } }
    /// Once, when the mod loads.
    pub fn open(&'static self) { ALL.borrow_mut().push(self) }
    fn build(&'static self, hud: HudManager) {
        let s = &self.spec;
        let icon = (s.icon)().live().unwrap_or_else(kill_picture);
        let id = self as *const Button as usize;
        let (c, sh, us, me) = (host::action(click, id), host::func_bool(shown, id), host::func_bool(usable, id), host::action(meeting, id));
        let (at, key, text) = ((s.at)(), if s.key == KeyCode::None { None } else { Some(s.key.0) }, (s.text)());
        let b = match s.effect {
            Some((seconds, _)) => CustomButton::new_Action_Func_Func_Action_Sprite_Vector3_HudManager_Nullable_Boolean_Single_Action_Boolean_String(&c, &sh, &us, &me, icon, at, hud, key, true, seconds(), &host::action(over, id), false, text),
            None => CustomButton::new(&c, &sh, &us, &me, icon, at, hud, key, false, text),
        };
        b.set_MaxTimer((s.cooldown)());
        b.set_Timer((s.first)());
        if let (Some(f), Some(k)) = (s.also, b.actionButton().live().and_then(|a| a.get::<PassiveButton>().live())) {
            k.OnClick().AddListener(unity_action(move || SEASON.step("Buttons", f)));
        }
        // the label is a copy of the one on the kill button and brings its translator along
        if let Some(t) = b.actionButtonLabelText().live().and_then(|l| l.gameObject().get::<TextTranslatorTMP>().live()) { t.set_enabled(false); }
        *self.b.borrow_mut() = Some(b);
        self.built.set(true);
    }
    pub fn get(&self) -> Option<CustomButton> { self.b.borrow().clone() }
    pub fn with<R>(&self, f: impl FnOnce(&CustomButton) -> R) -> Option<R> { self.get().map(|b| f(&b)) }
    pub fn timer(&self) -> f32 { self.with(|b| b.Timer()).unwrap_or(0.0) }
    pub fn set_cooldown(&self, max: f32) { self.with(|b| b.set_MaxTimer(max)); }
    /// MaxTimer and Timer, the way the C# version writes them.
    pub fn reset(&self, max: f32, timer: f32) { self.with(|b| { b.set_MaxTimer(max); b.set_Timer(timer); }); }
    pub fn restart(&self) { self.with(|b| b.set_Timer(b.MaxTimer())); }
    pub fn label(&self, text: &str) { self.with(|b| if !b.buttonText().is(text) { b.set_buttonText(text) }); }
    /// Ends a running effect, the number back in its usual colour.
    pub fn end_effect(&self) {
        self.with(|b| {
            b.set_isEffectActive(false);
            if let Some(a) = b.actionButton().live() { a.cooldownTimerText().set_color(Palette::EnabledColor()); }
        });
    }
}

patch! { HUD = HudManager::M_Start, (this: HudManager); postfix @LOW {
    let l = ALL.borrow().clone();
    for b in l { if let Err(e) = guard(|| b.build(this)) { SEASON.error(format!("[Buttons] {}: {e}", (b.spec.text)())); } }
} }

il2::on_test! {
    // hpress <part of the text>: clicks the button of ours when the game would let him, hcool: no more waiting
    "hpress" => |a| {
        let word = a.first().copied().unwrap_or("?").to_lowercase();
        let Some(b) = ALL.borrow().iter().copied().find(|b| (b.spec.text)().to_lowercase().contains(&word)) else { return "no such button".into() };
        let Some(c) = b.get() else { return "not built".into() };
        let (shown, usable, before) = ((b.spec.shown)(), (b.spec.usable)(), b.timer());
        // the way of a real click: the cooldown, the effect and the second listener included
        if shown && usable && before <= 0.0 {
            c.set_Timer(-1.0);
            c.onClickEvent();
            if let Some(also) = b.spec.also { also(); }
        }
        format!("shown {shown} active {} usable {usable} timer {before:.1} -> {:.1} max {:.1} says '{}'", engine::active_self(c.actionButtonGameObject()), b.timer(), c.MaxTimer(), c.buttonText().to_string())
    };
    // a running effect keeps its time, or waiting for a cooldown would end it
    "hcool" => |_| { for b in ALL.borrow().iter() { b.with(|c| if !c.isEffectActive() { c.set_Timer(0.0) }); } String::new() };
}
