//! A jpg as dots, away from the main thread: the engine can only unpack one on it, and that takes several milliseconds for every picture of a film.
//! The plain kind only (baseline, one or three colours); everything else is left to the engine.

pub struct Picture { pub w: usize, pub h: usize, /** RGBA, the lowest row first, as a texture wants it */ pub dots: Vec<u8> }

struct Table { quick: [(u8, u8); 512], first: [i32; 17], last: [i32; 17], start: [usize; 17], values: Vec<u8> }
impl Table {
    fn new(counts: &[u8], values: &[u8]) -> Table {
        let mut t = Table { quick: [(0, 0); 512], first: [0; 17], last: [-1; 17], start: [0; 17], values: values.to_vec() };
        let (mut code, mut at) = (0i32, 0usize);
        for len in 1..=16 {
            let n = counts[len - 1] as usize;
            (t.first[len], t.start[len], t.last[len]) = (code, at, code + n as i32 - 1);
            for i in 0..n {
                if len <= 9 { let from = (code as usize + i) << (9 - len); for q in t.quick.iter_mut().skip(from).take(1 << (9 - len)) { *q = (len as u8, values[at + i]); } }
            }
            code = (code + n as i32) << 1;
            at += n;
        }
        t
    }
}
struct Bits<'a> { d: &'a [u8], at: usize, have: u32, n: u32 }
impl Bits<'_> {
    #[inline]
    fn fill(&mut self) {
        while self.n <= 24 {
            let b = match self.d.get(self.at) {
                Some(0xFF) => if self.d.get(self.at + 1) == Some(&0) { self.at += 2; 0xFF } else { 0 }, // a mark: only zeros from here
                Some(b) => { self.at += 1; *b }
                None => 0,
            };
            self.have |= (b as u32) << (24 - self.n);
            self.n += 8;
        }
    }
    #[inline]
    fn drop(&mut self, n: u32) { self.have <<= n; self.n -= n; }
    #[inline]
    fn symbol(&mut self, t: &Table) -> Option<u8> {
        self.fill();
        let (len, v) = t.quick[(self.have >> 23) as usize];
        if len > 0 { self.drop(len as u32); return Some(v); }
        for len in 10..=16 {
            let code = (self.have >> (32 - len)) as i32;
            if code <= t.last[len] { self.drop(len as u32); return t.values.get(t.start[len] + (code - t.first[len]) as usize).copied(); }
        }
        None
    }
    /// A signed number of so many bits.
    #[inline]
    fn number(&mut self, n: u32) -> i32 {
        if n == 0 { return 0; }
        self.fill();
        let v = (self.have >> (32 - n)) as i32;
        self.drop(n);
        if v < 1 << (n - 1) { v - (1 << n) + 1 } else { v }
    }
}
const ZIGZAG: [u8; 64] = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63];

const fn fix(x: f64) -> i32 { (x * 4096.0 + if x < 0.0 { -0.5 } else { 0.5 }) as i32 }
#[inline(always)]
fn wave(s: [i32; 8], round: i32) -> ([i32; 4], [i32; 4]) {
    let p1 = (s[2] + s[6]) * const { fix(0.5411961) };
    let (t2, t3) = (p1 + s[6] * const { fix(-1.847759065) }, p1 + s[2] * const { fix(0.765366865) });
    let (t0, t1) = ((s[0] + s[4]) << 12, (s[0] - s[4]) << 12);
    let even = [t0 + t3 + round, t1 + t2 + round, t1 - t2 + round, t0 - t3 + round];
    let (a, b, c, d) = (s[7], s[5], s[3], s[1]);
    let p5 = (a + c + b + d) * const { fix(1.175875602) };
    let (p1, p2) = (p5 + (a + d) * const { fix(-0.899976223) }, p5 + (b + c) * const { fix(-2.562915447) });
    let (p3, p4) = ((a + c) * const { fix(-1.961570560) }, (b + d) * const { fix(-0.390180644) });
    (even, [d * const { fix(1.501321110) } + p1 + p4, c * const { fix(3.072711026) } + p2 + p3, b * const { fix(2.053119869) } + p2 + p4, a * const { fix(0.298631336) } + p1 + p3])
}
/// After the columns; a broken picture must not run over in the rows.
#[inline(always)]
fn keep(v: i32) -> i32 { (v >> 10).clamp(-32767, 32767) }
fn block(d: &mut [i32; 64], out: &mut [u8], stride: usize) {
    if d[1..].iter().all(|v| *v == 0) {
        let v = (((d[0] + 4) >> 3) + 128).clamp(0, 255) as u8;
        for row in out.chunks_mut(stride).take(8) { row[..8].fill(v); }
        return;
    }
    for x in 0..8 {
        let (e, o) = wave(core::array::from_fn(|y| d[y * 8 + x]), 512);
        for i in 0..4 { d[i * 8 + x] = keep(e[i] + o[i]); d[(7 - i) * 8 + x] = keep(e[i] - o[i]); }
    }
    for (y, row) in out.chunks_mut(stride).take(8).enumerate() {
        let (e, o) = wave(core::array::from_fn(|x| d[y * 8 + x]), 65536 + (128 << 17));
        for i in 0..4 { row[i] = ((e[i] + o[i]) >> 17).clamp(0, 255) as u8; row[7 - i] = ((e[i] - o[i]) >> 17).clamp(0, 255) as u8; }
    }
}
#[derive(Default)]
struct Part { id: u8, across: usize, down: usize, scale: usize, dc: usize, ac: usize, last: i32, w: usize, rows: Vec<u8> }

