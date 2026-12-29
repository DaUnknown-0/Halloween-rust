//! `new System.Random(seed)` of .NET: every client has to come to the same line, those with the C# version as well.

pub struct Seeded { s: [i32; 56], a: usize, b: usize }
impl Seeded {
    pub fn new(seed: i32) -> Self {
        let mut s = [0i32; 56];
        let (mut j, mut k, mut at) = (161803398 - seed.checked_abs().unwrap_or(i32::MAX), 1, 0);
        s[55] = j;
        for _ in 1..55 { at = (at + 21) % 55; s[at] = k; k = j - k; if k < 0 { k += i32::MAX; } j = s[at]; }
        for _ in 0..4 { for i in 1..56 { s[i] = s[i].wrapping_sub(s[1 + (i + 30) % 55]); if s[i] < 0 { s[i] = s[i].wrapping_add(i32::MAX); } } }
        Seeded { s, a: 0, b: 21 }
    }
    /// 0 up to but not including 1 (`NextDouble`).
    pub fn unit(&mut self) -> f64 {
        for i in [&mut self.a, &mut self.b] { *i += 1; if *i >= 56 { *i = 1; } }
        let mut r = self.s[self.a].wrapping_sub(self.s[self.b]);
        if r == i32::MAX { r -= 1; }
        if r < 0 { r = r.wrapping_add(i32::MAX); }
        self.s[self.a] = r;
        r as f64 * (1.0 / i32::MAX as f64)
    }
    /// 0 to `n` - 1 (`Next(n)`).
    pub fn below(&mut self, n: usize) -> usize { (self.unit() * n as f64) as usize }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_numbers_of_net() {
        let first = |seed| { let mut r = super::Seeded::new(seed); [0; 5].map(|_| r.below(100)) };
        assert_eq!(first(0), [72, 81, 76, 55, 20]);
        assert_eq!(first(1), [24, 11, 46, 77, 65]);
        assert_eq!(first(i32::MIN), first(i32::MAX));
    }
}
