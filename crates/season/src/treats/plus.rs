//! The bag, the trick candy of the impostors and every extra that needs something of its own (C# `TreatPlus`, `WinterCookiesPlus`).
use super::data::*;
use super::{fx, random, rounded, write_at, Candy, Treats};
use crate::prelude::*;
use crate::{hud, place};
use std::collections::{BTreeMap, BTreeSet};
use tor::{Arrow, FootprintHolder, Helpers, SubmergedCompatibility, Swapper, TheOtherRoles_Detective as Detective, TheOtherRoles_Mayor as Mayor};

pub const BAG_SIZE: usize = 2;
const WRAPPER_LIFE: f32 = 25.0;

#[derive(Default)]
pub(crate) struct State {
    pub(crate) bags: BTreeMap<u8, Vec<u8>>,
    bag_tricks: BTreeMap<u8, Vec<bool>>,
    tricks: BTreeSet<u8>,
    pub(crate) trick_used: BTreeSet<u8>,
    trick_by: BTreeSet<u8>,
    eats: BTreeMap<u8, i32>,
    last: Vec<(u8, Fx)>,
    stuck: BTreeMap<u8, f32>,
    tattle: Vec<(u8, u8)>,
    tattle_posted: bool,
    bag_at: f32,
    peek: bool,
    compass: Option<Arrow>,
    compass_at: Vector3,
    compass_next: f32,
    fizz_next: f32,
    frost: Gc<SpriteRenderer>,
    frost_since: f32,
    arrows: BTreeMap<u8, Arrow>,
    ghostly: BTreeSet<u8>,
    glows: BTreeMap<u8, Gc<SpriteRenderer>>,
    wrappers: Vec<(Gc<SpriteRenderer>, f32)>,
    dropped: BTreeMap<u8, (f32, f32)>,
    links: Vec<(Gc<Vent>, u8, u8)>,
}
impl State {
    pub(crate) fn empty(&self) -> bool { self.bags.is_empty() && self.stuck.is_empty() && self.wrappers.is_empty() && self.links.is_empty() && self.trick_used.is_empty() }
}

fn slot(v: Vent, s: u8) -> Vent { match s { 0 => v.Left(), 1 => v.Right(), _ => v.Center() } }
fn set_slot(v: Vent, s: u8, to: Vent) { match s { 0 => v.set_Left(to), 1 => v.set_Right(to), _ => v.set_Center(to) } }
fn free_slot(v: Vent) -> Option<u8> { (0..3).find(|s| slot(v, *s).is_null()) }
fn linked(a: Vent, b: Vent) -> bool { (0..3).any(|s| slot(a, s).same(b)) }
/// Two vents far apart, both with a free arrow, in the order every client finds them.
fn pairs() -> Vec<(Vent, Vent, f32)> {
    let Some(ship) = ShipStatus::Instance().live() else { return Vec::new() };
    let mut free: Vec<Vent> = ship.AllVents().iter().filter(|v| v.alive() && !v.name().to_string().starts_with("JackInTheBoxVent_") && free_slot(*v).is_some()).collect();
    free.sort_by_key(|v| v.Id());
    let mut l = Vec::new();
    for i in 0..free.len() {
        for j in i + 1..free.len() {
            if linked(free[i], free[j]) { continue; }
            let d = (free[i].transform().position().xy() - free[j].transform().position().xy()).magnitude();
            if d > 4.0 { l.push((free[i], free[j], d)); }
        }
    }
    l
}
pub(crate) fn submerged() -> bool { guard(|| SubmergedCompatibility::IsSubmerged()).unwrap_or(false) }
fn free_to_snap(p: PlayerControl) -> bool { p.CanMove() && !p.inVent() && !p.onLadder() && !p.inMovingPlat() && !p.walkingToVent() }

impl Treats {
    fn plus<R>(&self, f: impl FnOnce(&mut State) -> R) -> R { self.with(|s| f(&mut s.plus)) }

    // ---- the bag

