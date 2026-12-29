//! For mods outside of this DLL: they ask by the .NET names of the C# version. With The Other Roles in C# they find the classes of our loader
//! (`loader/mods/UnknownsHalloween/Facades.cs`), with the one in Rust the functions down here answer. One call serves both.
//! ```ignore
//! facade::seat(Seat::Xenomorph, Some(player));      // hw-play, whenever it changes hands or is forgotten
//! facade::haunt(ghost);                             // hw-play: the ghost only the killer sees, NULL when it is gone
//! ```
use crate::prelude::*;
use common::collection::{self, Team};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat { Xenomorph, Banshee, Scaredy }
static HOLDERS: MainCell<RefCell<[Option<Gc<PlayerControl>>; 3]>> = MainCell::new(RefCell::new([const { None }; 3]));
/// Who has it, if he is still there.
pub fn holder(s: Seat) -> Option<PlayerControl> { HOLDERS.borrow()[s as usize].as_ref().filter(|p| p.alive()).map(|p| p.get()) }
pub fn is(s: Seat, player: u8) -> bool { holder(s).is_some_and(|p| p.PlayerId() == player) }
pub fn holders() -> [Option<u8>; 3] { [Seat::Xenomorph, Seat::Banshee, Seat::Scaredy].map(|s| holder(s).map(|p| p.PlayerId())) }
/// Notes who has it, for this mod and for everybody who reads `xenomorph`, `banshee` or `carrier` with `active`.
pub fn seat(s: Seat, p: Option<PlayerControl>) {
    let p = p.filter(|p| p.alive());
    HOLDERS.borrow_mut()[s as usize] = p.map(Gc::new);
    if host::api().is_none() { return; }
    let (who, on) = (p.unwrap_or(PlayerControl::NULL), p.is_some());
    let told = guard(|| match s {
        Seat::Xenomorph => { thunk!("sset|UnknownsHalloween.Xenomorph|xenomorph" => (), who => PlayerControl); thunk!("sset|UnknownsHalloween.Xenomorph|active" => (), on => bool) }
        Seat::Banshee => { thunk!("sset|UnknownsHalloween.Banshee|banshee" => (), who => PlayerControl); thunk!("sset|UnknownsHalloween.Banshee|active" => (), on => bool) }
        Seat::Scaredy => { thunk!("sset|UnknownsHalloween.HwScaredyCat|carrier" => (), who => PlayerControl); thunk!("sset|UnknownsHalloween.HwScaredyCat|active" => (), on => bool) }
    });
    if let Err(e) = told { SEASON.error(format!("[{s:?}] the other mods do not know who has it: {e}")); }
}
/// The ghost of `HwHauntedKiller.scare`: a stream guard hides it. Its object is called "Hw_HauntGhost" in every version.
pub fn haunt(ghost: GameObject) {
    if ghost.alive() { common::stream::hide(ghost); }
    if host::api().is_none() || il2::own::active() { return; }
    if let Err(e) = guard(|| thunk!("call|UnknownsHalloween.HwHauntedKiller|Show" => (), ghost => GameObject)) { SEASON.warn(format!("[Haunt] {e}")); }
}

fn give(s: Seat, player: u8) { match s { Seat::Xenomorph => ports::give_xenomorph(player), Seat::Banshee => ports::give_banshee(player), Seat::Scaredy => ports::give_scaredy(player) } }
/// "word\targument\targument" of `Native.Ask`.
fn answer(question: &str) -> String {
    let a: Vec<&str> = question.split('\t').collect();
    let byte = |i: usize| a.get(i).and_then(|x| x.parse::<u8>().ok()).unwrap_or(u8::MAX);
    let word = |i: usize| a.get(i).copied().unwrap_or("");
    match a[0] {
        "give" => { match word(1) { "xenomorph" => give(Seat::Xenomorph, byte(2)), "banshee" => give(Seat::Banshee, byte(2)), "scaredy" => give(Seat::Scaredy, byte(2)), x => SEASON.warn(format!("another mod gives \"{x}\", which nobody here knows.")) } String::new() }
        "scenes" => ports::scene_list().join("\n"),
        "preview" => ports::preview(word(1)),
        "previewfor" => ports::preview_for(word(1), byte(2)),
        x => { SEASON.warn(format!("another mod asks for \"{x}\", which nobody here knows.")); String::new() }
    }
}

// ---- The Other Roles in Rust: the names lead here

