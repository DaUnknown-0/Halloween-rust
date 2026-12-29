//! The sweets of the two mods: candies of Unknown's Halloween, cookies of Unknown's Cold Case. One box, two flavours. The host scatters
//! them, decides every bite and every wire message has the bytes of the C# version.
//! ```ignore
//! static BOX: Treats = Treats::new(&Candy);      // `Candy: Flavor` holds what is the mod's own
//! treats::open(&BOX);                            // once, when the mod loads
//! ```
pub mod data;
mod bag_window;
mod buttons;
mod cabinets;
mod fx;
mod hooks;
mod menu;
mod plus;
mod test;
mod touch;

use crate::net::Module;
use crate::prelude::*;
use crate::{kill_gate, spots};
pub use data::{Active, Fx, Rules, Sweet};
use data::*;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use tor::{Helpers, Mini, TheOtherRoles_Sheriff as Sheriff};

/// What a mod brings along: its words, its pictures, its switches, and for the Christmas box the effects of its own.
pub trait Flavor: Sync {
    fn season(&self) -> &'static Season;
    fn sweet(&self) -> Sweet;
    fn module(&self) -> &'static Module;
    /// The first sub byte on the module: 0 for the candies (a module of their own), 40 for the cookies.
    fn base(&self) -> u8;
    fn files(&self) -> &'static Files;
    fn kind_names(&self) -> &'static [&'static str; 13];
    fn color(&self) -> Color;
    fn tag(&self) -> &'static str;
    /// Effects can be at work: the sweets, or what a mod of this box does with them (the boots of St. Nicholas).
    fn running(&self, on: bool) -> bool { on }
    /// A kill would count: killers of the game, plus those of a game mode of the mod.
    fn may_kill(&self, p: PlayerControl) -> bool { kill_gate::may_kill(p) }
    /// So many times the candies of the setting.
    fn count_factor(&self) -> f32 { 1.0 }
    /// Titles of the evening.
    fn eaten(&self, _player: u8, _deadly: bool) {}
    /// Snowball of the lobby or of the pocket: factor on the speed.
    fn slow(&self, _player: u8) -> f32 { 1.0 }
    fn avalanche_slow(&self, _player: u8) -> bool { false }
    /// Effects the Christmas box has of its own. `extra` of the card.
    fn on_begin(&self, _t: &'static Treats, _p: PlayerControl, _id: u32) -> Option<String> { None }
    /// Every time an effect starts, also when it was already running (its time is set again then).
    fn on_started(&self, _t: &'static Treats, _p: PlayerControl, _a: &Active) {}
    /// Host: what an eaten sweet does beyond the effect itself (the Naughty List).
    fn host_side(&self, _t: &'static Treats, _eater: PlayerControl, _fx: Fx) {}
    fn on_end(&self, _t: &'static Treats, _p: PlayerControl, _a: &Active) {}
    fn tick(&self, _t: &'static Treats, _meeting: bool, _dt: f32) {}
    fn reset(&self, _t: &'static Treats) {}
    fn meeting(&self, _t: &'static Treats) {}
    /// Host: his next bad one bounces off him.
    fn blocks(&self, _t: &'static Treats, _eater: PlayerControl, _fx: Fx) -> bool { false }
    /// Treats that lay nowhere and are not a bag or a shock (the boots): their index on the wire.
    fn is_boot(&self, _idx: u8) -> bool { false }
    fn boot_eaten(&self, _t: &'static Treats, _player: u8, _fx: Fx) {}
    /// Start of the file names of the pictures: "treats.candy_" or "cookies.cookie_".
    fn art(&self) -> &'static str;
    /// The drawn picture of a kind (0 to 12) on a 64x64 board, for as long as the package is not there.
    fn draw(&self, kind: u8, board: &mut crate::canvas::Canvas);
    /// The title and picture on the card of a boot (`kind` of the message).
    fn boot_title(&self, _kind: u8) -> &'static str { "" }
    fn boot_picture(&self, _kind: u8) -> Option<Sprite> { None }
    /// The picture of the TRICK button, 128 by 128.
    fn draw_trick(&self, board: &mut crate::canvas::Canvas);
    /// The word "Candy" or "Cookie".
    fn word(&self, de: bool) -> &'static str;
    /// "der Tüte" / "the bag", "der Dose" / "the tin".
    fn bag_word(&self, de: bool) -> &'static str;
    /// Title and line of the window that shows the bag.
    fn bag_texts(&self, de: bool) -> (&'static str, &'static str);
    fn cabinets(&self) -> Option<&'static dyn Cabinets> { None }
    /// A use spot of somebody else owns the button right now.
    fn use_taken(&self) -> bool { false }
}

/// Only the Halloween box hides candies in cabinets: the map says which.
pub trait Cabinets: Sync {
    /// "museum", "park", "train", "villa", "graveyard", "wald". None: no cabinets on this map.
    fn style(&self) -> Option<&'static str>;
    /// Places the mod's maps want to keep free.
    fn keep_free(&self) -> Vec<Vector2> { Vec::new() }
}

/// The nine settings of the box, in the mod's own .cfg file.
pub struct Files {
    pub enabled: &'static il2::host::Cfg<bool>,
    pub count: &'static il2::host::Cfg<i32>,
    pub meetings: &'static il2::host::Cfg<i32>,
    pub range: &'static il2::host::Cfg<i32>,
    pub poison: &'static il2::host::Cfg<bool>,
    pub bag: &'static il2::host::Cfg<bool>,
    pub trick: &'static il2::host::Cfg<bool>,
    pub shock: &'static il2::host::Cfg<bool>,
    pub kinds_off: &'static il2::host::Cfg<String>,
    pub effects_off: &'static il2::host::Cfg<String>,
}

#[derive(Clone, Copy)]
pub struct Candy {
    pub index: u8,
    pub at: Vector2,
    pub kind: u8,
    pub eaten: bool,
    pub asked: f32,
    /// In this cabinet, 255: on the floor.
    pub cab: u8,
}
impl Candy {
    pub fn new(index: u8, at: Vector2, kind: u8) -> Candy { Candy { index, at, kind, eaten: false, asked: -10.0, cab: cabinets::NONE } }
    pub fn pending(&self) -> bool { engine::time() - self.asked < 3.0 }
}

#[derive(Default)]
pub(crate) struct State {
    candies: Vec<Candy>,
    seed: i32,
    phase: u8,
    kinds: u16,
    effects: u64,
    map: Option<[Fx; KINDS]>,
    active: Vec<Active>,
    next_id: u32,
    last_candy: BTreeMap<u8, u32>,
    poisoned: BTreeSet<u8>,
    was_meeting: bool,
    pending_kill: f32,
    recomplete: Vec<u32>,
    recomplete_since: f32,
    rules: Option<Rules>,
    send_at: f32,
    resend_at: f32,
    plus: plus::State,
    cabs: cabinets::State,
    fx: fx::State,
    touch: touch::State,
    /// The window that shows the bag, and how many sweets were in it when it was built.
    window: Gc<GameObject>,
    window_count: usize,
}

pub struct Treats {
    pub flavor: &'static dyn Flavor,
    state: MainCell<RefCell<Option<State>>>,
    /// The use button that has our click listener.
    hooked: MainCell<Cell<usize>>,
    buttons: MainCell<RefCell<Option<buttons::Pair>>>,
}

static ALL: MainCell<RefCell<Vec<&'static Treats>>> = MainCell::new(RefCell::new(Vec::new()));
pub(crate) fn all() -> Vec<&'static Treats> { ALL.borrow().clone() }
pub(crate) fn any() -> bool { !ALL.borrow().is_empty() }
impl Treats {
    fn turned(&self, list: &[Active]) -> bool { list.iter().any(|a| a.fx == Fx::ReverseGummy && !a.used) }
}
/// For the box of the other mod.
impl common::season::Sweets for Treats {
    fn kind(&self) -> u8 { match self.flavor.sweet() { Sweet::Candy => 0, Sweet::Cookie => 1 } }
    fn size(&self, player: u8) -> f32 { size(&self.running_of(player)) }
    fn reversed(&self, player: u8) -> bool { self.turned(&self.running_of(player)) }
    fn blocks_kill(&self, killer: PlayerControl) -> bool { self.kill_blocked(killer) }
    fn list_height(&self) -> f32 { fx::list_height(self) }
    fn hide_card(&self) { fx::hide_card(self) }
    fn hide_line(&self) { fx::hide_hint(self) }
}
/// A box is open (for the patches of the mods).
pub fn any_open() -> bool { any() }

/// Once per mod, when it loads: the messages and every patch of the box.
pub fn open(t: &'static Treats) {
    if ALL.borrow().iter().any(|x| std::ptr::eq(*x, t)) { return; }
    ALL.borrow_mut().push(t);
    common::season::boxes::add(t);
    let base = t.flavor.base();
    t.flavor.module().on_range(base..=base + 13, receive);
    t.flavor.season().step("Treats", || t.load());
}

fn receive(sub: u8, r: MessageReader, from: PlayerControl) {
    let id = common::rpc::module();
    let Some(t) = all().into_iter().find(|t| t.flavor.module().id == id && (t.flavor.base()..=t.flavor.base() + 13).contains(&sub)) else { return };
    let name = || common::people::name(from);
    let host = |what: &str| common::net::require_host(from, what);
    let sub = sub - t.flavor.base();
    match sub {
        0 => {
            let seed = r.ReadInt32();
            let kinds = r.ReadUInt16();
            let effects = r.ReadUInt64();
            let phase = r.ReadByte();
            let n = r.ReadByte();
            let list = (0..n).map(|i| { let (x, y) = (r.ReadInt16(), r.ReadInt16()); Candy::new(i, v2(x as f32 / 100.0, y as f32 / 100.0), r.ReadByte()) }).collect();
            if host("Treats.Spawn") { t.apply_spawn(seed, kinds, effects, phase, list); }
        }
        1 => { let (ph, idx) = (r.ReadByte(), r.ReadByte()); if now::am_host() { t.host_eat(from, ph, idx, None); } }
        2 => {
            let (ph, idx, pid, fx, p1, p2) = (r.ReadByte(), r.ReadByte(), r.ReadByte(), r.ReadByte(), r.ReadByte(), r.ReadByte());
            let imp = r.ReadBoolean();
            let kind = r.ReadByte();
            if host("Treats.Eaten") { t.apply_eaten(ph, idx, pid, fx, p1, p2, imp, kind); }
        }
        3 => {
            let (target, fx) = (r.ReadByte(), r.ReadByte());
            // Only somebody who may kill, the host or the target itself (the bomb: its victim speaks for itself) can say that a shield
            // was used. No distance: Warlock, Vampire and Ninja kill from afar.
            let ok = from.alive() && now::player(target).is_some() && (from.PlayerId() == target || common::net::is_host(from) || common::net::alive(from) && t.flavor.may_kill(from));
            if !ok { return t.warn(format!("shield message for {target} from {} ignored.", name())); }
            if let Some(fx) = Fx::from_u8(fx) { t.apply_shield(target, fx, false); }
        }
        4 => {
            let pid = r.ReadByte();
            let n = r.ReadByte();
            let ids = (0..n).map(|_| r.ReadUInt32()).collect();
            if host("Treats.Recomplete") { t.apply_recomplete(pid, ids); }
        }
        5 => { let rules = menu::read_rules(r); if host("Treats.Rules") { t.apply_rules(rules); } }
        6 => { let l = cabinets::read_list(r); if host("Treats.Cabinets") { t.apply_cabinets(l); } }
        7 => { let (ph, idx) = (r.ReadByte(), r.ReadByte()); if now::am_host() { t.host_search(from, ph, idx); } }
        8 => { let (ph, idx, pid, ci) = (r.ReadByte(), r.ReadByte(), r.ReadByte(), r.ReadByte()); if host("Treats.Searched") { t.apply_searched(ph, idx, pid, ci); } }
        9 => { let (ph, idx) = (r.ReadByte(), r.ReadByte()); if now::am_host() { t.host_take(from, ph, idx); } }
        10 => { let (ph, idx, pid, kind) = (r.ReadByte(), r.ReadByte(), r.ReadByte(), r.ReadByte()); if host("Treats.Taken") { t.apply_taken(ph, idx, pid, kind); } }
        11 => { let slot = r.ReadByte(); if now::am_host() { t.host_bag_eat(from, slot); } }
        12 => { if now::am_host() { t.host_trick(from); } }
        _ => {
            let (ph, idx, pid) = (r.ReadByte(), r.ReadByte(), r.ReadByte());
            let (x, y) = (r.ReadInt16(), r.ReadInt16());
            let kind = r.ReadByte();
            if host("Treats.Trick") { t.apply_trick(ph, idx, pid, v2(x as f32 / 100.0, y as f32 / 100.0), kind); }
        }
    }
}

/// Positions travel in hundredths.
pub(crate) fn write_at(w: MessageWriter, at: Vector2) {
    w.Write_UInt16((at.x * 100.0).round() as i16 as u16);
    w.Write_UInt16((at.y * 100.0).round() as i16 as u16);
}
pub(crate) fn rounded(at: Vector2) -> Vector2 { v2((at.x * 100.0).round() / 100.0, (at.y * 100.0).round() / 100.0) }

pub(crate) fn random(n: usize) -> usize { if n == 0 { 0 } else { Random::Range_Int32_Int32(0, n as i32) as usize } }

impl Treats {
    pub const fn new(flavor: &'static dyn Flavor) -> Treats { Treats { flavor, state: MainCell::new(RefCell::new(None)), hooked: MainCell::new(Cell::new(0)), buttons: MainCell::new(RefCell::new(None)) } }
    /// Never held while the game is called.
    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R { f(self.state.borrow_mut().get_or_insert_with(Default::default)) }
    pub fn info(&self, text: impl AsRef<str>) { self.flavor.season().info(format!("{} {}", self.flavor.tag(), text.as_ref())); }
    pub fn warn(&self, text: impl AsRef<str>) { self.flavor.season().warn(format!("{} {}", self.flavor.tag(), text.as_ref())); }
    pub fn error(&self, text: impl AsRef<str>) { self.flavor.season().error(format!("{} {}", self.flavor.tag(), text.as_ref())); }
    pub(crate) fn step(&self, what: &str, f: impl FnOnce()) { self.flavor.season().step(what, f) }

    pub(crate) fn send(&self, sub: u8, write: impl FnOnce(MessageWriter)) -> bool { self.flavor.module().send(self.flavor.base() + sub, write) }

    pub(crate) fn rules(&self) -> Rules { let s = self.flavor.sweet(); self.with(|st| *st.rules.get_or_insert_with(|| Rules::new(s))) }
    pub fn on(&self) -> bool { self.rules().enabled }
    pub fn running(&self) -> bool { self.flavor.running(self.on()) }
    pub fn count(&self) -> usize { (self.rules().count as f32 * self.flavor.count_factor()).round().clamp(1.0, 30.0) as usize }
    pub fn meetings_for(&self) -> i32 { (self.rules().meetings as i32).clamp(1, 5) }
    pub fn reach(&self) -> f32 { self.rules().reach() }
    pub fn kind_name(&self, kind: u8) -> &'static str { self.flavor.kind_names().get(kind as usize).copied().unwrap_or("?") }
    pub fn has(&self, player: u8, fx: Fx) -> bool { self.get(player, fx).is_some() }
    pub fn get(&self, player: u8, fx: Fx) -> Option<Active> { self.with(|s| s.active.iter().find(|a| a.owner == player && a.fx == fx && !a.used).copied()) }
    pub fn running_of(&self, player: u8) -> Vec<Active> { self.with(|s| s.active.iter().filter(|a| a.owner == player).copied().collect()) }
    pub(crate) fn busy(&self) -> bool { self.with(|s| !s.active.is_empty()) }
    /// Some effect is at work.
    pub fn busy_any(&self) -> bool { self.busy() }
    /// A line for this player only; `secret` stays out of the stream window.
    pub fn hint(&'static self, text: &str, secret: bool) { fx::hint(self, text, secret) }
    /// Host: a gift that lies nowhere (the boots): eaten like a sweet, with its own index on the wire.
    pub fn host_hand(&'static self, eater: PlayerControl, idx: u8, fx: Fx, kind: u8) {
        if !now::am_host() && !now::free_play() || !eater.alive() || !common::net::alive(eater) || Self::in_meeting() { return; }
        let phase = self.phase();
        self.host_resolve(eater, phase, idx, fx, kind);
    }
    pub fn poisoned(&self, player: u8) -> bool { self.with(|s| s.poisoned.contains(&player)) }
    pub fn edit(&self, id: u32, f: impl FnOnce(&mut Active)) { self.with(|s| if let Some(a) = s.active.iter_mut().find(|a| a.id == id) { f(a) }) }
    pub fn phase(&self) -> u8 { self.with(|s| s.phase) }
    /// The host's switch from another place of the mod (menu of the features).
    pub fn set_enabled(&'static self, on: bool) {
        let sweet = self.flavor.sweet();
        self.with(|s| s.rules.get_or_insert_with(|| Rules::new(sweet)).enabled = on);
        self.changed();
    }
    /// The card of a sweet nobody ate, with an effect by chance (lobby commands).
    pub fn lobby_popup(&'static self, title: &str) {
        let all = data::pool(self.flavor.sweet(), self.flavor.sweet().all_effects());
        if all.is_empty() { return; }
        let what = all[random(all.len())];
        self.step("Treats", || fx::card(self, 0, title, what, what, false, 0, None, false));
    }
    /// The picture of a kind, 0 to 12.
    pub fn picture(&self, kind: u8) -> Sprite { fx::kind_sprite(self, kind) }
    pub fn candies(&self) -> Vec<Candy> { self.with(|s| s.candies.clone()) }

    pub(crate) fn window(&self) -> GameObject { self.with(|s| s.window.live()).unwrap_or(GameObject::NULL) }
    pub(crate) fn set_window(&self, go: GameObject, n: usize) { self.with(|s| { s.window = if go.alive() { Gc::new(go) } else { Gc::default() }; s.window_count = n; }) }
    pub(crate) fn window_count(&self) -> usize { self.with(|s| s.window_count) }

    fn mapping(&self) -> [Fx; KINDS] {
        let sweet = self.flavor.sweet();
        let (map, seed, kinds, effects) = self.with(|s| (s.map, s.seed, s.kinds, s.effects));
        if let Some(m) = map { return m; }
        let m = data::mapping(sweet, seed, kinds, effects);
        self.with(|s| s.map = Some(m));
        let names = self.flavor.kind_names();
        self.info(format!("draw of the round: {}", (0..KINDS).filter(|k| kinds >> k & 1 != 0).map(|k| format!("{}={:?}", names[k], m[k])).collect::<Vec<_>>().join(", ")));
        m
    }
    pub(crate) fn effect_of(&self, kind: u8) -> Fx { self.mapping()[(kind as usize).min(KINDS - 1)] }

    // ---- the host scatters

    pub(crate) fn host_spawn(&'static self) {
        if !now::am_host() || !self.on() || !ShipStatus::Instance().alive() { return; }
        if !now::free_play() && !self.flavor.season().ready() { return; }
        if self.with(|s| s.seed == 0) { let seed = Random::Range_Int32_Int32(1, i32::MAX); self.with(|s| s.seed = seed); }
        let rules = self.rules();
        let all = self.flavor.sweet().all_effects();
        let kinds = match rules.kinds & ALL_KINDS { 0 => ALL_KINDS, k => k };
        let effects = match rules.effects & all { 0 => all, e => e };
        let list: Vec<u8> = (0..KINDS as u8).filter(|k| kinds >> k & 1 != 0).collect();
        let want = self.count() + rules.poison as usize;
        let spots = if self.style().is_some() {
            self.host_cabinets(want * 2);
            let mut l = self.host_fill(want);
            if l.len() < want { l.extend(spots::pick(self.flavor.season(), want - l.len())); }
            l
        } else { spots::pick(self.flavor.season(), want) };
        let mut candies: Vec<Candy> = spots.iter().enumerate().map(|(i, p)| Candy::new(i as u8, *p, list[random(list.len())])).collect();
        if rules.poison { if let Some(c) = candies.last_mut() { c.kind = POISON_KIND; } }
        let (seed, phase) = self.with(|s| (s.seed, s.phase.wrapping_add(1)));
        if phase == 1 { self.broadcast(); }
        self.send(0, |w| {
            w.Write_Int32(seed);
            w.Write_UInt16(kinds);
            w.Write_UInt64(effects);
            w.Write_Byte(phase);
            w.Write_Byte(candies.len() as u8);
            for c in &candies { write_at(w, c.at); w.Write_Byte(c.kind); }
        });
        for c in &mut candies { c.at = rounded(c.at); }
        self.apply_spawn(seed, kinds, effects, phase, candies);
    }
    fn apply_spawn(&'static self, seed: i32, kinds: u16, effects: u64, phase: u8, mut list: Vec<Candy>) {
        for c in &mut list { if c.cab == cabinets::NONE { c.cab = self.cabinet_of(c.at); } }
        self.with(|s| { s.seed = seed; s.kinds = kinds; s.effects = effects; s.phase = phase; s.map = None; s.candies = list.clone(); });
        self.mapping();
        self.cabinets_spawned();
        self.step("Treats", || fx::rebuild(self));
        self.info(format!("part {phase}: {} candies {}", list.len(), list.iter().map(|c| format!("[{} {:.1},{:.1}]", self.kind_name(c.kind), c.at.x, c.at.y)).collect::<Vec<_>>().join(" ")));
    }

    // ---- eating

    pub(crate) fn nearest(&self, at: Vector2) -> Option<(Candy, f32)> {
        self.with(|s| s.candies.iter().filter(|c| !c.eaten && !c.pending() && c.cab == cabinets::NONE).map(|c| (*c, (c.at - at).magnitude())).min_by(|a, b| a.1.total_cmp(&b.1)))
    }
    pub(crate) fn request_eat(&'static self, c: Candy) {
        let Some(me) = now::me().filter(|p| common::net::alive(*p)) else { return };
        if c.eaten || c.pending() { return; }
        let phase = self.phase();
        if now::am_host() { return self.host_eat(me, phase, c.index, None); }
        self.mark_asked(c.index);
        self.send(1, |w| { w.Write_Byte(phase); w.Write_Byte(c.index); });
    }
    pub(crate) fn mark_asked(&self, index: u8) { let t = engine::time(); self.with(|s| if let Some(c) = s.candies.iter_mut().find(|c| c.index == index) { c.asked = t; }) }
    fn candy(&self, index: u8) -> Option<Candy> { self.with(|s| s.candies.iter().find(|c| c.index == index).copied()) }

    pub(crate) fn in_meeting() -> bool { now::meeting_or_exile() }

    pub fn host_eat(&'static self, eater: PlayerControl, ph: u8, idx: u8, forced: Option<Fx>) {
        if !now::am_host() && !now::free_play() || !eater.alive() || !common::net::alive(eater) || Self::in_meeting() { return; }
        if let Some(fx) = forced { let p = self.phase(); return self.host_resolve(eater, p, IDX_DIRECT, fx, IDX_DIRECT); }
        if ph != self.phase() { return; }
        let Some(c) = self.candy(idx).filter(|c| !c.eaten) else { return };
        let reach = if c.cab != cabinets::NONE { self.search_range() } else { self.reach() };
        if (eater.GetTruePosition() - c.at).magnitude() > reach + 0.9 { return; }
        if c.kind == POISON_KIND { return self.host_poison(eater, ph, idx); }
        let fx = if self.take_trick(c.index) { self.trick_effect() } else { self.effect_of(c.kind) };
        self.host_resolve(eater, ph, idx, fx, c.kind);
    }

    pub(crate) fn host_resolve(&'static self, eater: PlayerControl, ph: u8, idx: u8, fx: Fx, kind: u8) {
        let sweet = self.flavor.sweet();
        let mut p2 = IDX_DIRECT;
        let p1;
        let mut real = fx;
        if fx.stand_in() {
            let copied = if fx == Fx::CopycatCaramel { self.last_other_effect(eater.PlayerId()) } else { None };
            real = copied.unwrap_or_else(|| {
                let usable = |mask: u64| -> Vec<Fx> { data::pool(sweet, mask).into_iter().filter(|t| !t.stand_in() && *t != Fx::Regurgitate).collect() };
                let mut l = usable(self.with(|s| s.effects));
                if l.is_empty() { l = usable(sweet.all_effects()); }
                l[random(l.len())]
            });
            p1 = real as u8;
            p2 = self.roll_param(real, eater);
        } else {
            p1 = self.roll_param(fx, eater);
        }
        let imp = crate::place::impostor(eater);
        let pid = eater.PlayerId();
        // Hot Chocolate: the bad one bounces off, it still counts for the sugar shock but nobody copies it
        if real.bad() && self.flavor.blocks(self, eater, real) {
            self.send(2, |w| { w.Write_Byte(ph); w.Write_Byte(idx); w.Write_Byte(pid); w.Write_Byte(FX_BLOCKED); w.Write_Byte(real as u8); w.Write_Byte(IDX_DIRECT); w.Write(imp); w.Write_Byte(kind); });
            self.apply_eaten(ph, idx, pid, FX_BLOCKED, real as u8, IDX_DIRECT, imp, kind);
            return self.after_eat(eater, Fx::Regurgitate, idx);
        }
        self.send(2, |w| { w.Write_Byte(ph); w.Write_Byte(idx); w.Write_Byte(pid); w.Write_Byte(fx as u8); w.Write_Byte(p1); w.Write_Byte(p2); w.Write(imp); w.Write_Byte(kind); });
        self.apply_eaten(ph, idx, pid, fx as u8, p1, p2, imp, kind);
        self.side_effects(eater, real, imp);
        self.after_eat(eater, real, idx);
    }

    pub(crate) fn host_poison(&'static self, eater: PlayerControl, ph: u8, idx: u8) {
        if !now::am_host() && !now::free_play() || !common::net::alive(eater) || Self::in_meeting() { return; }
        let pid = eater.PlayerId();
        let imp = crate::place::impostor(eater);
        self.send(2, |w| { w.Write_Byte(ph); w.Write_Byte(idx); w.Write_Byte(pid); w.Write_Byte(FX_POISON); w.Write_Byte(IDX_DIRECT); w.Write_Byte(IDX_DIRECT); w.Write(imp); w.Write_Byte(POISON_KIND); });
        self.apply_eaten(ph, idx, pid, FX_POISON, IDX_DIRECT, IDX_DIRECT, imp, POISON_KIND);
        if now::free_play() {
            guard(|| tor::KillAnimationCoPerformKillPatch::set_hideNextAnimation(true)).ok();
            eater.MurderPlayer(eater, MurderResultFlags::Succeeded);
        } else {
            Helpers::MurderPlayer_PlayerControl_PlayerControl_Boolean(eater, eater, false);
        }
        self.info(format!("{} ate the {} and died.", common::people::name(eater), self.flavor.kind_names()[POISON_KIND as usize]));
    }

    fn roll_param(&self, fx: Fx, eater: PlayerControl) -> u8 {
        match fx {
            Fx::SwapSweet => {
                let others: Vec<u8> = now::players().into_iter().filter(|p| common::net::alive(*p) && p.PlayerId() != eater.PlayerId()).map(|p| p.PlayerId()).collect();
                if others.is_empty() { IDX_DIRECT } else { others[random(others.len())] }
            }
            Fx::NothingQ => random(4) as u8,
            Fx::VentMint if crate::place::impostor(eater) => self.pick_vent_pair(),
            _ => IDX_DIRECT,
        }
    }

    fn side_effects(&'static self, eater: PlayerControl, fx: Fx, imp: bool) {
        self.step("Treats", || {
            if fx == Fx::PrizeInside && imp {
                let sab = sabotage();
                if let Some(s) = sab { s.set_Timer(0.0); s.set_IsDirty(true); }
                self.info(format!("Prize Inside: sabotage cooldown reset ({}).", if sab.is_some() { "ok" } else { "no system" }));
            } else if fx == Fx::ExtraChore && !imp {
                self.host_extra_task(eater);
            } else {
                self.flavor.host_side(self, eater, fx);
            }
        });
    }

    fn host_extra_task(&'static self, p: PlayerControl) {
        let Some(data) = now::data(p) else { return };
        let Some(ship) = ShipStatus::Instance().live() else { return };
        let tasks = data.Tasks();
        if tasks.is_null() { return; }
        let (mut have, mut done) = (Vec::new(), Vec::new());
        for t in tasks.iter() {
            if t.is_null() { return; }
            have.push(t.TypeId());
            if t.Complete() { done.push(t.Id()); }
        }
        let free = |a: Arr<NormalPlayerTask>| -> Vec<u8> { if a.is_null() { Vec::new() } else { a.iter().filter(|t| t.alive() && !have.contains(&(t.Index() as u8))).map(|t| t.Index() as u8).collect() } };
        let mut pool = free(ship.ShortTasks());
        if pool.is_empty() { pool = free(ship.LongTasks()); }
        if pool.is_empty() { return self.info("Extra Chore: no free task left."); }
        have.push(pool[random(pool.len())]);
        let ok = crate::uc::set_tasks(p.PlayerId(), &have);
        self.info(format!("Extra Chore for {}: {} ({} tasks, {} to re-complete).", common::people::name(p), if ok { "task added" } else { "refused" }, have.len(), done.len()));
        if !ok { return; }
        let ids: Vec<u32> = done.into_iter().take(255).collect();
        let pid = p.PlayerId();
        crate::uc::expect_again(pid, &ids);
        self.send(4, |w| { w.Write_Byte(pid); w.Write_Byte(ids.len() as u8); for i in &ids { w.Write_UInt32(*i); } });
        self.apply_recomplete(pid, ids);
    }
    fn apply_recomplete(&self, pid: u8, ids: Vec<u32>) {
        if ids.is_empty() || now::me().is_none_or(|m| m.PlayerId() != pid) { return; }
        let t = engine::time();
        self.with(|s| { s.recomplete = ids; s.recomplete_since = t; });
    }
    fn recomplete_tick(&self) {
        let (ids, since) = self.with(|s| (s.recomplete.clone(), s.recomplete_since));
        if ids.is_empty() { return; }
        let Some(me) = now::me() else { return };
        let Some(info) = now::data(me) else { return };
        if info.Tasks().is_null() || me.myTasks().is_null() { return; }
        let landed = ids.iter().all(|id| {
            let t = info.FindTaskById(*id);
            !t.is_null() && !t.Complete() && me.myTasks().iter().any(|m| m.alive() && m.Id() == *id)
        });
        if !landed && engine::time() - since < 3.0 { return; }
        let mut n = 0;
        for id in &ids {
            let t = info.FindTaskById(*id);
            if t.is_null() || t.Complete() { continue; }
            if guard(|| me.RpcCompleteTask(*id)).is_ok() { n += 1; }
        }
        self.info(format!("re-completed {n}/{} task(s) after the Extra Chore.", ids.len()));
        self.with(|s| s.recomplete.clear());
    }

    fn apply_eaten(&'static self, ph: u8, idx: u8, pid: u8, fx: u8, p1: u8, p2: u8, imp: bool, kind: u8) {
        let boot = self.flavor.is_boot(idx);
        if idx < IDX_SHOCK && !boot {
            let gone = self.with(|s| if ph == s.phase { s.candies.iter_mut().find(|c| c.index == idx).map(|c| { c.eaten = true; c.asked = -10.0; }) } else { None });
            if gone.is_some() { fx::remove(self, idx); }
        }
        if idx == IDX_BAG { self.remove_from_bag(pid, kind); }
        let Some(p) = now::player(pid) else { return };
        if idx != IDX_SHOCK && !boot { self.flavor.eaten(pid, fx == FX_POISON); }
        let local = now::me().is_some_and(|m| m.PlayerId() == pid);
        if fx == FX_POISON {
            self.with(|s| s.poisoned.insert(pid));
            if local { fx::munch(self); fx::poison_card(self); }
            return self.info(format!("{} ate the {}.", common::people::name(p), self.flavor.kind_names()[POISON_KIND as usize]));
        }
        let kind_name = if idx == IDX_SHOCK { self.shock_name() } else if (kind as usize) < KINDS + 1 { self.kind_name(kind) } else if boot { self.flavor.boot_title(kind) } else if self.flavor.sweet() == Sweet::Cookie { "Test Cookie" } else { "Test Candy" };
        if fx == FX_BLOCKED {
            let Some(real) = Fx::from_u8(p1) else { return };
            let used = self.get(pid, Fx::HotChocolate);
            if let Some(a) = used { self.end(a.id, "took a bad cookie"); }
            if local { fx::munch(self); fx::blocked_card(self, kind, kind_name, real, boot); }
            if boot { self.flavor.boot_eaten(self, pid, real); }
            return self.info(format!("{} ate {kind_name}: {real:?} bounced off the Hot Chocolate.", common::people::name(p)));
        }
        let Some(shown) = Fx::from_u8(fx) else { return };
        let (mut real, mut param) = (shown, p1);
        if shown.stand_in() {
            let Some(r) = Fx::from_u8(p1) else { return };
            real = r;
            param = p2;
        }
        let mut extra = None;
        if real == Fx::Regurgitate {
            let last = self.with(|s| s.last_candy.remove(&pid)).filter(|id| self.with(|s| s.active.iter().any(|a| a.id == *id)));
            match last {
                Some(id) => self.end(id, "regurgitated"),
                None => extra = Some(say("Da war nichts, was wieder hochkommen konnte.", "There was nothing to bring back up.").into()),
            }
        } else {
            let (id, e) = self.start(p, real, imp, param);
            extra = e;
            self.with(|s| match id { Some(id) => { s.last_candy.insert(pid, id); } None => { s.last_candy.remove(&pid); } });
        }
        if boot { self.flavor.boot_eaten(self, pid, real); }
        if local {
            if !boot { fx::munch(self); }
            fx::card(self, kind, kind_name, shown, real, imp, param, extra, boot);
        }
        self.info(format!("{} ate {kind_name}: {shown:?}{}{}.", common::people::name(p), if shown != real { format!(" as {real:?}") } else { String::new() }, if imp { " (impostor)" } else { "" }));
    }

    fn start(&'static self, p: PlayerControl, fx: Fx, imp: bool, param: u8) -> (Option<u32>, Option<String>) {
        let local = now::me().is_some_and(|m| m.same(p));
        match fx {
            Fx::ShortcutCaramel => {
                let extra = if !local { None } else if imp { self.kill_timer_delta(-2.5); None } else { self.complete_random_task() };
                return (None, extra);
            }
            Fx::PrizeInside => return (None, if local && !imp { self.random_task_step() } else { None }),
            Fx::ExtraChore => { if local && imp { self.kill_timer_delta(2.5); } return (None, None); }
            Fx::LuckyLolly => { p.set_RemainingEmergencies(p.RemainingEmergencies() + 1); return (None, None); }
            // the host sends the Krampus out (`host_side`)
            Fx::NaughtyList => return (None, None),
            _ => {}
        }
        let pid = p.PlayerId();
        let old = self.with(|s| s.active.iter().find(|a| a.owner == pid && a.fx == fx).copied());
        let mut extra = None;
        let id = match old {
            Some(a) => {
                let swap = fx == Fx::SwapSweet && param != a.p1;
                self.edit(a.id, |a| { a.used = false; a.imp = imp; if swap { a.p1 = param; } });
                if swap { extra = self.on_begin(p, a.id); }
                a.id
            }
            None => {
                let now = engine::time();
                let id = self.with(|s| {
                    s.next_id += 1;
                    let mut a = Active::new(pid, fx, imp, param, now);
                    a.id = s.next_id;
                    s.active.push(a);
                    a.id
                });
                extra = self.on_begin(p, id);
                id
            }
        };
        let meetings = self.meetings_for();
        self.edit(id, |a| { a.round = fx.round(); a.left = fx.seconds(); a.meetings = meetings; });
        if let Some(a) = self.active(id) { self.step("Treats", || self.flavor.on_started(self, p, &a)); }
        if fx == Fx::GuidingMint && local && !fx::any_body() {
            self.with(|s| s.active.retain(|a| a.id != id));
            return (None, Some(say("Hier gibt es nichts zu finden.", "There is nothing to find.").into()));
        }
        (Some(id), extra)
    }

    fn active(&self, id: u32) -> Option<Active> { self.with(|s| s.active.iter().find(|a| a.id == id).copied()) }

    fn on_begin(&'static self, p: PlayerControl, id: u32) -> Option<String> {
        let a = self.active(id)?;
        match a.fx {
            Fx::Gobstopper => {
                let saved = p.RemainingEmergencies();
                self.edit(id, |a| a.saved = saved);
                p.set_RemainingEmergencies(0);
                None
            }
            Fx::SwapSweet => match now::player(a.p1).and_then(|t| now::data(t)) {
                Some(d) => {
                    if let Some(o) = d.DefaultOutfit().some() {
                        self.step("Treats", || Helpers::setLook(p, o.PlayerName(), o.ColorId(), o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), true));
                    }
                    None
                }
                None => Some(say("Niemand da, mit dem du tauschen könntest.", "Nobody around to swap with.").into()),
            },
            Fx::Hiccups => { let t = engine::time() + 1.2; self.edit(id, |a| a.next = t); None }
            _ => self.plus_begin(p, id).or_else(|| self.flavor.on_begin(self, p, id)),
        }
    }

    pub fn end(&'static self, id: u32, why: &str) {
        let Some(a) = self.with(|s| s.active.iter().position(|a| a.id == id).map(|i| s.active.remove(i))) else { return };
        let p = now::player(a.owner);
        self.step("Treats", || match (a.fx, p) {
            (Fx::Gobstopper, Some(p)) => if a.saved >= 0 { p.set_RemainingEmergencies(p.RemainingEmergencies().max(a.saved)); }
            (Fx::SwapSweet, Some(p)) => if !tor_look_active(p) { Helpers::setDefaultLook(p, true); }
            (Fx::ShrinkSherbet | Fx::BigBite, Some(p)) => if data::size(&self.running_of(a.owner)) == 1.0 { restore_size(p); }
            _ => {}
        });
        self.step("Treats", || self.plus_end(p, &a));
        self.step("Treats", || fx::on_end(self, &a));
        if let Some(p) = p { self.step("Treats", || self.flavor.on_end(self, p, &a)); }
        self.info(format!("{:?} of player {} ended ({why}).", a.fx, a.owner));
    }
    fn end_all(&'static self, pid: u8, why: &str) {
        for a in self.running_of(pid) { self.end(a.id, why); }
    }
    /// Sends the given effect with no sweet lying anywhere (the boots of St. Nicholas, the tests).
    pub fn give(&'static self, p: PlayerControl, fx: Fx, seconds: f32) {
        let (id, _) = self.start(p, fx, crate::place::impostor(p), IDX_DIRECT);
        if let Some(id) = id { if seconds > 0.0 { self.edit(id, |a| a.left = seconds); } }
    }

    // ---- small jobs

    fn complete_random_task(&self) -> Option<String> {
        let me = now::me()?;
        let open = open_tasks(me);
        if open.is_empty() { return Some(say("Du hattest keine offene Aufgabe mehr.", "You had no open task left.").into()); }
        let t = open[random(open.len())];
        if let Err(e) = guard(|| me.RpcCompleteTask(t.Id())) { self.warn(format!("complete task: {e}")); }
        task_name(t)
    }
    fn random_task_step(&self) -> Option<String> {
        let me = now::me()?;
        let open = open_tasks(me);
        if open.is_empty() { return Some(say("Du hattest keine offene Aufgabe mehr.", "You had no open task left.").into()); }
        let t = open[random(open.len())];
        if let Err(e) = guard(|| t.NextStep()) { self.warn(format!("task step: {e}")); }
        task_name(t)
    }
    fn kill_timer_delta(&self, d: f32) {
        let Some(me) = now::me() else { return };
        if d > 0.0 || me.killTimer() > 0.05 { self.apply_kill_delta(d); } else { self.with(|s| s.pending_kill += d); }
    }
    fn apply_kill_delta(&self, d: f32) {
        let Some(me) = now::me() else { return };
        self.step("Treats", || {
            let max = GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown();
            me.set_killTimer((me.killTimer() + d).max(0.0));
            if let Some(b) = now::hud().and_then(|h| h.KillButton().live()) { b.SetCoolDown(me.killTimer(), max.max(me.killTimer())); }
            self.info(format!("kill cooldown {d:+.1} s -> {:.1} s", me.killTimer()));
        });
    }

    // ---- shields

    fn apply_shield(&'static self, target: u8, fx: Fx, from_here: bool) {
        let Some(a) = self.with(|s| s.active.iter().find(|a| a.owner == target && a.fx == fx).copied()) else { return };
        self.edit(a.id, |a| a.used = true);
        if fx == Fx::IronTaffy { self.end(a.id, "shield used"); }
        if now::me().is_some_and(|m| m.PlayerId() == target) { fx::shield_flash(self, fx); }
        if !from_here { if let Some(p) = now::player(target) { self.step("Treats", || p.ShowFailedMurder()); } }
        self.info(format!("{fx:?} of player {target} stopped a kill."));
    }
    pub(crate) fn shield_for(&self, killer: PlayerControl, target: PlayerControl) -> Option<Active> {
        if !target.alive() { return None; }
        let sheriff = guard(|| killer.alive() && Sheriff::sheriff().live().is_some_and(|s| s.PlayerId() == killer.PlayerId())).unwrap_or(false);
        let id = target.PlayerId();
        self.with(|s| s.active.iter().find(|a| a.owner == id && !a.used && (a.fx == Fx::HardCandy || a.fx == Fx::IronTaffy && (!a.imp || sheriff))).copied())
    }
    pub(crate) fn kill_blocked(&self, killer: PlayerControl) -> bool { killer.alive() && self.get(killer.PlayerId(), Fx::Butterfingers).is_some_and(|a| a.imp) }
    pub(crate) fn use_shield(&'static self, target: PlayerControl, a: Active) {
        self.edit(a.id, |a| a.used = true);
        let (tid, fx) = (target.PlayerId(), a.fx as u8);
        self.send(3, |w| { w.Write_Byte(tid); w.Write_Byte(fx); });
        self.apply_shield(tid, a.fx, true);
        self.step("Treats", || target.ShowFailedMurder());
    }

    // ---- the round

    fn anything(&self) -> bool { self.with(|s| !s.candies.is_empty() || !s.active.is_empty() || !s.plus.empty() || !s.cabs.empty()) }

    /// Reset from the frame: who was poisoned stays known. The end screen of the round is built after the game has already
    /// left the state "started", and it still has to name the sweet (cleared by resetVariables and on joining a lobby).
    fn clear_away(&'static self) {
        let poisoned = self.with(|s| s.poisoned.clone());
        self.full_reset();
        self.with(|s| s.poisoned = poisoned);
    }

    pub(crate) fn tick(&'static self) {
        menu::tick(self);
        if !crate::place::in_round() {
            if self.anything() { self.clear_away(); }
            // the card of a lobby command fades too
            return fx::tick_card(self);
        }
        if !self.running() { if self.anything() { self.clear_away(); } return; }
        let dt = engine::delta_time();
        if Self::in_meeting() {
            self.with(|s| s.was_meeting = true);
            fx::tick(self, true);
            self.plus_tick(true);
            self.flavor.tick(self, true, dt);
            return;
        }
        if self.with(|s| std::mem::replace(&mut s.was_meeting, false)) {
            let bound: Vec<u32> = self.with(|s| s.active.iter().filter(|a| a.fx.meeting_bound()).map(|a| a.id).collect());
            for id in bound { self.end(id, "meeting over"); }
            self.meeting_end();
            if now::am_host() { self.host_spawn(); }
        }
        // the shields and Butterfingers sit on TOR's kill check, whose patches can get lost
        if self.busy() { common::kill_check::watch("the treats"); }
        let eaters: BTreeSet<u8> = self.with(|s| s.active.iter().map(|a| a.owner).collect());
        for pid in eaters {
            if !now::player(pid).is_some_and(common::net::alive) { self.end_all(pid, "eater died"); continue; }
            let over: Vec<u32> = self.with(|s| s.active.iter_mut().filter(|a| a.owner == pid && !a.round).filter_map(|a| { a.left -= dt; (a.left <= 0.0).then_some(a.id) }).collect());
            for id in over { self.end(id, "time up"); }
        }
        let delta = self.with(|s| s.pending_kill);
        if delta != 0.0 && now::me().is_some_and(|m| m.killTimer() > 0.05) { self.apply_kill_delta(delta); self.with(|s| s.pending_kill = 0.0); }
        self.recomplete_tick();
        self.flavor.tick(self, false, dt);
        fx::tick(self, false);
        self.plus_tick(false);
        touch::tick(self);
    }

    pub(crate) fn meeting_start(&'static self) {
        self.plus_meeting_start();
        self.flavor.meeting(self);
        let l = self.with(|s| s.active.clone());
        for a in l {
            if a.fx.meeting_bound() { continue; }
            if !a.round { self.end(a.id, "meeting"); continue; }
            self.edit(a.id, |a| a.meetings -= 1);
            if a.meetings - 1 <= 0 { self.end(a.id, "meetings over"); }
        }
        self.with(|s| s.candies.clear());
        self.cancel_search();
        touch::release(self);
        fx::rebuild(self);
    }

    pub(crate) fn full_reset(&'static self) {
        let eaters: BTreeSet<u8> = self.with(|s| s.active.iter().map(|a| a.owner).collect());
        for p in eaters { self.end_all(p, "reset"); }
        let rules = self.with(|s| s.rules);
        let (send_at, resend_at) = self.with(|s| (s.send_at, s.resend_at));
        touch::release(self);
        fx::clear(self);
        self.plus_clear();
        self.cabinets_clear();
        self.flavor.reset(self);
        self.with(|s| *s = State { rules, send_at, resend_at, ..State::default() });
    }
}

fn sabotage() -> Option<SabotageSystemType> {
    let ship = ShipStatus::Instance().live()?;
    if ship.Systems().is_null() { return None; }
    let system: Obj = ship.Systems().iter().find(|s| s.0 == SystemTypes::Sabotage)?.1.up();
    Some(system).filter(|s| !s.is_null()).map(|s| s.cast::<SabotageSystemType>())
}

pub(crate) fn open_tasks(me: PlayerControl) -> Vec<NormalPlayerTask> {
    if !me.alive() || me.myTasks().is_null() { return Vec::new(); }
    me.myTasks().iter().filter(|t| !t.is_null() && !t.IsComplete() && t.is::<NormalPlayerTask>() && !PlayerTask::TaskIsEmergency(*t)).map(|t| t.cast::<NormalPlayerTask>()).collect()
}
fn task_name(t: NormalPlayerTask) -> Option<String> {
    guard(|| TranslationController::InstanceRaw().live().map(|c| format!("({})", c.GetString_TaskTypes(t.TaskType())))).ok().flatten()
}

/// The camouflage, the mushrooms and the Morphling dress somebody already: hands off.
pub(crate) fn tor_look_active(p: PlayerControl) -> bool {
    guard(|| tor::Camouflager::camouflageTimer() > 0.0 || Helpers::MushroomSabotageActive()
        || tor::Morphling::morphTimer() > 0.0 && tor::Morphling::morphling().live().is_some_and(|m| m.same(p))).unwrap_or(false)
}
pub(crate) fn restore_size(p: PlayerControl) {
    guard(|| {
        p.transform().set_localScale(v3(0.7, 0.7, 1.0));
        if let Some(c) = p.Collider().live().filter(|c| c.is::<CircleCollider2D>()) { c.cast::<CircleCollider2D>().set_radius(Mini::defaultColliderRadius); }
    }).ok();
}