    pub fn bag_on(&self) -> bool { self.rules().bag }
    pub(crate) fn bag_count(&self, pid: u8) -> usize { self.plus(|s| s.bags.get(&pid).map_or(0, Vec::len)) }
    pub(crate) fn bag_kind(&self, pid: u8, i: usize) -> u8 { self.plus(|s| s.bags.get(&pid).and_then(|b| b.get(i)).copied().unwrap_or(0)) }
    pub(crate) fn remove_from_bag(&self, pid: u8, kind: u8) {
        let host = now::am_host();
        self.plus(|s| {
            let Some(b) = s.bags.get_mut(&pid) else { return };
            let Some(i) = b.iter().position(|k| *k == kind) else { return };
            b.remove(i);
            if host { if let Some(t) = s.bag_tricks.get_mut(&pid) { if i < t.len() { t.remove(i); } } }
            if b.is_empty() { s.bags.remove(&pid); }
        });
    }
    pub(crate) fn request_take(&'static self, c: Candy) {
        let Some(me) = now::me().filter(|p| common::net::alive(*p)) else { return };
        if c.eaten || c.pending() { return; }
        let phase = self.phase();
        if now::am_host() { return self.host_take(me, phase, c.index); }
        self.mark_asked(c.index);
        self.send(9, |w| { w.Write_Byte(phase); w.Write_Byte(c.index); });
    }
    /// Into the bag when there is room, else eaten on the spot (the cabinets).
    pub(crate) fn take_or_eat(&'static self, p: PlayerControl, ph: u8, idx: u8) {
        if self.bag_on() && self.bag_count(p.PlayerId()) < BAG_SIZE { self.host_take(p, ph, idx) } else { self.host_eat(p, ph, idx, None) }
    }
    pub(crate) fn host_take(&'static self, p: PlayerControl, ph: u8, idx: u8) {
        if !now::am_host() && !now::free_play() || !p.alive() || !common::net::alive(p) || Self::in_meeting() || ph != self.phase() { return; }
        let Some(c) = self.with(|s| s.candies.iter().find(|c| c.index == idx).copied()).filter(|c| !c.eaten) else { return };
        let reach = if c.cab != super::cabinets::NONE { self.search_range() } else { self.reach() };
        if (p.GetTruePosition() - c.at).magnitude() > reach + 0.9 { return; }
        let pid = p.PlayerId();
        if !self.bag_on() || self.bag_count(pid) >= BAG_SIZE { return self.host_eat(p, ph, idx, None); }
        let trick = self.take_trick(idx);
        self.send(10, |w| { w.Write_Byte(ph); w.Write_Byte(idx); w.Write_Byte(pid); w.Write_Byte(c.kind); });
        self.apply_taken(ph, idx, pid, c.kind);
        self.plus(|s| s.bag_tricks.entry(pid).or_default().push(trick));
    }
    pub(crate) fn apply_taken(&'static self, ph: u8, idx: u8, pid: u8, kind: u8) {
        let gone = self.with(|s| if ph == s.phase { s.candies.iter_mut().find(|c| c.index == idx).map(|c| { c.eaten = true; c.asked = -10.0; }) } else { None });
        if gone.is_some() { fx::remove(self, idx); }
        self.plus(|s| s.bags.entry(pid).or_default().push(kind));
        let name = self.kind_name(kind);
        if now::me().is_some_and(|m| m.PlayerId() == pid) {
            self.step("Treats", || fx::rustle(0.7));
            let n = self.bag_count(pid);
            let bag = self.flavor.bag_word(de());
            fx::hint(self, &format!("{name} in {bag} ({n}/{BAG_SIZE})"), false);
        }
        self.info(format!("player {pid} put {name} into the bag ({}).", self.bag_count(pid)));
    }
    pub(crate) fn request_bag_eat(&'static self, slot: usize) {
        let Some(me) = now::me().filter(|p| common::net::alive(*p)) else { return };
        let (pid, t) = (me.PlayerId(), engine::time());
        if slot >= self.bag_count(pid) || t - self.plus(|s| s.bag_at) < 0.8 { return; }
        self.plus(|s| s.bag_at = t);
        if now::am_host() { return self.host_bag_eat(me, slot as u8); }
        self.send(11, |w| w.Write_Byte(slot as u8));
    }
    pub(crate) fn host_bag_eat(&'static self, p: PlayerControl, slot: u8) {
        if !now::am_host() && !now::free_play() || !p.alive() || !common::net::alive(p) || Self::in_meeting() { return; }
        let pid = p.PlayerId();
        let Some((kind, trick)) = self.plus(|s| {
            let b = s.bags.get(&pid)?;
            let kind = *b.get(slot as usize)?;
            let first = b.iter().position(|k| *k == kind)?;
            Some((kind, s.bag_tricks.get(&pid).and_then(|t| t.get(first)).copied().unwrap_or(false)))
        }) else { return };
        let phase = self.phase();
        if kind == POISON_KIND { return self.host_poison(p, phase, IDX_BAG); }
        let fx = if trick { self.trick_effect() } else { self.effect_of(kind) };
        self.host_resolve(p, phase, IDX_BAG, fx, kind);
    }

    // ---- the trick candy