il2::own_statics! { pub mod Xenomorph = "UnknownsHalloween.Xenomorph" { xenomorph: PlayerControl = PlayerControl::NULL, active: bool = false } }
il2::own_statics! { pub mod Banshee = "UnknownsHalloween.Banshee" { banshee: PlayerControl = PlayerControl::NULL, active: bool = false } }
il2::own_statics! { pub mod HwScaredyCat = "UnknownsHalloween.HwScaredyCat" { carrier: PlayerControl = PlayerControl::NULL, active: bool = false } }
// That it is there is all anybody asks: the path of the last seconds is kept for the angels of Hollowmere.
il2::own_statics! { mod HollowmereWorld = "UnknownsHalloween.HollowmereWorld" { _positions: Managed = Managed::NULL } }
fn mine(s: Seat) -> bool { now::me().is_some_and(|m| is(s, m.PlayerId())) }
il2::own_fn! { fn set_xenomorph = call "UnknownsHalloween.Xenomorph|SendSetXenomorph|byte"; (id: u8) { give(Seat::Xenomorph, id) } }
il2::own_fn! { fn set_banshee = call "UnknownsHalloween.Banshee|SendSetBanshee|byte"; (id: u8) { give(Seat::Banshee, id) } }
il2::own_fn! { fn set_scaredy = call "UnknownsHalloween.HwScaredyCat|SendSet|byte"; (id: u8) { give(Seat::Scaredy, id) } }
il2::own_fn! { fn local_xenomorph = call "UnknownsHalloween.Xenomorph|IsLocalXenomorph|"; () -> bool { mine(Seat::Xenomorph) } }
il2::own_fn! { fn local_banshee = call "UnknownsHalloween.Banshee|IsLocalBanshee|"; () -> bool { mine(Seat::Banshee) } }
/// A `string[]` of .NET: whoever asks joins it there.
fn lines(l: &[String]) -> Managed { thunk!("call|TorRust.Box|Split" => Managed, Str::new(&l.join("\u{1}")) => Str) }
il2::own_fn! { fn scene_list = call "UnknownsHalloween.HalloweenCostumes|SceneList|"; () -> Managed { lines(&ports::scene_list()) } }
il2::own_fn! { fn preview = call "UnknownsHalloween.HalloweenCostumes|Preview|string"; (key: Str) -> Str { Str::new(&ports::preview(&key.to_string())) } }
il2::own_fn! { fn preview_for = call "UnknownsHalloween.HalloweenCostumes|PreviewFor|string,byte"; (key: Str, player: u8) -> Str { match ports::preview_for(&key.to_string(), player) { s if s.is_empty() => Str::NULL, s => Str::new(&s) } } }

// ---- roles that the Collection or The Other Roles take away

/// The players whom something of ours keeps busy, for mods that hand out roles by themselves.
pub(crate) fn start() {
    season::uc::on_lost(|player, cause| {
        if !now::am_host() { return; }
        for (s, name) in [(Seat::Xenomorph, "Xenomorph"), (Seat::Banshee, "Banshee")] {
            if !is(s, player) { continue; }
            SEASON.info(format!("[Halloween/RoleLoss] player {player} is no longer the {name} ({cause})."));
            give(s, u8::MAX);
        }
    });
    if host::api().is_none() || il2::own::active() { return; }
    let f = net_fn!("System.Func{string,string}", |q: Str| -> Str { Str::new(&answer(&q.to_string())) });
    if let Err(e) = guard(|| thunk!("sset|UnknownsHalloween.Native|Call" => (), &f => &Managed)) { SEASON.error(format!("[Facade] {e}")); }
}

il2::on_test! {
    // hwask <word> ..: as our loader asks; hwnet: the same by the names other mods use
    "hwask" => |a| answer(&a.join("\t"));
    "hwnet" => |_| {
        let scenes = guard(|| thunk!("call|UnknownsHalloween.HalloweenCostumes|SceneList|" => Managed)).map(|l| crate::facade::count(&l));
        let who = guard(|| (thunk!("sget|UnknownsHalloween.Xenomorph|xenomorph" => PlayerControl).live().map(|p| p.PlayerId()), thunk!("sget|UnknownsHalloween.Xenomorph|active" => bool), thunk!("call|UnknownsHalloween.Xenomorph|IsLocalXenomorph|" => bool)));
        let say = guard(|| thunk!("call|UnknownsHalloween.HalloweenCostumes|PreviewFor|string,byte" => Str, Str::new("nothing") => Str, 250u8 => u8).to_string());
        format!("scenes {scenes:?} xenomorph {who:?} preview {say:?} collection {:?}", collection::guests().iter().filter(|g| g.team() != Team::Modifier).map(|g| g.key()).collect::<Vec<_>>())
    };
}
fn count(l: &Managed) -> i32 { thunk!("get|System.Array|Length" => i32, l => &Managed) }
