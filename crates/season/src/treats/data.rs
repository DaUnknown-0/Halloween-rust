//! The pure half of the treats: effects and their tables, the rules of a lobby, the draw of a round, and what the running effects
//! add up to. No game call in here, so the tests can run it.
use crate::dice::Seeded;

macro_rules! effects {
    ($($v:ident = $candy_name:literal, $cookie_name:literal;)*) => {
        /// The numbers are the ones on the wire and in the mask of the rules.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(u8)]
        pub enum Fx { $($v),* }
        impl Fx {
            pub const ALL: &[Fx] = &[$(Fx::$v),*];
            pub fn from_u8(n: u8) -> Option<Fx> { Fx::ALL.get(n as usize).copied() }
            /// The name in the game.
            pub fn name(self, sweet: Sweet) -> &'static str { match self { $(Fx::$v => if sweet == Sweet::Cookie { $cookie_name } else { $candy_name }),* } }
        }
    };
}
effects! {
    IronTaffy = "Iron Taffy", "Iron Gingerbread";
    SugarRush = "Sugar Rush", "Sugar Rush";
    CinnamonStick = "Cinnamon Stick", "Cinnamon Stick";
    NightOwl = "Night Owl", "Snow Owl";
    ShortcutCaramel = "Shortcut Caramel", "Shortcut Shortbread";
    PrizeInside = "Prize Inside", "Advent Surprise";
    GuidingMint = "Guiding Mint", "Guiding Star";
    LuckyLolly = "Lucky Lolly", "Lucky Almond";
    EchoDrop = "Echo Drop", "Sleigh Bells";
    RockCandy = "Rock Candy", "Fruitcake";
    FogFudge = "Fog Fudge", "Snow Flurry";
    ExtraChore = "Extra Chore", "Lump of Coal";
    Hiccups = "Hiccups", "Hiccups";
    LightsOut = "Lights Out", "Blown Candle";
    Earmuffs = "Earmuffs", "Earmuffs";
    Jinkies = "Jinkies", "Mulled Wine";
    Butterfingers = "Butterfingers", "Frozen Fingers";
    Glowing = "Glowing", "Fairy Lights";
    CrowCompany = "Crow Company", "Crow Company";
    Gobstopper = "Gobstopper", "Hard Nut";
    HardCandy = "Hard Candy", "Stale Stollen";
    Brittle = "Brittle", "Brittle";
    Nausea = "Nausea", "Eggnog";
    Regurgitate = "Regurgitate", "Sour Stomach";
    VolatileStarlight = "Volatile Starlight", "Sparkler";
    NothingQ = "Nothing?", "Nothing?";
    SwapSweet = "Swap Sweet", "Swap Cookie";
    ShrinkSherbet = "Shrink Sherbet", "Elf Cookie";
    BigBite = "Big Bite", "Big Bite";
    DoubleDip = "Double Dip", "Double Decker";
    CandyCornCompass = "Candy Corn Compass", "Reindeer Compass";
    PeekAPop = "Peek-a-Pop", "Snow Globe";
    StickyToffee = "Sticky Toffee", "Sticky Honey";
    VentMint = "Vent Mint", "Chimney Mint";
    FizzPop = "Fizz Pop", "Fresh Snow";
    HomingHumbug = "Homing Humbug", "Homing Humbug";
    TattletaleTaffy = "Tattletale Taffy", "Tattletale Tinsel";
    BrainFreeze = "Brain Freeze", "Brain Freeze";
    ReverseGummy = "Reverse Gummy", "Black Ice";
    WrapperTrail = "Wrapper Trail", "Crumb Trail";
    SugarCrash = "Sugar Crash", "Sugar Crash";
    CopycatCaramel = "Copycat Caramel", "Copycat Cookie";
    GhostlyGum = "Ghostly Gum", "Frosted Glass";
    // the Christmas box has eight of its own
    SnowmanDisguise = "Snowman Disguise", "Snowman Disguise";
    SnowballPocket = "Snowball Pocket", "Snowball Pocket";
    HotChocolate = "Hot Chocolate", "Hot Chocolate";
    FrostBreath = "Frost Breath", "Frost Breath";
    NaughtyList = "Naughty List", "Naughty List";
    ThinIce = "Thin Ice", "Thin Ice";
    Avalanche = "Avalanche", "Avalanche";
    FrozenPole = "Frozen Pole", "Frozen Pole";
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sweet { Candy, Cookie }

impl Sweet {
    /// How many effects the box of this mod has.
    pub fn count(self) -> usize { if self == Sweet::Candy { Fx::GhostlyGum as usize + 1 } else { Fx::ALL.len() } }
    pub fn all_effects(self) -> u64 { (1u64 << self.count()) - 1 }
    /// The word in "Disabled Effects" of the config: the name of the C# enum.
    pub fn config_name(self, fx: Fx) -> String {
        match (self, fx) {
            (Sweet::Cookie, Fx::RockCandy) => "Fruitcake".into(),
            (Sweet::Cookie, Fx::HardCandy) => "StaleStollen".into(),
            (Sweet::Cookie, Fx::CandyCornCompass) => "ReindeerCompass".into(),
            _ => format!("{fx:?}"),
        }
    }
}

/// Twelve kinds of sweets to look at, the thirteenth is the deadly one.
pub const KINDS: usize = 12;
pub const POISON_KIND: u8 = 12;
pub const ALL_KINDS: u16 = (1 << KINDS) - 1;
/// An effect byte on the wire that is none: the deadly one, and the Hot Chocolate that sends a bad cookie back.
pub const FX_POISON: u8 = 250;
pub const FX_BLOCKED: u8 = 249;
/// Indices of a treat that lay nowhere.
pub const IDX_DIRECT: u8 = 255;
pub const IDX_BAG: u8 = 254;
pub const IDX_SHOCK: u8 = 253;

impl Fx {
    /// Seconds of a timed effect, 0 for those that do their work at once or last meetings.
    pub fn seconds(self) -> f32 {
        use Fx::*;
        match self {
            SugarRush | PeekAPop => 5.0,
            GuidingMint | Jinkies | Nausea | GhostlyGum | FrostBreath => 20.0,
            EchoDrop | LightsOut | ReverseGummy => 10.0,
            RockCandy | Butterfingers | CrowCompany | SwapSweet | WrapperTrail | Avalanche => 30.0,
            FogFudge | Hiccups | Earmuffs | Glowing => 60.0,
            NothingQ => 12.0,
            CandyCornCompass | FizzPop => 15.0,
            BrainFreeze => 3.0,
            SugarCrash | ThinIce => 40.0,
            DoubleDip | TattletaleTaffy => f32::MAX,
            _ => 0.0,
        }
    }
    /// Lasts whole meetings instead of seconds.
    pub fn round(self) -> bool {
        use Fx::*;
        matches!(self, IronTaffy | CinnamonStick | NightOwl | Gobstopper | HardCandy | Brittle | ShrinkSherbet | BigBite | StickyToffee | VentMint | HomingHumbug
            | SnowmanDisguise | SnowballPocket | HotChocolate | FrozenPole)
    }
    /// Ends after the meeting it works in.
    pub fn meeting_bound(self) -> bool { matches!(self, Fx::DoubleDip | Fx::TattletaleTaffy) }
    /// Good (green), bad (red) or odd (purple).
    pub fn tint(self) -> (f32, f32, f32) {
        use Fx::*;
        match self {
            IronTaffy | SugarRush | CinnamonStick | NightOwl | ShortcutCaramel | PrizeInside | GuidingMint | LuckyLolly | EchoDrop | DoubleDip | CandyCornCompass | PeekAPop | StickyToffee | VentMint | FizzPop | HomingHumbug
                | SnowmanDisguise | SnowballPocket | HotChocolate | FrostBreath => (0.55, 1.0, 0.45),
            RockCandy | FogFudge | ExtraChore | Hiccups | LightsOut | Earmuffs | Jinkies | Butterfingers | Glowing | CrowCompany | Gobstopper | TattletaleTaffy | BrainFreeze | ReverseGummy | WrapperTrail
                | NaughtyList | ThinIce | Avalanche | FrozenPole => (1.0, 0.45, 0.4),
            _ => (0.85, 0.6, 1.0),
        }
    }
    /// What Hot Chocolate keeps away.
    pub fn bad(self) -> bool { let t = self.tint(); t.0 > 0.9 && t.1 < 0.5 }
    /// Passes on another effect.
    pub fn stand_in(self) -> bool { matches!(self, Fx::VolatileStarlight | Fx::CopycatCaramel) }
}

/// What one eaten effect does to a player until it ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Active {
    pub id: u32,
    pub owner: u8,
    pub fx: Fx,
    pub imp: bool,
    pub p1: u8,
    pub left: f32,
    pub meetings: i32,
    pub round: bool,
    pub used: bool,
    /// Gobstopper: the meetings the player had. -1: nothing saved.
    pub saved: i32,
    /// Hiccups: the next one.
    pub next: f32,
    pub started: f32,
    /// Vent Mint: he is inside.
    pub entered: bool,
    /// Snowball Pocket: balls left. Avalanche: balls fallen.
    pub count: i32,
    /// Snowman and Thin Ice: seconds he has stood still.
    pub still: f32,
    pub last: (f32, f32),
}
impl Active {
    pub fn new(owner: u8, fx: Fx, imp: bool, p1: u8, now: f32) -> Active {
        Active { id: 0, owner, fx, imp, p1, left: 0.0, meetings: 0, round: false, used: false, saved: -1, next: 0.0, started: now, entered: false, count: 0, still: 0.0, last: (0.0, 0.0) }
    }
}

