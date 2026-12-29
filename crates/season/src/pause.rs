//! "Play without Halloween": a button beside START that switches off for one round what somebody in the lobby cannot have. The values are written
//! down and come back in the next lobby, when the host opens it or the round is over; also after a crash.
//!
//! In the AppDomain ("TORMods.FeaturePause") stands a list with one entry per mod: `object[] { name, Func<int> state, Action pause, Action resume }`.
//! Whoever stands there first draws the button for all of them, so C# and Rust mods share one.
use crate::prelude::*;
use tor::CustomOption;

/// How the host switches a thing off, and what is remembered.
#[derive(Clone, Copy)]
pub enum Switch {
    /// An option of the lobby settings: goes to 0.
    Option(&'static Opt),
    /// A setting of the mod: its name in the memory, is it on, switch it (also has to tell the others).
    Own(&'static str, fn() -> bool, fn(bool)),
}
impl Switch {
    pub fn on(&self) -> bool { match self { Switch::Option(o) => o.created() && o.opt().selection() > 0, Switch::Own(_, on, _) => guard(on).unwrap_or(false) } }
    fn id(&self) -> String { match self { Switch::Option(o) => if o.created() { o.id().to_string() } else { String::new() }, Switch::Own(id, ..) => id.to_string() } }
    fn value(&self) -> i32 { match self { Switch::Option(o) => o.opt().selection(), Switch::Own(_, on, _) => on() as i32 } }
    fn set(&self, v: i32) { match self { Switch::Option(o) => set_option(o.opt(), v), Switch::Own(_, _, set) => set(v > 0) } }
}
/// The way The Other Roles takes when the host clicks it.
pub fn set_option(o: &CustomOption, v: i32) {
    o.set_selection(v.clamp(0, (o.selections().len() as i32 - 1).max(0)));
    let changed = o.onChange();
    if !changed.is_null() { let _ = guard(|| if il2::own::is(&changed) { il2::own::call(&changed) } else { thunk!("call|action|Invoke" => (), &changed => &Managed) }); }
    let _ = guard(|| {
        let Some(row) = o.optionBehaviour().live().filter(|r| r.is::<StringOption>()) else { return };
        let row = row.cast::<StringOption>();
        row.set_oldValue(o.selection());
        row.set_Value(o.selection());
        row.ValueText().set_text(&*o.selections().to_vec().get(o.selection() as usize).map(|v| v.show()).unwrap_or_default());
    });
    let entry = o.entry();
    if entry.is("BepInEx.Configuration.ConfigEntry{int}") { thunk!("set|BepInEx.Configuration.ConfigEntry{int}|Value" => (), &entry => &Managed, o.selection() => i32); }
    CustomOption::ShareOptionChange(o.id() as u32);
}

pub struct State { mine: MainCell<RefCell<Managed>> }
impl State { pub const fn new() -> Self { State { mine: MainCell::new(RefCell::new(Managed::NULL)) } } }
type Memory = Vec<(String, i32)>;
fn parse(text: &str) -> Memory { text.split('|').filter_map(|p| { let (k, v) = p.split_once('=')?; Some((k.to_string(), v.parse().ok()?)) }).collect() }
fn show(m: &Memory) -> String { m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("|") }
fn put(m: &mut Memory, k: &str, v: i32) { match m.iter_mut().find(|e| e.0 == k) { Some(e) => e.1 = v, None => m.push((k.into(), v)) } }

impl Season {
    fn memory(&self) -> &'static host::Setting<String> { (self.is.paused)() }
    fn switches(&self) -> Vec<Switch> { self.lobby.features.borrow().iter().map(|f| f.switch).collect() }
    /// 1: somebody is missing and something is on; 2: something waits to come back
    fn pause_state(&self) -> i32 { if !self.blockers().is_empty() { 1 } else if self.memory().get().is_empty() { 0 } else { 2 } }
    fn pause(&self) {
        let mut m = parse(&self.memory().get());
        for s in self.switches().into_iter().filter(Switch::on) {
            put(&mut m, &s.id(), s.value());
            if let Err(e) = guard(|| s.set(0)) { self.warn(format!("[FeaturePause] {} not switched off: {e}", s.id())); }
        }
        put(&mut m, "preset", CustomOption::preset());
        self.memory().set(show(&m));
        self.info(format!("[FeaturePause] off for this round: {}", show(&m)));
    }
    /// What the host has switched on again himself stays as he set it. Options count for the preset they were switched off in.
    fn resume(&self) {
        let mut m = parse(&self.memory().get());
        if m.is_empty() { return self.memory().set(String::new()); }
        let preset = m.iter().find(|e| e.0 == "preset").map(|e| e.1);
        let other = preset.is_some_and(|p| p != CustomOption::preset());
        let mut back = Vec::new();
        for s in self.switches() {
            let id = s.id();
            let Some(i) = m.iter().position(|e| e.0 == id) else { continue };
            if other && matches!(s, Switch::Option(_)) { continue; }
            let v = m.remove(i).1;
            if s.on() { continue; }
            match guard(|| s.set(v)) { Ok(()) => back.push(format!("{id}={v}")), Err(e) => self.warn(format!("[FeaturePause] {id} not switched on again: {e}")) }
        }
        if !other || m.len() <= 1 { m.clear(); }
        self.memory().set(show(&m));
        self.info(format!("[FeaturePause] back on: {}{}", back.join(", "), if m.is_empty() { String::new() } else { format!("; waiting for preset {}: {}", preset.unwrap_or(0) + 1, show(&m)) }));
    }
    /// Joins the list in the AppDomain. After all features are known.
    pub fn open_pause(&'static self) {
        let s = self;
        let entry = crate::ff::array(&[
            &Managed::text(s.is.short),
            &net_fn!("System.Func{int}", | | -> i32 { s.pause_state() }),
            &net_fn!("action", | | { s.pause() }),
            &net_fn!("action", | | { s.resume() }),
        ]);
        let mut list = host::data(SLOT);
        if list.is_null() { list = crate::ff::list(); host::set_data(SLOT, &list); }
        crate::ff::push(&list, &entry);
        *s.pause.mine.borrow_mut() = entry;
    }
}
const SLOT: &str = "TORMods.FeaturePause";
fn entries() -> Vec<Managed> { crate::ff::items(&host::data(SLOT)).into_iter().filter(|e| crate::ff::len(e) >= 4).collect() }
fn state(e: &Managed) -> i32 { let f = crate::ff::item(e, 1); guard(|| thunk!("call|System.Func{int}|Invoke" => i32, &f => &Managed)).unwrap_or(0) }

// ---- the button

struct Button { go: Held<GameObject>, label: Held<TextMeshPro>, shown: RefCell<String>, fresh: Cell<bool>, at: Cell<f32> }
static B: MainCell<Button> = MainCell::new(Button { go: Held::new(GameObject::NULL), label: Held::new(TextMeshPro::NULL), shown: RefCell::new(String::new()), fresh: Cell::new(false), at: Cell::new(0.0) });
patch! { LOBBY = GameStartManager::M_Start, (this: GameStartManager); when { crate::any() } postfix {
    B.fresh.set(true);
    B.go.set(GameObject::NULL);
    B.label.set(TextMeshPro::NULL);
    B.shown.borrow_mut().clear();
    B.at.set(0.0);
} }
patch! { LOOK = GameStartManager::M_Update, (this: GameStartManager); when { crate::any() } postfix @LAST {
    let t = engine::real_time();
    if t < B.at.get() { return; }
    B.at.set(t + 0.3);
    if let Err(e) = guard(|| look(this)) { B.at.set(t + 5.0); if let Some(s) = crate::all().first() { s.warn(format!("[FeaturePause] {e}")); } }
} }
/// Whoever stands first in the list draws the button for all.
fn drawn_here(first: &Managed) -> bool { crate::all().iter().any(|s| s.pause.mine.borrow().same(first)) }
fn look(lobby: GameStartManager) {
    if now::me().is_none() || now::client().is_none() || now::free_play() { return; }
    if B.fresh.replace(false) && now::am_host() { for s in crate::all() { if !s.memory().get().is_empty() { s.step("FeaturePause", || s.resume()); } } }
    let all = entries();
    let Some(first) = all.first() else { return };
    if !drawn_here(first) { return; }
    let (mut want, mut names) = (0, Vec::new());
    if now::am_host() && lobby.startState() == GameStartManager_StartingStates::NotStarting {
        let l: Vec<_> = all.iter().map(|e| (crate::ff::item(e, 0).as_text().unwrap_or_default(), state(e))).collect();
        want = if l.iter().any(|e| e.1 == 1) { 1 } else if l.iter().any(|e| e.1 == 2) { 2 } else { 0 };
        names = l.into_iter().filter(|e| want > 0 && e.1 == want).map(|e| e.0).collect();
    }
    draw(lobby, want, &names.join(" & "));
}
fn draw(lobby: GameStartManager, want: i32, names: &str) {
    if want == 0 { if engine::active_self(B.go.get()) { B.go.get().SetActive(false); } return; }
    let Some(start) = lobby.StartButton().live() else { return };
    if !B.go.get().alive() { build(start); }
    let go = B.go.get();
    if !engine::active_self(go) { go.SetActive(true); }
    // it hangs beside START, wherever another mod has put that
    let at = start.transform().position() + v3(2.42, 0.0, 0.0);
    if (go.transform().position() - at).magnitude() > 0.01 { go.transform().set_position(at); }
    let (theirs, ours) = (start.get::<Collider2D>(), go.get::<Collider2D>());
    if theirs.alive() && ours.alive() && ours.enabled() != theirs.enabled() { ours.set_enabled(theirs.enabled()); }
    let text = match (want, de()) { (1, true) => format!("Ohne {names}\nspielen"), (1, _) => format!("Play without\n{names}"), (_, true) => format!("{names}\nwieder an"), _ => format!("{names}\nback on") };
    if *B.shown.borrow() == text || !B.label.get().alive() { return; }
    B.label.get().set_text(&*text);
    *B.shown.borrow_mut() = text;
}
fn build(start: PassiveButton) {
    let go = instantiate(start.gameObject(), start.transform().parent());
    go.set_name("FeaturePauseButton");
    go.transform().set_localScale(start.transform().localScale() * 0.72);
    // both would write their own text and place again
    for t in go.all_in_children::<TextTranslatorTMP>(true).iter() { UObject::DestroyImmediate(t); }
    for a in go.all_in_children::<AspectPosition>(true).iter() { UObject::DestroyImmediate(a); }
    let label = go.get_in_children::<TextMeshPro>(true);
    if label.alive() {
        label.set_enableAutoSizing(true);
        label.set_fontSizeMin(1.0);
        label.set_fontSizeMax(label.fontSize() * 0.75);
        label.set_enableWordWrapping(false);
        label.set_margin(Vector4::ZERO);
        label.set_alignment(TextAlignmentOptions::Center);
        let (face, rt) = (go.get::<BoxCollider2D>(), label.rectTransform());
        let own = rt.lossyScale();
        if face.alive() && own.x > 0.0 && own.y > 0.0 {
            let s = go.transform().lossyScale();
            for f in [RectTransform::set_anchorMin, RectTransform::set_anchorMax, RectTransform::set_pivot] { f(rt, v2(0.5, 0.5)); }
            rt.set_sizeDelta(v2(face.size().x * s.x * 0.9 / own.x, face.size().y * s.y * 0.8 / own.y));
            let mid = go.transform().TransformPoint(face.offset().xy0());
            rt.set_position(v3(mid.x, mid.y, rt.position().z));
        }
    }
    let press = go.get::<PassiveButton>();
    press.set_OnClick(Button_ButtonClickedEvent::new());
    press.OnClick().AddListener(unity_action(pressed));
    press.SetButtonEnableState(true);
    B.shown.borrow_mut().clear();
    B.go.set(go);
    B.label.set(label);
}
fn pressed() {
    if !now::am_host() { return; }
    let l: Vec<_> = entries().into_iter().map(|e| { let s = state(&e); (e, s) }).collect();
    let pause = l.iter().any(|e| e.1 == 1);
    for (e, s) in &l {
        if *s != if pause { 1 } else { 2 } { continue; }
        let f = crate::ff::item(e, if pause { 2 } else { 3 });
        if let Err(x) = guard(|| thunk!("call|action|Invoke" => (), &f => &Managed)) { if let Some(s) = crate::all().first() { s.warn(format!("[FeaturePause] {x}")); } }
    }
    B.at.set(0.0);
}

il2::on_test! {
    // pause press: the button; pause: what it would do
    "pause" => |a| {
        // every mod hears this, but only one of them has the button
        if a.first() == Some(&"press") && entries().first().is_some_and(drawn_here) { pressed(); }
        let l = crate::all().iter().map(|s| format!("{} state {} memory '{}'", s.is.short, s.pause_state(), s.memory().get())).collect::<Vec<_>>().join(" | ");
        format!("{l} button '{}' {}", B.shown.borrow().replace('\n', " "), engine::active_self(B.go.get()))
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory() {
        let mut m = parse("1785=3|treats=1||x|preset=0|bad=y");
        assert_eq!(m, vec![("1785".into(), 3), ("treats".into(), 1), ("preset".into(), 0)]);
        put(&mut m, "1785", 2);
        put(&mut m, "omens", 1);
        assert_eq!(show(&m), "1785=2|treats=1|preset=0|omens=1");
        assert!(parse("").is_empty());
    }
}
