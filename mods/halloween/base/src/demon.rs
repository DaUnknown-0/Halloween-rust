//! Whom the demon of a pentagram has taken: Ravenhollow and the Manor share the list (`GraveyardWorld.DemonVictims`), and the deaths of this mod
//! that no player caused hang on `season::cause`.
use crate::prelude::*;
use season::cause::{self, Cause};

static VICTIMS: MainCell<RefCell<Vec<u8>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn is_victim(player: u8) -> bool { VICTIMS.borrow().contains(&player) }
/// On every client, before he dies: no scene of the game, the demon stands as his killer.
pub fn add(player: u8) { if !is_victim(player) { VICTIMS.borrow_mut().push(player); } }
/// `add`, and on his own screen the hand out of the pit (`MarkVictim`).
pub fn took(player: u8) {
    add(player);
    let Some(me) = now::me().filter(|m| m.PlayerId() == player) else { return };
    let color = now::data(me).map_or(0, |d| d.DefaultOutfit().ColorId());
    SEASON.step("Ritual", || if !ports::play_scene("demon", color) { SEASON.info("[Halloween/Graveyard] demon kill scene not delivered yet - no overlay"); });
}
/// `took` with a scene of its own ("summon_baal"); without its pictures the hand.
pub fn took_with(player: u8, scene: &str) {
    if let Some(me) = now::me().filter(|m| m.PlayerId() == player) {
        let color = now::data(me).map_or(0, |d| d.DefaultOutfit().ColorId());
        if guard(|| ports::play_scene(scene, color)).unwrap_or(false) { return add(player); }
    }
    took(player)
}
/// The list is for one round only; a map with a pentagram also empties it when it is built.
pub fn clear() { VICTIMS.borrow_mut().clear() }
patch_tor! { RESET = tor::RPCProcedure::M_resetVariables, (); postfix { clear() } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { clear() } }

static BONBON: Cause = Cause { of: &SEASON, name: "Midnight Bonbon", hit: |id| ports::poisoned(id), says: &[
    ("It was wrapped so nicely. Silver foil, a violet shimmer... nobody wraps a candy like that unless it is a trap.", "So hübsch eingewickelt. Silberfolie, violetter Schimmer ... so packt man nur eine Falle ein."),
    ("Midnight Bonbon. Tastes like dark chocolate, regret and a little bit of afterlife.", "Midnight Bonbon. Schmeckt nach Zartbitter, Reue und ein bisschen Jenseits."),
    ("Mom always said: never take candy from strangers. She never said anything about candy just lying around.", "Mama hat immer gesagt: Nimm keine Süßigkeiten von Fremden. Von herumliegenden hat sie nichts gesagt."),
    ("No impostor needed. I managed this all by myself, with one single bite.", "Dafür brauchte es keinen Impostor. Das habe ich ganz allein geschafft, mit einem einzigen Bissen."),
] };
static DEMON: Cause = Cause { of: &SEASON, name: "The Demon", hit: is_victim, says: &[
    ("Five candles, one circle, zero common sense. The Demon only had to wait.", "Fünf Kerzen, ein Kreis, null Verstand. The Demon musste nur warten."),
    ("Pro tip: when the floor starts glowing red, do not stand on it.", "Kleiner Tipp: Wenn der Boden rot glüht, stell dich nicht drauf."),
    ("I wanted to see what happens when all the candles burn. Now I know. It has horns.", "Ich wollte wissen, was passiert, wenn alle Kerzen brennen. Jetzt weiß ich es. Es hat Hörner."),
    ("Nobody killed me. Something came up from below and took me with it.", "Mich hat niemand getötet. Etwas kam von unten herauf und hat mich mitgenommen."),
] };
pub(crate) fn start() {
    cause::add(&BONBON);
    cause::add(&DEMON);
    cause::doom(|id| ports::poisoned(id).then(|| "<color=#B98CFF>Midnight Bonbon</color>".into()));
    cause::doom(|id| is_victim(id).then(|| "<color=#C0392B>The Demon</color>".into()));
}

il2::on_test! {
    // demon <player>|clear
    "demon" => |a| { match a.first() { Some(&"clear") => clear(), Some(p) => took(p.parse().unwrap_or(0)), None => {} } format!("{:?}", VICTIMS.borrow()) };
}