// ---- what runs adds up

/// Factor on the movement. `stuck` comes from killing a Sticky Toffee eater, `slow` from a snowball.
pub fn speed(list: &[Active], avalanche_slow: bool) -> f32 {
    use Fx::*;
    let mut m = 1.0f32;
    for a in list {
        match a.fx {
            SugarRush => m *= 1.4,
            CinnamonStick => m *= 1.08,
            RockCandy => m *= 0.7,
            HardCandy => m *= 0.9,
            Brittle => m *= 1.15,
            Nausea => m *= 1.2,
            ShrinkSherbet => m *= 1.05,
            BigBite => m *= 0.95,
            BrainFreeze => m = 0.0,
            SugarCrash => m *= if a.left > 20.0 { 1.3 } else { 0.7 },
            Avalanche if avalanche_slow => m *= 0.6,
            _ => {}
        }
    }
    m
}
/// Factor on the sight and whether the lights are out.
pub fn vision(list: &[Active]) -> (f32, bool) {
    use Fx::*;
    let (mut m, mut out) = (1.0f32, false);
    for a in list {
        match a.fx {
            NightOwl => m *= 1.2,
            FogFudge => m *= 0.75,
            Brittle => m *= 0.8,
            LightsOut => out = true,
            NothingQ if a.p1 == 1 => m *= 0.4,
            _ => {}
        }
    }
    (m, out)
}
pub fn size(list: &[Active]) -> f32 {
    list.iter().fold(1.0, |m, a| match a.fx { Fx::ShrinkSherbet => m * 0.78, Fx::BigBite => m * 1.25, _ => m })
}

