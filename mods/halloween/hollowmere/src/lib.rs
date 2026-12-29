//! Unknown's Halloween: the map Hollowmere Manor.
#![allow(clippy::type_complexity)]
mod angel_moves;
mod angel_time;
mod angels;
mod book;
mod curios;
mod dixi;
mod figure;
mod grave;
mod intro;
mod map;
pub mod net;
mod options;
mod radio_menu;
mod radio_mic;
mod res;
mod ritual;
mod rules;
mod sound;
mod summon;
mod tables;
mod task_skins;
mod upper;
mod world;

use atlas_base::map::Def;
use game::*;
#[cfg(debug_assertions)]
use il2::prelude::*;
pub use intro::eject_doc;
pub use map::{active, KEY};
// for a second map in the same rooms (NOTES.md)
pub use season::dress::{dress, Skin};
pub use task_skins::HOLLOWMERE;
pub use world::{collect, Swap};

pub fn start() {
    options::create();
    world::start();
    curios::start();
    dixi::start();
    upper::start();
    ritual::start();
    summon::start();
    angels::start();
    book::start();
    map::register();
    intro::start();
}
/// What else lives in the manor, after the world stands.
pub(crate) fn modules_built(_d: &Def) {
    grave::build();
    dixi::build();
    ritual::build();
    summon::reset();
    angels::build();
    book::build();
}
/// .. every frame while it stands
pub(crate) fn modules_tick() {
    angels::tick();
    grave::tick();
    dixi::tick();
    curios::tick();
    ritual::tick();
    book::tick();
}
/// .. and before it goes.
pub(crate) fn modules_gone() {
    book::gone();
    summon::gone();
    angels::gone();
    ritual::gone();
    curios::gone();
    dixi::gone();
    grave::gone();
}

il2::on_test! {
    // A click on the use button as a player makes it (our spots listen there), and what is on it.
    "hm_click" => |_| {
        let Some(b) = common::now::hud().and_then(|h| h.UseButton().live()) else { return "no button".into() };
        let label = b.buttonLabelText().live().map_or_else(String::new, |t| t.text().to_string());
        let Some(k) = b.get::<PassiveButton>().live() else { return "not clickable".into() };
        k.OnClick().Invoke();
        format!("clicked '{label}'")
    };
    // A chat line as typed, through the hooks of SendChat.
    "hm_say" => |a| {
        let Some(chat) = common::now::hud().and_then(|h| h.Chat().live()) else { return "no chat".into() };
        let Some(area) = chat.freeChatField().live().and_then(|f| f.textArea().live()) else { return "no chat field".into() };
        area.set_text(a.join(" ")); // the field only: TextBoxTMP.SetText draws a cursor, which fails while the chat is closed
        chat.SendChat();
        "sent".into()
    };
    "hm_menu" => |_| { radio_menu::open(); "menu".into() };
    // What the engine says about the microphone, without recording.
    "hm_mic" => |_| radio_mic::probe();
    // A made-up voice through codec and radio.
    "hm_voice" => |_| { radio_mic::test_voice(); "voice".into() };
    "hm_dixikill" => |_| dixi::test_kill();
    "hm_grave" => |_| grave::test_show();
    "hm_light" => |a| ritual::test_light(a.first().and_then(|k| k.parse().ok()).unwrap_or(0));
    "hm_read" => |a| book::test_read(a.first().and_then(|k| k.parse().ok()).unwrap_or(0));
    "hm_page" => |a| { book::flip(a.first().and_then(|k| k.parse().ok()).unwrap_or(1)); "page".into() };
    "hm_close" => |_| { book::close(); "closed".into() };
    "hm_summon" => |_| summon::state();
    "hm_angels" => |_| angels::test_state();
    "hm_angelkill" => |_| angels::test_kill();
    "hm_report" => |_| angels::test_report();
    "hm_breakout" => |a| angel_moves::test_phase(a.first().and_then(|k| k.parse().ok()).unwrap_or(1));
    "hm_attempt" => |_| summon::test_attempt();
    // The nearest living other player dies, as by a kill of the local one.
    "hm_kill" => |_| {
        let Some(me) = common::now::me() else { return "no player".into() };
        let near = common::now::players().into_iter().filter(|p| !p.same(me) && common::now::data(*p).is_some_and(|d| !d.IsDead()))
            .min_by(|a, b| (a.GetTruePosition() - me.GetTruePosition()).sqr_magnitude().total_cmp(&(b.GetTruePosition() - me.GetTruePosition()).sqr_magnitude()));
        let Some(target) = near else { return "nobody left".into() };
        me.MurderPlayer(target, MurderResultFlags::Succeeded);
        format!("{} dead", common::people::name(target))
    };
}
