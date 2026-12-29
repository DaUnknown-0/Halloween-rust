//! The line under the top of the screen of the two summonings (Hollowmere and the winter manor): four seconds, gone in a meeting.
use crate::prelude::*;

struct Toast { root: Gc<GameObject>, text: Gc<TextMeshProUGUI>, fade: Gc<CanvasGroup>, until: f32 }
static TOAST: MainCell<RefCell<Option<Toast>>> = MainCell::new(RefCell::new(None));
pub fn show(text: &str) {
    let have = TOAST.borrow().as_ref().filter(|t| t.root.alive()).map(|t| (t.root.get(), t.text.get(), t.fade.get()));
    let (root, label, fade) = have.unwrap_or_else(|| {
        let root = common::ui::canvas("SeasonToast", 8800, false);
        let panel = common::ui::panel(root, v2(900.0, 96.0), v2(0.5, 1.0), v2(0.5, 1.0), v2(0.0, -120.0));
        let label = common::ui::label(panel, "", 32.0, Color::WHITE, common::ui::FILL, Vector2::ZERO, v2(-40.0, -10.0), TextAlignmentOptions::Center);
        let fade = root.add::<CanvasGroup>();
        fade.set_blocksRaycasts(false);
        (root, label, fade)
    });
    common::ui::set_text(label, text);
    fade.set_alpha(1.0);
    root.SetActive(true);
    *TOAST.borrow_mut() = Some(Toast { root: Gc::new(root), text: Gc::new(label), fade: Gc::new(fade), until: engine::time() + 4.0 });
}
every_frame! { TOASTS; while { TOAST.borrow().as_ref().is_some_and(|t| t.root.alive() && t.root.activeSelf()) } {
    let Some((root, fade, until)) = TOAST.borrow().as_ref().map(|t| (t.root.get(), t.fade.get(), t.until)) else { return };
    let left = until - engine::time();
    if left <= 0.0 || MeetingHud::Instance().alive() { root.SetActive(false); return; }
    fade.set_alpha((left / 0.5).clamp(0.0, 1.0));
} }
/// The world of the summoning goes.
pub fn gone() {
    let t = TOAST.borrow_mut().take();
    if let Some(t) = t { if t.root.alive() { UObject::Destroy(t.root.get()); } }
}