    pub(crate) fn take_trick(&self, idx: u8) -> bool { self.plus(|s| s.tricks.remove(&idx)) }
    pub(crate) fn trick_effect(&self) -> Fx {
        let sweet = self.flavor.sweet();
        let bad = |mask: u64| -> Vec<Fx> { super::data::pool(sweet, mask).into_iter().filter(|f| f.bad()).collect() };
        let mut l = bad(self.with(|s| s.effects));
        if l.is_empty() { l = bad(sweet.all_effects()); }
        l[random(l.len())]
    }
    pub(crate) fn can_trick(&self, p: PlayerControl) -> bool {
        let pid = p.PlayerId();
        self.on() && self.rules().trick && common::net::alive(p) && place::impostor(p) && !self.plus(|s| s.trick_used.contains(&pid)) && !Self::in_meeting() && self.phase() > 0
    }
    fn request_trick(&'static self) {
        let Some(me) = now::me() else { return };
        if !self.can_trick(me) || me.inVent() { return; }
        if now::am_host() { return self.host_trick(me); }
        self.send(12, |_| ());
        let pid = me.PlayerId();
        self.plus(|s| s.trick_used.insert(pid));
    }
    pub(crate) fn host_trick(&'static self, p: PlayerControl) {
        if !now::am_host() && !now::free_play() || !p.alive() || !self.on() || !self.rules().trick || !common::net::alive(p) || !place::impostor(p) || Self::in_meeting() { return; }
        let pid = p.PlayerId();
        let (laid, n, idx, kinds) = self.with(|s| (s.plus.trick_by.contains(&pid), s.candies.len(), s.candies.iter().map(|c| c.index as u32 + 1).max().unwrap_or(0), s.kinds));
        if laid || n >= 200 || idx >= IDX_SHOCK as u32 { return; }
        let list: Vec<u8> = (0..KINDS as u8).filter(|k| kinds >> k & 1 != 0).collect();
        if list.is_empty() { return; }
        let (kind, idx, at, ph) = (list[random(list.len())], idx as u8, rounded(p.GetTruePosition()), self.phase());
        self.plus(|s| { s.trick_by.insert(pid); s.tricks.insert(idx); });
        self.send(13, |w| { w.Write_Byte(ph); w.Write_Byte(idx); w.Write_Byte(pid); write_at(w, at); w.Write_Byte(kind); });
        self.apply_trick(ph, idx, pid, at, kind);
    }
    pub(crate) fn apply_trick(&'static self, ph: u8, idx: u8, pid: u8, at: Vector2, kind: u8) {
        self.plus(|s| s.trick_used.insert(pid));
        if ph != self.phase() { return; }
        self.with(|s| s.candies.push(Candy::new(idx, at, kind)));
        self.step("Treats", || fx::rebuild(self));
        if now::me().is_some_and(|m| m.PlayerId() == pid) {
            let word = self.flavor.word(de());
            fx::hint(self, &if de() { format!("Trick {word} gelegt") } else { format!("Trick {word} laid") }, self.flavor.sweet() == Sweet::Cookie);
        }
        self.info(format!("player {pid} laid a Trick {} ({}) at {:.1},{:.1}.", self.flavor.word(false), self.kind_name(kind), at.x, at.y));
    }

    // ---- after eating, shock, copycat

    pub(crate) fn shock_name(&self) -> &'static str { say("Zuckerschock", "Sugar Shock") }
    pub(crate) fn after_eat(&'static self, eater: PlayerControl, real: Fx, idx: u8) {
        if !eater.alive() || idx == IDX_SHOCK || idx == IDX_DIRECT || self.flavor.is_boot(idx) { return; }
        let pid = eater.PlayerId();
        let n = self.plus(|s| {
            if !real.stand_in() && real != Fx::Regurgitate {
                s.last.push((pid, real));
                if s.last.len() > 32 { s.last.remove(0); }
            }
            let n = s.eats.entry(pid).or_insert(0);
            *n += 1;
            *n
        });
        if n == 3 && self.rules().shock && common::net::alive(eater) {
            self.info(format!("{} ate a third {} since the meeting: Sugar Shock.", common::people::name(eater), self.flavor.word(false).to_lowercase()));
            let ph = self.phase();
            self.host_resolve(eater, ph, IDX_SHOCK, Fx::SugarCrash, IDX_DIRECT);
        }
    }
    pub(crate) fn last_other_effect(&self, pid: u8) -> Option<Fx> { self.plus(|s| s.last.iter().rev().find(|l| l.0 != pid).map(|l| l.1)) }

    // ---- what starts and ends with an effect

