//! A place on the grid of The Other Roles for a button that comes on top of whatever role the player has: the first one that is free right now.
//! `season::slots::place(&button)` in every frame in which it is shown.
use crate::prelude::*;
use tor::{CustomButton, CustomButton_ButtonPositions as Grid};

fn same(a: Vector3, b: Vector3) -> bool { (a.x - b.x).abs() < 0.25 && (a.y - b.y).abs() < 0.25 }
fn taken(b: &CustomButton) -> Vec<Vector3> {
    let mut l: Vec<Vector3> = CustomButton::buttons().to_vec().iter().filter(|x| !x.is_null() && !x.same(b) && !x.mirror() && engine::active_self(x.actionButtonGameObject())).map(|x| x.PositionOffset()).collect();
    // those of the game are no CustomButtons but share the grid
    if let Some((h, u)) = b.hudManager().live().and_then(|h| Some((h, h.UseButton().live()?))) {
        let zero = u.transform().localPosition();
        let own: [ActionButton; 5] = [h.ImpostorVentButton().up(), h.SabotageButton().up(), h.AbilityButton().up(), h.PetButton().up(), h.KillButton().up()];
        l.extend(own.into_iter().filter(|x| x.alive() && x.isActiveAndEnabled()).map(|x| x.transform().localPosition() - zero));
    }
    l
}
/// The buttons placed so far: its object in the game, the frame it was last seen in, the frame it was last placed in.
static SEEN: MainCell<RefCell<Vec<(usize, i32, i32)>>> = MainCell::new(RefCell::new(Vec::new()));
/// Looking at every button of the game costs more than all the rest of this: at once for a button that just came up, then in every sixth frame.
fn due(b: &CustomButton) -> bool {
    let (n, key) = (engine::frame_count(), b.actionButtonGameObject().ptr() as usize);
    let mut seen = SEEN.borrow_mut();
    let Some(e) = seen.iter_mut().find(|e| e.0 == key) else {
        // the buttons are made anew with every HudManager
        seen.retain(|e| n - e.1 < 600);
        seen.push((key, n, n));
        return true;
    };
    let new = n - e.1 > 1;
    e.1 = n;
    if new || n - e.2 >= 6 { e.2 = n; }
    e.2 == n
}
pub fn place(b: &CustomButton) {
    if b.is_null() || !engine::active_self(b.actionButtonGameObject()) || !due(b) { return; }
    let taken = taken(b);
    let all = [Grid::lowerRowCenter(), Grid::lowerRowLeft(), Grid::upperRowFarLeft(), Grid::upperRowLeft(), Grid::highRowRight()];
    let at = all.into_iter().find(|p| !taken.iter().any(|t| same(*t, *p))).unwrap_or_else(|| Grid::highRowRight() + v3(0.0, 0.6, 0.0));
    b.set_PositionOffset(at);
}
