//! Museum shop: pay exactly what the receipt says.
use crate::tools::*;
use atlas_base::prelude::*;
use games::Input;

struct Coin { file: &'static str, worth: i32, at: Vector2, r: f32 }
const fn coin(file: &'static str, worth: i32, at: Vector2, r: f32) -> Coin { Coin { file, worth, at, r } }
static MONEY: [Coin; 5] = [
    coin("task_coin1.png", 1, v2(1.2, 1.55), 0.42), coin("task_coin2.png", 2, v2(2.4, 1.55), 0.42), coin("task_note5.png", 5, v2(1.8, 0.55), 0.8),
    coin("task_note10.png", 10, v2(1.8, -0.45), 0.8), coin("task_note20.png", 20, v2(1.8, -1.45), 0.8),
];
const TRAY: Vector2 = v2(-1.05, -1.15);
const HALF: Vector2 = v2(1.7, 0.72);

#[derive(Default)]
pub struct Till { red: Red, shown: Say, paid: Vec<Gc<SpriteRenderer>>, drag: Option<(Gc<SpriteRenderer>, i32)>, price: i32, sum: i32, errors: u32, #[cfg(feature = "play")] script: kit::Script }
impl Mechanic for Till {
    fn build(&mut self, k: &Kit) {
        let root = k.root.get();
        k.sprite(root, "task_shop_panel.png", Vector2::ZERO, 0);
        self.red = Red::new(k.sprite(root, "task_tray.png", TRAY, 1), Color::rgb(1.0, 0.5, 0.5));
        k.sprite(root, "task_receipt.png", v2(-2.3, 1.05), 1);
        for m in &MONEY { k.sprite(root, m.file, m.at, 2); }
        while self.price % 5 == 0 { self.price = 13 + pick(27) as i32; }
        k.text(root, v2(-2.3, 1.75), "TOTAL", 2.2, Color::rgb(0.2, 0.2, 0.22), 3);
        k.text(root, v2(-2.3, 1.25), &self.price.to_string(), 4.2, Color::rgb(0.1, 0.1, 0.12), 3);
        self.shown = Say::new(k.text(root, v2(-2.3, 0.5), "0", 3.0, Color::rgb(0.25, 0.45, 0.3), 3));
    }
    fn tick(&mut self, k: &Kit, i: Input) {
        self.red.tick(i.dt);
        if self.done() { return; }
        if i.pressed && self.drag.is_none() {
            self.drag = MONEY.iter().find(|m| i.at.distance(m.at) < m.r).map(|m| (Gc::new(k.sprite(k.root.get(), m.file, i.at, 6)), m.worth));
        }
        let Some((r, worth)) = self.drag.take() else { return };
        put(r.transform(), i.at);
        if i.down { self.drag = Some((r, worth)); return; }
        if !kit::within(i.at, TRAY, HALF) { UObject::Destroy(r.gameObject()); return; }
        layer(r.get(), 2 + self.paid.len() as i32 % 3);
        self.paid.push(r);
        self.sum += worth;
        if self.sum > self.price {
            for r in self.paid.drain(..) { UObject::Destroy(r.gameObject()); }
            self.sum = 0;
            self.red.hit();
            self.errors += 1;
        }
        self.shown.number(self.sum as i64, || self.sum.to_string());
    }
    fn progress(&self) -> f32 { self.sum as f32 / self.price.max(1) as f32 }
    fn done(&self) -> bool { self.price > 0 && self.sum == self.price }
    fn errors(&self) -> u32 { self.errors }
    #[cfg(feature = "play")]
    fn play(&mut self, _: &Kit, dt: f32) -> (Vector2, bool) {
        if self.script.is_empty() { for c in change(self.price - self.sum) { self.script.drag(MONEY[c].at, TRAY + v2(roll(-1.0, 1.0), roll(-0.4, 0.4)), 0.35); } }
        self.script.next(dt)
    }
}
/// As few pieces as possible.
#[cfg(any(test, feature = "play"))]
fn change(mut sum: i32) -> Vec<usize> { (0..MONEY.len()).rev().flat_map(|i| { let n = sum / MONEY[i].worth; sum %= MONEY[i].worth; vec![i; n as usize] }).collect() }
#[test]
fn exact() { for sum in 13..40 { assert_eq!(change(sum).iter().map(|c| MONEY[*c].worth).sum::<i32>(), sum); } }
