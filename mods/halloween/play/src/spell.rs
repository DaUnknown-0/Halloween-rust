//! The Guesser spell (C# `HwGuessSpell`): a plate that dies while the meeting is still voting is a shot of the Guesser. Local only.
use crate::shared::*;
use hw_base::options::look;
use std::collections::BTreeSet;

const GAP: f32 = 1.5;
static WAV: &[u8] = include_bytes!("../../../halloween_res/sfx_avada.wav");

struct State { dead: RefCell<BTreeSet<u8>>, last: Cell<f32>, plays: Cell<u32> }
static S: MainCell<State> = MainCell::new(State { dead: RefCell::new(BTreeSet::new()), last: Cell::new(-10.0), plays: Cell::new(0) });

fn enabled() -> bool { hw_base::SPELL_SOUND.get() && look::SPELL.bool() && SEASON.host_has() }

patch! { OPENS = MeetingHud::M_Start, (this: MeetingHud); postfix {
    let dead: BTreeSet<u8> = this.playerStates().iter().filter(|c| c.alive() && c.AmDead()).map(|c| c.TargetPlayerId()).collect();
    *S.dead.borrow_mut() = dead;
} }
patch! { SHOT = MeetingHud::M_Update, (this: MeetingHud); postfix {
    let states = this.playerStates();
    if states.is_null() { return; }
    let voting = !matches!(this.state(), MeetingHud_VoteStates::Results | MeetingHud_VoteStates::Proceeding);
    let mut shot = false;
    for card in states.iter() {
        if !card.alive() || !card.AmDead() { continue; }
        let id = card.TargetPlayerId();
        if !S.dead.borrow_mut().insert(id) || !voting { continue; }
        if now::player(id).and_then(now::data).is_some_and(|d| d.IsDead() && !d.Disconnected()) { shot = true; }
    }
    if !shot || engine::time() - S.last.get() < GAP || !enabled() { return; }
    S.last.set(engine::time());
    S.plays.set(S.plays.get() + 1);
    season::hud::play(voice(), 1.1 * 0.8, 0.0);
    SEASON.info("[Halloween] guesser spell sound.");
} }

/// The file of the packages, else the recording that is part of the DLL.
fn voice() -> AudioClip {
    static OWN: MainCell<Held<AudioClip>> = MainCell::new(Held::new(AudioClip::NULL));
    SEASON.cue("avada").get().live().or_else(|| OWN.get().live()).unwrap_or_else(|| {
        let Some(pcm) = wav(WAV) else {
            SEASON.warn("[Halloween] guesser spell: the recording cannot be read.");
            return AudioClip::NULL;
        };
        let c = common::assets::clip("hw_avada", &pcm);
        game::keep(c);
        OWN.set(c);
        c
    })
}
/// Mono, 16 bit (the one recording this has to read).
fn wav(data: &[u8]) -> Option<kit::sound::Pcm> {
    let mut at = 12;
    let mut rate = 0;
    while at + 8 <= data.len() {
        let len = u32::from_le_bytes(data.get(at + 4..at + 8)?.try_into().ok()?) as usize;
        let body = data.get(at + 8..(at + 8 + len).min(data.len()))?;
        match &data[at..at + 4] {
            b"fmt " => {
                if body.get(2..4)? != [1, 0] || body.get(14..16)? != [16, 0] { return None; }
                rate = u32::from_le_bytes(body.get(4..8)?.try_into().ok()?);
            }
            b"data" => {
                let samples = body.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
                return (rate != 0).then_some(kit::sound::Pcm { samples, channels: 1, rate });
            }
            _ => {}
        }
        at += 8 + len + (len & 1);
    }
    None
}

il2::on_test! {
    // spell: state
    "spell" => |_| format!("enabled {} plays {} dead {:?}", enabled(), S.plays.get(), S.dead.borrow());
}

#[cfg(test)]
mod tests {
    #[test]
    fn recording() {
        let p = super::wav(super::WAV).unwrap();
        assert_eq!((p.channels, p.rate), (1, 22050));
        assert!(p.samples.len() > 40_000);
    }
}