    pub(crate) fn plus_begin(&'static self, p: PlayerControl, id: u32) -> Option<String> {
        let a = self.with(|s| s.active.iter().find(|a| a.id == id).copied())?;
        let local = now::me().is_some_and(|m| m.same(p));
        match a.fx {
            Fx::PeekAPop if local => { self.step("Treats", || self.open_admin()); None }
            Fx::VentMint if a.imp && !self.link_pair(a.p1, a.owner) && local => Some(say("Auf dieser Karte ist kein Vent mehr frei.", "No vent left to link on this map.").into()),
            Fx::HomingHumbug if local && submerged() => Some(say("Auf dieser Karte wirkt sie nicht.", "It does nothing on this map.").into()),
            _ => None,
        }
    }
    pub(crate) fn plus_end(&'static self, p: Option<PlayerControl>, a: &Active) {
        let local = p.is_some_and(|p| now::me().is_some_and(|m| m.same(p)));
        match a.fx {
            Fx::PeekAPop if local => self.close_admin(),
            Fx::VentMint => {
                if a.imp { self.unlink(Some(a.owner)); }
                if local && !a.imp { hide_vent_button(); }
            }
            Fx::GhostlyGum => set_alpha(p, 1.0, false),
            _ => {}
        }
    }
    fn open_admin(&self) {
        let Some(h) = now::hud() else { return };
        if MapBehaviour::Instance().live().is_some_and(|m| m.isActiveAndEnabled()) { return; }
        h.InitMap();
        if let Some(m) = MapBehaviour::Instance().live() { m.ShowCountOverlay(true, true, false); self.plus(|s| s.peek = true); }
    }
    fn close_admin(&self) {
        if !self.plus(|s| std::mem::replace(&mut s.peek, false)) { return; }
        guard(|| if let Some(m) = MapBehaviour::Instance().live().filter(|m| m.IsOpen()) { m.Close(); }).ok();
    }

    // ---- Vent Mint

    pub(crate) fn pick_vent_pair(&self) -> u8 {
        guard(|| {
            let l = pairs();
            if l.is_empty() { return IDX_DIRECT; }
            let mut far: Vec<usize> = (0..l.len().min(254)).collect();
            far.sort_by(|a, b| l[*b].2.total_cmp(&l[*a].2));
            far.truncate((l.len() / 2).max(1));
            far[random(far.len())] as u8
        }).unwrap_or(IDX_DIRECT)
    }
    fn link_pair(&self, index: u8, owner: u8) -> bool {
        guard(|| {
            let l = pairs();
            let Some((a, b, d)) = (index != IDX_DIRECT).then(|| l.get(index as usize).copied()).flatten() else { return false };
            let (Some(sa), Some(sb)) = (free_slot(a), free_slot(b)) else { return false };
            set_slot(a, sa, b);
            set_slot(b, sb, a);
            self.plus(|s| { s.links.push((Gc::new(a), sa, owner)); s.links.push((Gc::new(b), sb, owner)); });
            self.info(format!("Vent Mint: vents {} and {} linked for player {owner} ({d:.0} m).", a.Id(), b.Id()));
            true
        }).unwrap_or(false)
    }
    fn unlink(&self, owner: Option<u8>) {
        let gone: Vec<(Gc<Vent>, u8)> = self.plus(|s| {
            let out = s.links.iter().filter(|l| owner.is_none_or(|o| l.2 == o)).map(|l| (l.0.clone(), l.1)).collect();
            s.links.retain(|l| owner.is_some_and(|o| l.2 != o));
            out
        });
        for (v, s) in &gone { guard(|| if let Some(v) = v.live() { set_slot(v, *s, Vent::NULL) }).ok(); }
        if !gone.is_empty() { self.info("Vent Mint: vent link removed."); }
    }
    /// Somebody else's linked pair: its arrow stays closed for this player.
    pub(crate) fn foreign_link(&self, from: Vent, to: Vent, me: u8) -> bool {
        let l: Vec<(Gc<Vent>, u8, u8)> = self.plus(|s| s.links.clone());
        l.iter().any(|(v, s, o)| v.live().is_some_and(|v| v.same(from) && slot(v, *s).same(to)) && *o != me)
    }

    // ---- what the task panel says

    pub(crate) fn fake_task_line(&self) -> Option<String> {
        let me = now::me()?;
        let a = self.get(me.PlayerId(), Fx::NothingQ)?;
        if engine::time() - a.started < 2.0 { return None; }
        Some(fx::fake_sabotage(a.p1, engine::time() - a.started))
    }

    // ---- Sticky Toffee

    pub(crate) fn stick(&'static self, killer: PlayerControl, target: PlayerControl) {
        let Some(a) = self.get(target.PlayerId(), Fx::StickyToffee) else { return };
        let until = engine::time() + 5.0;
        let k = killer.PlayerId();
        self.plus(|s| s.stuck.insert(k, until));
        self.end(a.id, "toffee stuck to the killer");
        self.info(format!("{} is stuck in {} for 5 s.", common::people::name(killer), Fx::StickyToffee.name(self.flavor.sweet())));
    }
    pub(crate) fn anybody_stuck(&self) -> bool { self.plus(|s| !s.stuck.is_empty()) }
    pub(crate) fn stuck(&self, pid: u8) -> f32 { self.plus(|s| if s.stuck.get(&pid).is_some_and(|t| engine::time() < *t) { 0.5 } else { 1.0 }) }