// ---- the rules of a lobby

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rules {
    pub enabled: bool,
    pub count: u8,
    pub meetings: u8,
    pub range: u8,
    pub kinds: u16,
    pub effects: u64,
    pub poison: bool,
    pub bag: bool,
    pub trick: bool,
    pub shock: bool,
}
impl Rules {
    pub fn new(sweet: Sweet) -> Rules { Rules { enabled: false, count: 6, meetings: 1, range: 1, kinds: ALL_KINDS, effects: sweet.all_effects(), poison: true, bag: true, trick: true, shock: true } }
    /// Values as the host sends them, or as they stand in a file, brought into range.
    pub fn clamped(mut self) -> Rules {
        self.count = self.count.clamp(1, 20);
        self.meetings = self.meetings.clamp(1, 3);
        self.range = self.range.min(2);
        self
    }
    pub fn reach(&self) -> f32 { [0.6, 0.9, 1.25][self.range.min(2) as usize] }
    pub fn say(&self, sweet: Sweet) -> String {
        format!("on {}, {} per meeting, {} meeting(s), range {}, kinds {}/12, effects {}/{}, deadly {}, bag {}, trick {}, shock {}",
            self.enabled, self.count, self.meetings, self.range, self.kinds.count_ones(), self.effects.count_ones(), sweet.count(), self.poison, self.bag, self.trick, self.shock)
    }
}

/// "Disabled Candies" / "Disabled Effects": the words between the commas.
pub fn words(text: &str) -> Vec<&str> { text.split(',').map(str::trim).filter(|w| !w.is_empty()).collect() }
/// The kinds that are left when the listed names are switched off. All of them when nothing would be left.
pub fn kinds_without(names: &[&str; 13], off: &[&str]) -> u16 {
    let mask = (0..KINDS).filter(|k| !off.contains(&names[*k])).fold(0u16, |m, k| m | 1 << k);
    if mask == 0 { ALL_KINDS } else { mask }
}
pub fn effects_without(sweet: Sweet, off: &[&str]) -> u64 {
    let mask = (0..sweet.count()).filter(|i| !off.contains(&sweet.config_name(Fx::ALL[*i]).as_str())).fold(0u64, |m, i| m | 1 << i);
    if mask == 0 { sweet.all_effects() } else { mask }
}