/// None: not of the plain kind, or broken. `into` is written again when it is large enough.
pub fn read(d: &[u8], into: Vec<u8>) -> Option<Picture> {
    let two = |at: usize| Some((*d.get(at)? as usize) << 8 | *d.get(at + 1)? as usize);
    if two(0)? != 0xFFD8 { return None; }
    let (mut scales, mut tables) = ([[1i32; 64]; 4], [const { None::<Table> }; 8]);
    let (mut at, mut w, mut h, mut every, mut parts) = (2, 0, 0, 0, Vec::<Part>::new());
    loop {
        while *d.get(at)? != 0xFF { at += 1; }
        while *d.get(at)? == 0xFF { at += 1; }
        let mark = d[at];
        let len = two(at + 1)?;
        let s = d.get(at + 3..at + 1 + len)?;
        at += 1 + len;
        match mark {
            0xDB => { let mut s = s; while s.len() >= 65 { if s[0] >> 4 != 0 { return None; } for i in 0..64 { scales[s[0] as usize & 3][ZIGZAG[i] as usize] = s[1 + i] as i32; } s = &s[65..]; } }
            0xC4 => { let mut s = s; while s.len() >= 17 { let n = s[1..17].iter().map(|c| *c as usize).sum::<usize>(); let v = s.get(17..17 + n)?; if n > 256 { return None; } tables[(s[0] as usize & 3) + (s[0] as usize >> 4 & 1) * 4] = Some(Table::new(&s[1..17], v)); s = &s[17 + n..]; } }
            0xC0 | 0xC1 => {
                if *s.first()? != 8 || s.len() < 6 { return None; }
                (h, w) = ((s[1] as usize) << 8 | s[2] as usize, (s[3] as usize) << 8 | s[4] as usize);
                let n = s[5] as usize;
                if w == 0 || h == 0 || w * h > 1 << 24 || (n != 1 && n != 3) || s.len() < 6 + n * 3 { return None; }
                parts = s[6..].chunks_exact(3).take(n).map(|c| Part { id: c[0], across: c[1] as usize >> 4, down: c[1] as usize & 15, scale: c[2] as usize & 3, ..Default::default() }).collect();
                if parts.iter().any(|p| !(1..=2).contains(&p.across) || !(1..=2).contains(&p.down)) { return None; }
                if n == 1 { (parts[0].across, parts[0].down) = (1, 1); }
            }
            0xC2..=0xCF => return None,
            0xDD => every = (*s.first()? as usize) << 8 | *s.get(1)? as usize,
            0xDA => {
                if parts.is_empty() || *s.first()? as usize != parts.len() { return None; }
                for (p, c) in parts.iter_mut().zip(s[1..].chunks_exact(2)) { if p.id != c[0] { return None; } (p.dc, p.ac) = (c[1] as usize >> 4 & 3, 4 + (c[1] as usize & 3)); }
                break;
            }
            _ => {}
        }
    }
    let (hm, vm) = (parts.iter().map(|p| p.across).max()?, parts.iter().map(|p| p.down).max()?);
    let (mw, mh) = (w.div_ceil(8 * hm), h.div_ceil(8 * vm));
    for p in &mut parts { p.w = mw * p.across * 8; p.rows = vec![0; p.w * mh * p.down * 8]; }
    let mut b = Bits { d, at, have: 0, n: 0 };
    for m in 0..mw * mh {
        if every > 0 && m > 0 && m % every == 0 {
            // back to a whole byte and over the mark
            while b.at + 1 < d.len() && !(d[b.at] == 0xFF && (0xD0..=0xD7).contains(&d[b.at + 1])) { b.at += 1; }
            b = Bits { d, at: b.at + 2, have: 0, n: 0 };
            for p in &mut parts { p.last = 0; }
        }
        for p in &mut parts {
            let (dc, ac, scale) = (tables[p.dc].as_ref()?, tables[p.ac].as_ref()?, &scales[p.scale]);
            for y in 0..p.down {
                for x in 0..p.across {
                    let mut c = [0i32; 64];
                    let n = b.symbol(dc)?;
                    if n > 11 { return None; }
                    p.last = p.last.saturating_add(b.number(n as u32)).clamp(-4095, 4095);
                    c[0] = (p.last * scale[0]).clamp(-4095, 4095);
                    let mut k = 1;
                    while k < 64 {
                        let s = b.symbol(ac)?;
                        let (skip, n) = (s as usize >> 4, s as u32 & 15);
                        if n == 0 { if skip < 15 { break; } k += 16; continue; }
                        k += skip;
                        let z = *ZIGZAG.get(k)? as usize;
                        c[z] = (b.number(n) * scale[z]).clamp(-4095, 4095);
                        k += 1;
                    }
                    let from = (m / mw * p.down + y) * 8 * p.w + (m % mw * p.across + x) * 8;
                    block(&mut c, &mut p.rows[from..], p.w);
                }
            }
        }
    }
    let mut dots = into;
    dots.resize(w * h * 4, 255);
    let mut colour = [vec![0u8; w + 2], vec![0u8; w + 2]];
    for y in 0..h {
        let light = &parts[0].rows[y * parts[0].w..][..w];
        let line = &mut dots[(h - 1 - y) * w * 4..][..w * 4];
        if parts.len() == 1 { for (o, l) in line.chunks_exact_mut(4).zip(light) { o.copy_from_slice(&[*l, *l, *l, 255]); } continue; }
        for (p, row) in parts[1..].iter().zip(&mut colour) { wide(p, y, h, w, hm / p.across, vm / p.down, row); }
        for (x, o) in line.chunks_exact_mut(4).enumerate() {
            let (l, cb, cr) = (((light[x] as i32) << 16) + (1 << 15), colour[0][x] as i32 - 128, colour[1][x] as i32 - 128);
            let c = |v: i32| (v >> 16).clamp(0, 255) as u8;
            o.copy_from_slice(&[c(l + 91881 * cr), c(l - 22554 * cb - 46802 * cr), c(l + 116130 * cb), 255]);
        }
    }
    Some(Picture { w, h, dots })
}
/// One row of a colour in the full width: halves are mixed with their neighbours, three parts of the nearer one.
fn wide(p: &Part, y: usize, h: usize, w: usize, across: usize, down: usize, out: &mut [u8]) {
    let (cw, ch) = (w.div_ceil(across), h.div_ceil(down));
    let near = y / down;
    let far = if down == 1 { near } else if y % 2 == 0 { near.saturating_sub(1) } else { (near + 1).min(ch - 1) };
    let (a, b) = (&p.rows[near * p.w..][..cw], &p.rows[far * p.w..][..cw]);
    if across == 1 { for x in 0..w { out[x] = ((a[x] as u32 * 3 + b[x] as u32 + 2) >> 2) as u8; } return; }
    let v = |x: usize| a[x] as u32 * 3 + b[x] as u32;
    let mut left = v(0);
    let mut here = left;
    for x in 0..cw {
        let right = if x + 1 < cw { v(x + 1) } else { here };
        out[x * 2] = ((here * 3 + left + 8) >> 4) as u8;
        out[x * 2 + 1] = ((here * 3 + right + 7) >> 4) as u8;
        (left, here) = (here, right);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The same picture unpacked by another program, its top row first.
    fn compare(jpg: &[u8], w: usize, h: usize, rgb: &[u8]) {
        let p = read(jpg, Vec::new()).unwrap();
        assert_eq!((p.w, p.h, p.dots.len()), (w, h, w * h * 4));
        let mut worst = 0;
        for y in 0..h { for x in 0..w { for c in 0..3 { worst = worst.max((p.dots[((h - 1 - y) * w + x) * 4 + c] as i32 - rgb[(y * w + x) * 3 + c] as i32).abs()); } } }
        assert!(worst <= 4, "off by {worst}");
    }
    #[test]
    fn small_ones() {
        compare(include_bytes!("../test/halves.jpg"), 37, 27, include_bytes!("../test/halves.rgb"));
        compare(include_bytes!("../test/full.jpg"), 37, 27, include_bytes!("../test/full.rgb"));
        compare(include_bytes!("../test/restart.jpg"), 37, 27, include_bytes!("../test/restart.rgb"));
        compare(include_bytes!("../test/grey.jpg"), 37, 27, include_bytes!("../test/grey.rgb"));
    }
    #[test]
    fn others_are_left_alone() {
        assert!(read(include_bytes!("../test/progressive.jpg"), Vec::new()).is_none());
        let d = include_bytes!("../test/halves.jpg");
        for n in [0, 1, 2, 20, 200] { assert!(read(&d[..n], Vec::new()).is_none()); }
        // cut off in the middle of the picture: grey from there, no crash
        let _ = read(&d[..d.len() * 2 / 3], Vec::new());
        for i in (2..d.len()).step_by(3) { let mut b = d.to_vec(); b[i] ^= 0x5A; let _ = read(&b, Vec::new()); }
    }
}