    // ---- meetings

    pub(crate) fn plus_meeting_start(&'static self) {
        let eaters: Vec<u8> = self.with(|s| s.active.iter().filter(|a| a.fx == Fx::TattletaleTaffy).map(|a| a.owner).collect());
        let notes: Vec<(u8, u8)> = eaters.into_iter().filter_map(|id| {
            let p = now::player(id).filter(|p| common::net::alive(*p))?;
            Some((id, place::room_at(p.GetTruePosition()).map_or(u8::MAX, |r| r.RoomId().0 as u8)))
        }).collect();
        self.plus(|s| {
            s.eats.clear();
            s.trick_used.clear();
            s.trick_by.clear();
            s.tricks.clear();
            s.tattle = notes;
            s.tattle_posted = false;
        });
        self.clear_screen();
    }
    pub(crate) fn meeting_end(&self) { self.plus(|s| { s.tattle.clear(); s.tattle_posted = false; }); }
    fn post_tattle(&self) {
        let (posted, notes) = self.plus(|s| (s.tattle_posted, s.tattle.clone()));
        if posted || notes.is_empty() || !MeetingHud::Instance().alive() { return; }
        let Some(chat) = now::hud().and_then(|h| h.Chat().live()) else { return };
        self.plus(|s| s.tattle_posted = true);
        let name = Fx::TattletaleTaffy.name(self.flavor.sweet());
        for (pid, room) in notes {
            let who = now::player(pid).map_or("?".into(), common::people::name);
            let at = place::room_name(room).unwrap_or_else(|| say("irgendwo im Nirgendwo", "somewhere nowhere").into());
            let line = if de() { format!("{name}: {who} war zu Beginn des Meetings in {at}.") } else { format!("{name}: {who} was in {at} when the meeting began.") };
            guard(|| chat.AddChatWarning(&*line)).ok();
            self.info(format!("tattle: {who} in {at}."));
        }
    }

    // ---- the buttons "TRICK"/"HOME" and "BAG"

    pub(crate) fn wants_home(&self, p: PlayerControl) -> bool { common::net::alive(p) && self.has(p.PlayerId(), Fx::HomingHumbug) }
    pub(crate) fn button_pressed(&'static self) {
        let Some(me) = now::me() else { return };
        if !me.CanMove() || me.inVent() { return; }
        if self.wants_home(me) { return self.go_home(me); }
        self.request_trick();
    }
    fn go_home(&'static self, me: PlayerControl) {
        let Some(a) = self.get(me.PlayerId(), Fx::HomingHumbug) else { return };
        if submerged() || !free_to_snap(me) { return; }
        self.step("Treats", || {
            let ship = ShipStatus::Instance();
            let id = me.PlayerId() as f32 * 1.3;
            me.NetTransform().RpcSnapTo(ship.MeetingSpawnCenter() + v2(0.35 * id.cos(), 0.25 * id.sin()));
            fx::rustle(0.6);
            self.info(format!("{}: {} went back to the meeting spot.", Fx::HomingHumbug.name(self.flavor.sweet()), common::people::name(me)));
        });
        self.end(a.id, "used");
    }

    // ---- every frame

    pub(crate) fn plus_tick(&'static self, meeting: bool) {
        super::bag_window::tick(self, meeting);
        let t = engine::time();
        self.plus(|s| s.stuck.retain(|_, until| t < *until));
        self.wrappers_tick(meeting);
        if meeting {
            self.clear_screen();
            self.post_tattle();
            return;
        }
        let Some(me) = now::me() else { return };
        let id = me.PlayerId();
        let mine = self.running_of(id);
        let has = |fx: Fx| mine.iter().any(|a| a.fx == fx);
        self.step("Treats", || self.compass_tick(has(Fx::CandyCornCompass).then_some(me)));
        self.step("Treats", || self.fizz_tick(has(Fx::FizzPop).then_some(me)));
        self.step("Treats", || self.frost_tick(has(Fx::BrainFreeze)));
        self.step("Treats", || self.tattle_arrows(me));
        self.step("Treats", || self.vent_mint_tick(me));
        self.step("Treats", || self.ghostly_tick());
        self.step("Treats", || self.sticky_tick(me));
    }
    fn clear_screen(&self) {
        self.compass_tick(None);
        self.frost_tick(false);
        let arrows: Vec<Arrow> = self.plus(|s| std::mem::take(&mut s.arrows).into_values().collect());
        for a in arrows { destroy_arrow(&a); }
        self.close_admin();
    }
    pub(crate) fn plus_clear(&'static self) {
        super::bag_window::close(self);
        self.clear_screen();
        self.unlink(None);
        let (wrappers, ghostly, glows): (Vec<_>, Vec<u8>, Vec<_>) = self.plus(|s| (std::mem::take(&mut s.wrappers), s.ghostly.iter().copied().collect(), std::mem::take(&mut s.glows).into_values().collect()));
        for (r, _) in wrappers { destroy_renderer(r); }
        for p in ghostly { set_alpha(now::player(p), 1.0, true); }
        for r in glows { destroy_renderer(r); }
        self.plus(|s| *s = State::default());
    }

