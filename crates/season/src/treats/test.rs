//! For the test runs: `do tormods treats <candy|cookie> <what> [..]`.
use super::data::*;
use super::{bag_window, cabinets, fx, menu, touch, Sweet, Treats};
use crate::prelude::*;

fn pick(name: Option<&&str>) -> Option<&'static Treats> {
    let sweet = match name { Some(&"candy") => Sweet::Candy, Some(&"cookie") => Sweet::Cookie, _ => return None };
    super::all().into_iter().find(|t| t.flavor.sweet() == sweet)
}
fn go(to: Vector2) { if let Some(me) = now::me() { me.NetTransform().RpcSnapTo(to); } }

fn state(t: &'static Treats) -> String {
    let names = t.flavor.kind_names();
    let candies = t.candies().iter().map(|c| format!("{}:{}@{:.1},{:.1}{}{}", c.index, names[c.kind as usize], c.at.x, c.at.y, if c.eaten { " eaten" } else { "" }, if c.cab != cabinets::NONE { format!(" cab {}", c.cab) } else { String::new() })).collect::<Vec<_>>().join("; ");
    let active = t.with(|s| s.active.iter().map(|a| format!("{:?} of {} left {:.1} meetings {}{}", a.fx, a.owner, a.left, a.meetings, if a.used { " used" } else { "" })).collect::<Vec<_>>().join("; "));
    let cabs = cabinets::list(t).iter().map(|(i, p, o)| format!("{i}@{:.1},{:.1}{}", p.x, p.y, if *o { " open" } else { "" })).collect::<Vec<_>>().join("; ");
    let mine = now::me().map(|me| {
        let id = me.PlayerId();
        let light = now::data(me).zip(ShipStatus::Instance().live()).map_or(0.0, |(d, s)| s.CalculateLightRadius(d));
        let bag = (0..t.bag_count(id)).map(|i| names[t.bag_kind(id, i) as usize]).collect::<Vec<_>>().join(",");
        let list = t.running_of(id);
        format!("me at {:.1},{:.1} light {light:.2} speed {:.2} scale {:.2} bag [{bag}]", me.GetTruePosition().x, me.GetTruePosition().y, speed(&list, t.flavor.avalanche_slow(id)) * t.flavor.slow(id), me.transform().localScale().x)
    }).unwrap_or_default();
    format!("on {} phase {} candies [{candies}] active [{active}] cabinets [{cabs}] {mine} hint '{}'", t.on(), t.phase(), fx::hint_shown(t))
}

il2::on_test! {
    // treats <candy|cookie> on|off|spawn|state|draw|fx <Effect>|near <i>|eat <i>|take <i>|slot <i>|bag|menu|button|press|cab <i>|search <i>|end
    "treats" => |a| {
        let Some(t) = pick(a.first()) else { return "no such box".into() };
        let arg = a.get(2).copied().unwrap_or("");
        let n: u8 = arg.parse().unwrap_or(0);
        let Some(me) = now::me() else { return "no player".into() };
        match a.get(1).copied().unwrap_or("state") {
            "on" => t.set_enabled(true),
            "off" => t.set_enabled(false),
            "spawn" => t.host_spawn(),
            "draw" => return (0..KINDS as u8).map(|k| format!("{}={:?}", t.kind_name(k), t.effect_of(k))).collect::<Vec<_>>().join(", "),
            "fx" => match Fx::ALL.iter().find(|f| format!("{f:?}").eq_ignore_ascii_case(arg)) {
                Some(f) => t.host_eat(me, 0, 0, Some(*f)),
                None => return "no such effect".into(),
            },
            "near" => if let Some(c) = t.candies().into_iter().find(|c| c.index == n) { go(c.at + v2(-0.6, 0.3)) },
            // one where nothing of the game is in reach, that would own the use button
            "free" => if let Some(c) = free(t) { go(c + v2(-0.6, 0.3)) },
            "eat" => t.host_eat(me, t.phase(), n, None),
            "take" => t.host_take(me, t.phase(), n),
            "slot" => t.request_bag_eat(n as usize),
            "bag" => bag_window::toggle(t),
            "menu" => menu::toggle(t),
            "button" => t.button_pressed(),
            "press" => touch::pressed(t),
            "cab" => if let Some((_, p, _)) = cabinets::list(t).into_iter().find(|c| c.0 == n) { go(p + v2(0.0, -0.35)) },
            "search" => cabinets::test_search(t, n),
            "end" => for a in t.running_of(me.PlayerId()) { t.end(a.id, "test") },
            _ => {}
        }
        state(t)
    };
}

fn free(t: &'static Treats) -> Option<Vector2> {
    macro_rules! places { ($class:ty) => { UObject::find_all::<$class>(false).iter().filter(|c| c.alive()).map(|c| c.transform().position().xy()) } }
    let used: Vec<Vector2> = places!(Console).chain(places!(SystemConsole)).chain(places!(MapConsole)).collect();
    let mut l: Vec<Vector2> = t.candies().into_iter().map(|c| c.at).collect();
    l.sort_by_key(|at| used.iter().filter(|u| (**u - *at).sqr_magnitude() < 6.25).count());
    l.first().copied()
}
