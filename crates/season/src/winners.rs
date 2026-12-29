//! Which side has won, for the pictures behind the last screen.
use game::GameOverReason;
use tor::WinCondition;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side { Crew, Impostor, Neutral }
pub fn side(why: GameOverReason, who: WinCondition) -> Side {
    use GameOverReason as G;
    let impostors = [G::ImpostorByKill, G::ImpostorBySabotage, G::ImpostorByVote, G::ImpostorDisconnect].contains(&why);
    let crew = [G::HumansByTask, G::HumansByVote, G::HumansDisconnect].contains(&why);
    // Lovers who win together with the crew are its winners
    if who == WinCondition::LoversTeamWin || who == WinCondition::Default && crew { Side::Crew } else if who == WinCondition::Default && impostors { Side::Impostor } else { Side::Neutral }
}
/// Of the game that just ended.
pub fn now() -> Side { side(tor::OnGameEndPatch::gameOverReason(), tor::AdditionalTempData::winCondition()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_has_won() {
        use GameOverReason as G;
        assert_eq!(side(G::ImpostorByKill, WinCondition::Default), Side::Impostor);
        assert_eq!(side(G::HumansByTask, WinCondition::Default), Side::Crew);
        assert_eq!(side(G::ImpostorByKill, WinCondition::LoversTeamWin), Side::Crew);
        assert_eq!(side(G::ImpostorByKill, WinCondition::JesterWin), Side::Neutral);
        assert_eq!(side(GameOverReason(12), WinCondition::Default), Side::Neutral);
    }
}