    fn vent_mint_tick(&'static self, me: PlayerControl) {
        let Some(a) = self.get(me.PlayerId(), Fx::VentMint).filter(|a| !a.imp) else { return };
        if me.inVent() { self.edit(a.id, |a| a.entered = true); }
        else if a.entered { return self.end(a.id, "vent trip done"); }
        guard(|| {
            let Some(h) = now::hud() else { return };
            if let Some(b) = h.ImpostorVentButton().live().filter(|b| !b.isActiveAndEnabled()) { if h.ReportButton().live().is_some_and(|r| r.isActiveAndEnabled()) { b.Show(); } }
        }).ok();
    }
    fn compass_tick(&self, me: Option<PlayerControl>) {
        let Some(me) = me else { if let Some(a) = self.plus(|s| s.compass.take()) { destroy_arrow(&a); } return };
        let t = engine::time();
        if t >= self.plus(|s| s.compass_next) {
            let from = me.GetTruePosition();
            let best = now::players().into_iter().filter(|p| !p.same(me) && common::net::alive(*p)).min_by(|a, b| (a.GetTruePosition() - from).magnitude().total_cmp(&(b.GetTruePosition() - from).magnitude()));
            self.plus(|s| s.compass_next = t + 0.25);
            let Some(best) = best else { return self.compass_tick(None) };
            let at = best.transform().position();
            self.plus(|s| s.compass_at = at);
        }
        let (arrow, at) = self.plus(|s| (s.compass.clone(), s.compass_at));
        let arrow = arrow.unwrap_or_else(|| { let a = Arrow::new(Color::rgb(1.0, 0.78, 0.25)); common::stream::hide(a.arrow()); let b = a.clone(); self.plus(|s| s.compass = Some(b)); a });
        arrow.Update_Vector3_Nullable(at, &il2::host::Managed::NULL);
        arrow.arrow().SetActive(true);
    }
    fn fizz_tick(&self, me: Option<PlayerControl>) {
        let Some(me) = me else { return };
        let t = engine::time();
        if t < self.plus(|s| s.fizz_next) { return; }
        self.plus(|s| s.fizz_next = t + Detective::footprintIntervall().max(0.25));
        for p in now::players() {
            if !p.same(me) && common::net::alive(p) && !p.inVent() { FootprintHolder::Instance().MakeFootprint(p); }
        }
    }
    fn frost_tick(&self, want: bool) {
        let (frost, since) = self.plus(|s| (s.frost.clone(), s.frost_since));
        if !want {
            if let Some(r) = frost.live() { r.set_enabled(false); }
            return self.plus(|s| s.frost_since = 0.0);
        }
        let since = if since > 0.0 { since } else { let t = engine::time(); self.plus(|s| s.frost_since = t); fx::crackle(); t };
        let r = frost.live().unwrap_or_else(|| { let r = hud::picture("TreatFrost", fx::frost_sprite(self), 155); self.plus(|s| s.frost = Gc::new(r)); r });
        hud::cover(r, -47.0);
        r.set_color(Color::new(1.0, 1.0, 1.0, 0.85 * ((engine::time() - since) / 0.25).clamp(0.0, 1.0)));
        r.set_enabled(true);
    }
    fn tattle_arrows(&self, me: PlayerControl) {
        let mine = me.PlayerId();
        let mut want = BTreeSet::new();
        if place::impostor(me) && common::net::alive(me) {
            let t = engine::time();
            let targets: Vec<u8> = self.with(|s| s.active.iter().filter(|a| a.fx == Fx::TattletaleTaffy && a.owner != mine && t - a.started <= 10.0).map(|a| a.owner).collect());
            for id in targets {
                let Some(p) = now::player(id).filter(|p| common::net::alive(*p)) else { continue };
                want.insert(id);
                let arrow = self.plus(|s| s.arrows.get(&id).cloned()).filter(|a| a.arrow().alive()).unwrap_or_else(|| {
                    let a = Arrow::new(Color::rgb(1.0, 0.25, 0.25));
                    common::stream::hide(a.arrow());
                    let b = a.clone();
                    self.plus(|s| s.arrows.insert(id, b));
                    a
                });
                arrow.Update_Vector3_Nullable(p.transform().position(), &il2::host::Managed::NULL);
                arrow.arrow().SetActive(true);
            }
        }
        let gone: Vec<Arrow> = self.plus(|s| {
            let ids: Vec<u8> = s.arrows.keys().copied().filter(|k| !want.contains(k)).collect();
            ids.into_iter().filter_map(|i| s.arrows.remove(&i)).collect()
        });
        for a in gone { destroy_arrow(&a); }
    }
    fn ghostly_tick(&self) {
        let eaters: Vec<u8> = self.with(|s| s.active.iter().filter(|a| a.fx == Fx::GhostlyGum).map(|a| a.owner).collect());
        for id in &eaters {
            let Some(p) = now::player(*id).filter(|p| common::net::alive(*p)) else { continue };
            self.plus(|s| s.ghostly.insert(*id));
            set_alpha(Some(p), 0.4, false);
        }
        let over: Vec<u8> = self.plus(|s| s.ghostly.iter().copied().filter(|g| !eaters.contains(g)).collect());
        for id in over {
            let p = now::player(id);
            if p.is_some_and(|p| p.inVent()) { continue; }
            set_alpha(p, 1.0, false);
            self.plus(|s| s.ghostly.remove(&id));
        }
    }
    fn sticky_tick(&self, me: PlayerControl) {
        let (stuck, t): (Vec<(u8, f32)>, f32) = (self.plus(|s| s.stuck.iter().map(|(k, v)| (*k, *v)).collect()), engine::time());
        let mut want = BTreeSet::new();
        let k = hud::per_world();
        for (id, until) in stuck {
            let Some(p) = now::player(id).filter(|p| common::net::alive(*p) && !p.inVent() && t < until) else { continue };
            if !p.same(me) && (p.GetTruePosition() - me.GetTruePosition()).magnitude() > 6.0 { continue; }
            let feet = p.GetTruePosition();
            let Some((ui, _)) = hud::on_screen(v3(feet.x, feet.y + 0.05, 0.0)) else { continue };
            want.insert(id);
            let r = self.plus(|s| s.glows.get(&id).cloned()).and_then(|g| g.live()).unwrap_or_else(|| {
                let r = hud::picture(&format!("sticky{id}"), hud::glow(), 184);
                self.plus(|s| s.glows.insert(id, Gc::new(r)));
                r
            });
            r.transform().set_position(ui + v3(0.0, 0.0, 0.5));
            r.transform().set_localScale(v3(1.5 * k, 0.6 * k, k));
            r.set_color(Color::new(0.78, 0.45, 0.12, 0.6));
            r.set_enabled(true);
        }
        let gone: Vec<Gc<SpriteRenderer>> = self.plus(|s| {
            let ids: Vec<u8> = s.glows.keys().copied().filter(|k| !want.contains(k)).collect();
            ids.into_iter().filter_map(|i| s.glows.remove(&i)).collect()
        });
        for r in gone { destroy_renderer(r); }
    }
    fn wrappers_tick(&self, meeting: bool) {
        let t = engine::time();
        if !meeting {
            let eaters: Vec<u8> = self.with(|s| s.active.iter().filter(|a| a.fx == Fx::WrapperTrail).map(|a| a.owner).collect());
            for id in eaters {
                let Some(p) = now::player(id).filter(|p| common::net::alive(*p) && !p.inVent()) else { continue };
                let at = p.GetTruePosition();
                if self.plus(|s| s.dropped.get(&id).is_some_and(|l| (at - v2(l.0, l.1)).magnitude() < 0.9)) { continue; }
                self.plus(|s| s.dropped.insert(id, (at.x, at.y)));
                if self.plus(|s| s.wrappers.len()) >= 150 { let old = self.plus(|s| s.wrappers.remove(0)); destroy_renderer(old.0); }
                let go = GameObject::named("wrapper");
                go.set_layer(11);
                let pos = at + v2(Random::value() * 0.2 - 0.1, Random::value() * 0.1 - 0.05);
                go.transform().set_position(v3(pos.x, pos.y, pos.y / 1000.0 + 0.0008));
                go.transform().set_rotation(Quaternion::euler_z(Random::value() * 360.0));
                let r = go.add::<SpriteRenderer>();
                r.set_sprite(fx::wrapper_sprite(self, random(3)));
                self.plus(|s| s.wrappers.push((Gc::new(r), t)));
            }
        }
        let list: Vec<(Gc<SpriteRenderer>, f32)> = self.plus(|s| s.wrappers.clone());
        for (r, born) in list {
            let age = t - born;
            match r.live() {
                Some(r) if age <= WRAPPER_LIFE => r.set_color(Color::new(1.0, 1.0, 1.0, ((WRAPPER_LIFE - age) / 5.0).clamp(0.0, 1.0))),
                _ => destroy_renderer(r),
            }
        }
        self.plus(|s| s.wrappers.retain(|w| w.0.live().is_some() && t - w.1 <= WRAPPER_LIFE));
    }
}

