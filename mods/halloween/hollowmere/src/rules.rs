//! Which being answers the pentagram (C# HollowmereSummonRules). The numbers of the candles count from the top one clockwise, 1 to 5.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Being { Diablo, Baal, Mephisto, Tyrael, Castiel, Bobby, Ghost, Cthulhu, ShadowPact }
use Being::*;

pub const ALL: [Being; 9] = [Diablo, Baal, Mephisto, Tyrael, Castiel, Bobby, Ghost, Cthulhu, ShadowPact];
pub const EASY_GOOD: [u8; 5] = [4, 1, 3, 5, 2];
pub const PACT_CODE: [u8; 5] = [2, 5, 1, 4, 3];
/// The order that calls exactly this being, in the hard mode.
pub const HARD_CODES: [(Being, [u8; 5]); 7] = [
    (Diablo, [1, 2, 3, 4, 5]), (Baal, [5, 4, 3, 2, 1]), (Mephisto, [1, 3, 5, 2, 4]), (Tyrael, [4, 2, 5, 3, 1]),
    (Castiel, [4, 1, 3, 5, 2]), (Bobby, [4, 5, 1, 2, 3]), (Cthulhu, [2, 4, 1, 5, 3]),
];
const DEMONS: [Being; 4] = [Diablo, Baal, Mephisto, Cthulhu];

impl Being {
    pub fn is_demon(self) -> bool { DEMONS.contains(&self) }
}
/// The hard codes of a being, for the book.
pub fn code(b: Being) -> Option<[u8; 5]> { HARD_CODES.iter().find(|c| c.0 == b).map(|c| c.1) }
/// Only traitors find the page of the pact, and only in a book that opens at all.
pub fn show_pact_page(impostor: bool, book_allowed: bool) -> bool { impostor && book_allowed }

/// `mode`: 0 easy, 1 hard. `random(n)`: 0 .. n-1.
pub fn pick(mode: i32, order: &[u8], has_read: bool, impostor: bool, mut random: impl FnMut(usize) -> usize) -> Being {
    if !has_read { return Ghost; }
    if impostor && order == PACT_CODE { return ShadowPact; }
    if mode == 0 {
        return if order == EASY_GOOD { [Tyrael, Castiel, Bobby][random(3)] } else { DEMONS[random(DEMONS.len())] };
    }
    HARD_CODES.iter().find(|c| order == c.1).map_or_else(|| DEMONS[random(DEMONS.len())], |c| c.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_answers() {
        assert_eq!(pick(0, &EASY_GOOD, false, false, |_| 0), Ghost);
        assert_eq!(pick(0, &PACT_CODE, true, true, |_| 0), ShadowPact);
        assert_eq!(pick(0, &PACT_CODE, true, false, |_| 0), Diablo);
        assert_eq!(pick(0, &EASY_GOOD, true, false, |n| n - 1), Bobby);
        assert_eq!(pick(0, &[1, 2, 3], true, false, |n| n - 1), Cthulhu);
        for (b, c) in HARD_CODES { assert_eq!(pick(1, &c, true, false, |_| 0), b); }
        assert_eq!(pick(1, &[1, 2], true, false, |_| 2), Mephisto);
        assert!(Cthulhu.is_demon() && !Ghost.is_demon() && !ShadowPact.is_demon());
    }
}
