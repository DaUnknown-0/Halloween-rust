//! Nobody walks around as the Xenomorph while the role is in the game. And the look of the role never stays in the outfit the game saves.
use crate::WARDROBE;
use hw_base::facade::{self, Seat};
use hw_base::prelude::*;

const NONE: &str = "hat_NoHat";
struct State { own: RefCell<Option<String>>, role_was_here: Cell<bool>, taken: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { own: RefCell::new(None), role_was_here: Cell::new(false), taken: Cell::new(-9.0) });

fn creature() -> Option<&'static season::wear::Costume> { WARDROBE.costume("xenomorph").filter(|c| c.registered.get()) }
/// Another mod can say that one may turn up as well.
fn locked() -> bool { options::xenomorph::RATE.sel() > 0 || host::data("Unknowns.XenoActive").as_bool() }
fn locked_hat(h: HatData) -> bool { h.alive() && creature().is_some_and(|c| h.ProductId().is(&c.id)) && locked() }

every_frame! { TICK @16; while { WARDROBE.ready() } {
    let (Some(c), Some(saved)) = (creature(), DataManager::Player().some().and_then(|p| p.Customization().some())) else { return };
    let hat = saved.Hat().to_string();
    let role = now::me().is_some_and(|m| facade::is(Seat::Xenomorph, m.PlayerId()));
    if hat != c.id {
        if !hat.is_empty() { *S.own.borrow_mut() = Some(hat); }
        S.role_was_here.set(role);
        return;
    }
    let own = S.own.borrow().clone().unwrap_or_else(|| NONE.into());
    let back = |on_him: bool| { saved.set_Hat(&own[..]); if let Some(m) = now::me().filter(|_| on_him) { m.RpcSetHat(&own[..]); } };
    if role { S.role_was_here.set(true); return back(false); }
    if S.role_was_here.replace(false) { back(true); return SEASON.info(format!("[Halloween] the creature look had reached the saved outfit - restored '{own}'.")); }
    if !locked() || engine::time() - S.taken.get() < 1.0 { return; }
    S.taken.set(engine::time());
    back(true);
    SEASON.info("[Halloween] the Xenomorph costume is locked in this lobby - hat removed.");
    if let (Some(m), Some(chat)) = (now::me(), now::hud().and_then(|h| h.Chat().live())) {
        chat.AddChat(m, say("Das Xenomorph-Kostüm lässt sich nicht tragen, solange die Rolle Xenomorph im Spiel ist.", "The Xenomorph costume cannot be worn while a Xenomorph is enabled."), true);
    }
} }
patch! { TAB = HatsTab::M_OnEnable, (this: HatsTab); postfix @LOW {
    let l = this.ColorChips();
    if l.is_null() || !locked() { return; }
    for c in l.iter().filter(|c| c.alive()) {
        let hat = c.Tag().some().and_then(|t| t.cast::<HatData>().some()).or_else(|| c.Inner().live().map(|h| h.Hat()));
        if !hat.is_some_and(locked_hat) { continue; }
        c.SetUnavailable();
        if let Some(b) = c.Button().live() { b.set_enabled(false); }
    }
} }
patch! { EQUIP = HatsTab::M_ClickEquip, (this: HatsTab); prefix { if locked_hat(this.currentHat()) { Skip } else { Run } } }