/// Double Dip: the vote of an eater counts once more.
pub(crate) fn double_votes(t: &'static Treats, hud: MeetingHud, result: &tor::Dict_u8_i32) {
    if result.is_null() || !hud.alive() || !t.busy() || hud.playerStates().is_null() { return; }
    for area in hud.playerStates().iter() {
        if area.is_null() || !t.has(area.TargetPlayerId(), Fx::DoubleDip) { continue; }
        let to = area.VotedFor();
        if to == 252 || to == 254 || to == 255 { continue; }
        let Some(voter) = now::player(area.TargetPlayerId()).filter(|p| common::net::alive(*p)) else { continue };
        let to = swapped(to);
        let n = result.get(&to).unwrap_or(0) + 1;
        result.set(&to, &n);
        t.info(format!("{}: {}'s vote counts twice.", Fx::DoubleDip.name(t.flavor.sweet()), common::people::name(voter)));
    }
}
/// The Swapper moves the votes of two players.
fn swapped(id: u8) -> u8 {
    guard(|| {
        if id == 253 || !Swapper::swapper().live().and_then(now::data).is_some_and(|d| !d.IsDead()) { return id; }
        let (a, b) = (Swapper::playerId1(), Swapper::playerId2());
        if a == 255 || b == 255 { return id; }
        if id == a { b } else if id == b { a } else { id }
    }).unwrap_or(id)
}
/// PlayerVoteArea.SkippedVote: a C# constant, there is no field to read.
const SKIPPED_VOTE: u8 = 253;
/// The second icon on the results screen.
pub(crate) fn double_icons(t: &'static Treats, hud: MeetingHud, states: Arr<MeetingHud_VoterState>) {
    if !hud.alive() || states.is_null() || !t.busy() { return; }
    let list: Vec<MeetingHud_VoterState> = states.iter().collect();
    let dead = |id: u8| GameData::Instance().live().and_then(|g| g.GetPlayerById(id).live()).is_none_or(|i| i.IsDead());
    let mut extra: BTreeMap<u8, i32> = BTreeMap::new();
    for s in &list {
        if !t.has(s.VoterId, Fx::DoubleDip) || dead(s.VoterId) { continue; }
        let skipped = s.VotedForId == SKIPPED_VOTE;
        let key = if skipped { 253 } else { s.VotedForId };
        if !skipped && (key == 252 || key == 254 || key == 255) { continue; }
        let same = |o: &&MeetingHud_VoterState| if skipped { o.VotedForId == SKIPPED_VOTE } else { o.VotedForId != SKIPPED_VOTE && o.VotedForId == key };
        let mut shown = list.iter().filter(|o| !dead(o.VoterId)).filter(same).count() as i32;
        guard(|| if Mayor::voteTwice() && Mayor::mayor().live().is_some_and(|m| list.iter().any(|o| o.VoterId == m.PlayerId() && same(&o))) { shown += 1; }).ok();
        let before = *extra.get(&key).unwrap_or(&0);
        extra.insert(key, before + 1);
        let parent = if skipped {
            hud.SkippedVoting().transform()
        } else {
            let show_on = swapped(key);
            let Some(area) = hud.playerStates().iter().find(|x| !x.is_null() && x.TargetPlayerId() == show_on) else { continue };
            area.transform()
        };
        let Some(info) = GameData::Instance().live().and_then(|g| g.GetPlayerById(s.VoterId).live()) else { continue };
        hud.BloopAVoteIcon(info, shown + before, parent);
    }
}

fn hide_vent_button() {
    guard(|| {
        let Some(me) = now::me() else { return };
        if Helpers::roleCanUseVents(me) { return; }
        if let Some(b) = now::hud().and_then(|h| h.ImpostorVentButton().live()) { b.Hide(); }
    }).ok();
}
fn set_alpha(p: Option<PlayerControl>, a: f32, force: bool) {
    guard(|| if let Some(p) = p.filter(|p| p.alive()) { if let Some(c) = p.cosmetics().live() { if force || !p.inVent() { c.SetPhantomRoleAlpha(a); } } }).ok();
}
fn destroy_arrow(a: &Arrow) { guard(|| if a.arrow().alive() { UObject::Destroy(a.arrow()); }).ok(); }
fn destroy_renderer(r: Gc<SpriteRenderer>) { if let Some(r) = r.live() { UObject::Destroy(r.gameObject()); } }