// ---- the draw of a round

/// Every effect the mask allows, all of them when it allows none.
pub fn pool(sweet: Sweet, mask: u64) -> Vec<Fx> {
    let l: Vec<Fx> = (0..sweet.count()).filter(|i| mask >> i & 1 != 0).map(|i| Fx::ALL[i]).collect();
    if l.is_empty() { Fx::ALL[..sweet.count()].to_vec() } else { l }
}
/// Which effect stands behind which kind. Host and guests work it out from the same seed, so it has to be the walk of the C# version.
pub fn mapping(sweet: Sweet, seed: i32, kinds: u16, effects: u64) -> [Fx; KINDS] {
    let mut rng = Seeded::new(seed);
    let all = pool(sweet, effects);
    let mut deck: Vec<Fx> = all.iter().copied().filter(|f| *f != Fx::LuckyLolly).collect();
    let lucky = all.contains(&Fx::LuckyLolly) && rng.unit() < 0.3;
    if lucky || deck.is_empty() { deck.push(Fx::LuckyLolly); }
    for i in (1..deck.len()).rev() { let j = rng.below(i + 1); deck.swap(i, j); }
    let mut n = 0;
    let mut out = [deck[0]; KINDS];
    for (k, slot) in out.iter_mut().enumerate() {
        if kinds >> k & 1 == 0 { continue; }
        *slot = deck[n % deck.len()];
        n += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts() {
        assert_eq!((Sweet::Candy.count(), Sweet::Cookie.count(), Fx::GhostlyGum as u8, Fx::FrozenPole as u8), (43, 51, 42, 50));
        assert_eq!(Fx::from_u8(43), Some(Fx::SnowmanDisguise));
        assert_eq!(Fx::from_u8(FX_POISON), None);
        assert_eq!(Sweet::Cookie.config_name(Fx::RockCandy), "Fruitcake");
    }
    #[test]
    fn disabled_lists() {
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "x"];
        assert_eq!(kinds_without(&names, &words(" a, c ,,")), ALL_KINDS & !0b101);
        assert_eq!(kinds_without(&names, &names[..12]), ALL_KINDS);
        assert_eq!(effects_without(Sweet::Candy, &["SugarRush"]), Sweet::Candy.all_effects() & !2);
        assert_eq!(effects_without(Sweet::Cookie, &["ReindeerCompass"]) >> Fx::CandyCornCompass as u32 & 1, 0);
    }
    #[test]
    fn draw() {
        // the same for host and guest, and never a kind that is off
        let a = mapping(Sweet::Candy, 12345, ALL_KINDS, Sweet::Candy.all_effects());
        assert_eq!(a, mapping(Sweet::Candy, 12345, ALL_KINDS, Sweet::Candy.all_effects()));
        assert!(a.iter().all(|f| (*f as usize) < 43));
        assert_eq!(a.iter().collect::<std::collections::HashSet<_>>().len(), 12);
        let one = mapping(Sweet::Cookie, 1, ALL_KINDS, 1 << Fx::ThinIce as u32);
        assert!(one.iter().all(|f| *f == Fx::ThinIce));
        assert!(mapping(Sweet::Candy, 1, ALL_KINDS, 1 << Fx::LuckyLolly as u32).iter().all(|f| *f == Fx::LuckyLolly));
    }
    #[test]
    fn what_runs_adds_up() {
        let a = |fx| Active::new(0, fx, false, 0, 0.0);
        assert!((speed(&[a(Fx::SugarRush), a(Fx::CinnamonStick)], false) - 1.4 * 1.08).abs() < 1e-5);
        assert_eq!(speed(&[a(Fx::BrainFreeze), a(Fx::Avalanche)], true), 0.0);
        let mut crash = a(Fx::SugarCrash);
        crash.left = 30.0;
        assert!((speed(&[crash], false) - 1.3).abs() < 1e-5);
        assert_eq!(vision(&[a(Fx::LightsOut)]), (1.0, true));
        assert!((size(&[a(Fx::ShrinkSherbet), a(Fx::BigBite)]) - 0.78 * 1.25).abs() < 1e-5);
    }
}
