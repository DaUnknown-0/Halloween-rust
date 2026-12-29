//! What one part of Halloween needs from another (the parts do not know each other). The one that has the function hands it in with
//! `hw_base::provide!`, the others call it here; without a provider the answer is the value after `=`. The name in C# stands above each.
//! ```ignore
//! hw_base::provide! { mirrors = mirrors; }      // in the part that has it, at top level
//! for foot in ports::mirrors() { .. }           // anywhere else
//! ```
use season::prelude::*;

#[macro_export]
macro_rules! provide { ($($n:ident = $f:expr;)*) => { il2::on_load! { $($crate::ports::slot::$n.set(Some($f));)* } }; }

common::ports! {
    // ---- hw-looks
    /// HalloweenCostumes.SceneList: "key|Label" of every kill scene.
    fn scene_list() -> Vec<String> = Vec::new();
    /// HalloweenCostumes.Preview: plays a scene here, nobody dies. The answer is for a person.
    fn preview(key: &str) -> String = "Unknown's Halloween has no scenes in this build.".into();
    /// HalloweenCostumes.PreviewFor: the same on the screen of another player, host only.
    fn preview_for(key: &str, player: u8) -> String = "Unknown's Halloween has no scenes in this build.".into();
    /// HalloweenCostumes.PlayNamedScene: `summon_baal`, `angel_a1`, `demon`, with this body colour. False: its pictures are not here.
    fn play_scene(key: &str, color: i32) -> bool = false;
    /// HalloweenCostumes.CostumeHatIds: "hat_Halloween_Freddy", ..
    fn costume_hats() -> Vec<String> = Vec::new();
    /// HalloweenCostumes.CostumeKeyOfHat: "freddy", also for the costumes from the net.
    fn costume_of(hat: &str) -> Option<String> = None;
    /// HalloweenCostumes.HatsRegistered: the hats of the mod can be worn.
    fn hats_ready() -> bool = false;
    /// HwLookMeeting.CandyLead: the bowl of candy takes over this eject, the line above it comes from its own pool.
    fn candy_lead(eject: ExileController) = ();

    // ---- hw-candy
    /// TrickOrTreat.HostEnabled: the menu switch, for everybody in the lobby. `set_treats` is the host's.
    fn treats_on() -> bool = false;
    fn set_treats(on: bool) = ();
    /// TrickOrTreat.poisoned: the Midnight Bonbon took him in this round.
    fn poisoned(player: u8) -> bool = false;
    /// TreatFx.ShowPopup("Lobby Candy") with an effect by chance, for the lobby commands.
    fn lobby_candy() = ();
    /// TreatFx.KindSprite, 0 to 11.
    fn candy_picture(kind: i32) -> Sprite = Sprite::NULL;
    /// CandyBowlEject.Playing: the scene with the bowl runs instead of a normal eject.
    fn candy_eject_plays() -> bool = false;

    // ---- hw-play
    /// Xenomorph.SendSetXenomorph and the others: the host gives the role, 255 takes it away.
    fn give_xenomorph(player: u8) = ();
    fn give_banshee(player: u8) = ();
    fn give_scaredy(player: u8) = ();
    /// Xenomorph.IsTransformed
    fn transformed(player: u8) -> bool = false;
    /// Masquerade.Active: everybody wears a costume.
    fn masquerade_runs() -> bool = false;
    /// ZombieOutbreak.Active, SoleSurvivor.Active: a game mode of ours runs in this round.
    fn outbreak_runs() -> bool = false;
    fn survivor_runs() -> bool = false;
    /// HalloweenModeRules.AllowVent: may he use vents in the mode that runs?
    fn may_vent(player: u8) -> bool = true;
    /// HwMirrors: the foot of every haunted mirror that stands.
    fn mirrors() -> Vec<Vector2> = Vec::new();

    // ---- hw-spooks
    /// Omens.HostEnabled, Spooks.HostEnabled: menu switches like `treats_on`.
    fn omens_on() -> bool = false;
    fn set_omens(on: bool) = ();
    fn spooks_on() -> bool = false;
    fn set_spooks(on: bool) = ();
    /// Omens.CandyFactor: so many times the candies of the host's setting.
    fn candy_factor() -> f32 = 1.0;
    /// PumpkinCarving: what the carving window of the lobby shows.
    fn carving_state() -> CarvingState = CarvingState::default();
    /// What is clicked in it. True: the window of the lobby closes (another one opens).
    fn carving_click(click: CarvingClick) -> bool = false;
    /// PumpkinCarvingUI.LanternImage: the lantern of this player, `size` wide, `at` from the upper left corner.
    fn carving_lantern(parent: GameObject, player: u8, at: Vector2, size: f32) = ();
    /// PumpkinCarvingUI.CarveOpen
    fn carving_open() -> bool = false;

    // ---- hw-play (the games of the lobby)
    /// LobbyGames.CarvingOn: the host lets everybody carve.
    fn carving_on() -> bool = false;
    /// LobbyGames.HasMod: may he take part in the games of the lobby?
    fn lobby_modded(player: u8) -> bool = false;
}

/// `faces`: who has carved, in the order of the player numbers, with their names.
#[derive(Clone, Default, PartialEq)]
pub struct CarvingState { pub version: u32, pub faces: Vec<(u8, String)>, pub voting: bool, pub seconds_left: i32, pub ballots: u32, pub winner: Option<(u8, String)> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CarvingClick { Carve, Vote, StartVote, EndVote, Delete(u8) }
