//! Packing a picture for the graphics card (DXT5, a quarter of the size) with its smaller versions, on any thread. The engine can do it too, but
//! only on the main thread, where one picture of a costume takes some 8 ms.
use crate::png::Pixels;

/// All sizes one after the other, as `LoadRawTextureData` takes them.
pub struct Packed { pub width: usize, pub height: usize, pub data: Vec<u8> }
pub fn sizes(w: usize, h: usize) -> impl Iterator<Item = (usize, usize)> { let mut next = Some((w, h)); std::iter::from_fn(move || { let s = next?; next = (s != (1, 1)).then(|| ((s.0 / 2).max(1), (s.1 / 2).max(1))); Some(s) }) }
pub fn bytes(w: usize, h: usize) -> usize { sizes(w, h).map(|(w, h)| w.div_ceil(4) * h.div_ceil(4) * 16).sum() }

pub fn pack(p: &Pixels) -> Packed {
    let mut data = Vec::with_capacity(bytes(p.width, p.height));
    let mut smaller: Option<Vec<u8>> = None;
    let mut last = (p.width, p.height);
    for (i, (w, h)) in sizes(p.width, p.height).enumerate() {
        if i > 0 { smaller = Some(half(smaller.as_deref().unwrap_or(&p.rgba), last, (w, h))); }
        blocks(smaller.as_deref().unwrap_or(&p.rgba), w, h, &mut data);
        last = (w, h);
    }
    Packed { width: p.width, height: p.height, data }
}
/// Four pixels become one. Its colour is that of what can be seen: a clear pixel does not darken the edge.
fn half(from: &[u8], (w, h): (usize, usize), (nw, nh): (usize, usize)) -> Vec<u8> {
    let mut to = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh { for x in 0..nw {
        let (x1, y1) = ((x * 2 + 1).min(w - 1), (y * 2 + 1).min(h - 1));
        let four = [(x * 2, y * 2), (x1, y * 2), (x * 2, y1), (x1, y1)].map(|(x, y)| { let o = (y.min(h - 1) * w + x.min(w - 1)) * 4; [from[o], from[o + 1], from[o + 2], from[o + 3]].map(u32::from) });
        let a: u32 = four.iter().map(|p| p[3]).sum();
        let c = |i: usize| if a == 0 { four.iter().map(|p| p[i]).sum::<u32>() / 4 } else { (four.iter().map(|p| p[i] * p[3]).sum::<u32>() + a / 2) / a };
        to.extend([c(0) as u8, c(1) as u8, c(2) as u8, ((a + 2) / 4) as u8]);
    } }
    to
}
fn blocks(px: &[u8], w: usize, h: usize, out: &mut Vec<u8>) {
    let mut b = [[0u8; 4]; 16];
    for by in 0..h.div_ceil(4) { for bx in 0..w.div_ceil(4) {
        for (i, p) in b.iter_mut().enumerate() {
            let (x, y) = ((bx * 4 + i % 4).min(w - 1), (by * 4 + i / 4).min(h - 1));
            p.copy_from_slice(&px[(y * w + x) * 4..][..4]);
        }
        if b.iter().all(|p| p[3] == 0) { out.extend([0; 16]); continue; }
        out.extend(alpha(&b));
        out.extend(color(&b));
    } }
}
fn alpha(b: &[[u8; 4]; 16]) -> [u8; 8] {
    let (hi, lo) = b.iter().fold((0u8, 255u8), |(h, l), p| (h.max(p[3]), l.min(p[3])));
    let mut o = [hi, lo, 0, 0, 0, 0, 0, 0];
    if hi == lo { return o; }
    let (h, l) = (hi as i32, lo as i32);
    let mut bits = 0u64;
    for (i, p) in b.iter().enumerate() {
        // 0 is the high end, 7 the low one; the format counts high, low, then the six between
        let step = ((h - p[3] as i32) * 14 + (h - l)) / (2 * (h - l));
        bits |= [0, 2, 3, 4, 5, 6, 7, 1][step.clamp(0, 7) as usize] << (3 * i);
    }
    o[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
    o
}
type V = [f32; 3];
fn dot(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn narrow(c: V) -> u16 { let q = |v: f32, n: f32| (v.clamp(0.0, 255.0) * n / 255.0 + 0.5) as u16; q(c[0], 31.0) << 11 | q(c[1], 63.0) << 5 | q(c[2], 31.0) }
fn wide(c: u16) -> [i32; 3] { let (r, g, b) = ((c >> 11) as i32, (c >> 5 & 63) as i32, (c & 31) as i32); [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2] }
/// The four colours of a block, 0 and 1 the ends.
fn table(a: u16, b: u16) -> [[i32; 3]; 4] { let (a, b) = (wide(a), wide(b)); let mix = |x: i32, y: i32| core::array::from_fn(|i| (a[i] * x + b[i] * y) / 3); [a, b, mix(2, 1), mix(1, 2)] }
fn pick(b: &[[u8; 4]; 16], ends: (u16, u16)) -> ([u8; 16], i32) {
    let t = table(ends.0, ends.1);
    let mut miss = 0;
    (b.map(|p| {
        let far = |c: &[i32; 3]| (0..3).map(|i| (c[i] - p[i] as i32).pow(2)).sum::<i32>();
        let (i, d) = t.iter().map(far).enumerate().min_by_key(|x| x.1).unwrap_or((0, 0));
        if p[3] > 0 { miss += d; }
        i as u8
    }), miss)
}
fn color(b: &[[u8; 4]; 16]) -> [u8; 8] {
    let seen = || b.iter().filter(|p| p[3] > 0).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]);
    let n = seen().count() as f32;
    let mid = seen().fold([0.0; 3], |m, c| core::array::from_fn(|i| m[i] + c[i] / n));
    // the direction in which the colours differ most
    let mut m = [0.0f32; 6];
    for c in seen() { let d: V = core::array::from_fn(|i| c[i] - mid[i]); for (o, v) in m.iter_mut().zip([d[0] * d[0], d[0] * d[1], d[0] * d[2], d[1] * d[1], d[1] * d[2], d[2] * d[2]]) { *o += v; } }
    if m[0] + m[3] + m[5] < 1.0 { let c = narrow(mid); return write((c, c), &[0; 16]); }
    let mut axis: V = [m[0].max(1.0), m[3].max(1.0), m[5].max(1.0)];
    for _ in 0..4 {
        let v = [dot([m[0], m[1], m[2]], axis), dot([m[1], m[3], m[4]], axis), dot([m[2], m[4], m[5]], axis)];
        let l = v.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        if l < 1e-6 { break; }
        axis = v.map(|x| x / l);
    }
    let l = dot(axis, axis);
    let (lo, hi) = seen().map(|c| dot([c[0] - mid[0], c[1] - mid[1], c[2] - mid[2]], axis) / l).fold((f32::MAX, f32::MIN), |(a, z), t| (a.min(t), z.max(t)));
    let at = |t: f32| -> V { core::array::from_fn(|i| mid[i] + axis[i] * t) };
    let mut ends = (narrow(at(hi)), narrow(at(lo)));
    let (mut index, miss) = pick(b, ends);
    // once more: the ends that fit best to this choice
    let (mut aa, mut ab, mut bb, mut ca, mut cb) = (0.0f32, 0.0f32, 0.0f32, [0.0f32; 3], [0.0f32; 3]);
    for (p, i) in b.iter().zip(index).filter(|x| x.0[3] > 0) {
        let k = [1.0, 0.0, 2.0 / 3.0, 1.0 / 3.0][i as usize];
        (aa, ab, bb) = (aa + k * k, ab + k * (1.0 - k), bb + (1.0 - k) * (1.0 - k));
        for j in 0..3 { ca[j] += k * p[j] as f32; cb[j] += (1.0 - k) * p[j] as f32; }
    }
    let det = aa * bb - ab * ab;
    if det.abs() > 1e-4 {
        let better = (narrow(core::array::from_fn(|j| (ca[j] * bb - cb[j] * ab) / det)), narrow(core::array::from_fn(|j| (cb[j] * aa - ca[j] * ab) / det)));
        let (other, m) = pick(b, better);
        if m < miss { (ends, index) = (better, other); }
    }
    write(ends, &index)
}
fn write(ends: (u16, u16), index: &[u8; 16]) -> [u8; 8] {
    let bits = index.iter().enumerate().fold(0u32, |b, (i, v)| b | (*v as u32) << (2 * i));
    let ((a, b), c) = ((ends.0.to_le_bytes(), ends.1.to_le_bytes()), bits.to_le_bytes());
    [a[0], a[1], b[0], b[1], c[0], c[1], c[2], c[3]]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn unpack(b: &[u8]) -> [[u8; 4]; 16] {
        let (h, l) = (b[0] as i32, b[1] as i32);
        let bits = u64::from_le_bytes([b[2], b[3], b[4], b[5], b[6], b[7], 0, 0]);
        let t = table(u16::from_le_bytes([b[8], b[9]]), u16::from_le_bytes([b[10], b[11]]));
        let c = u32::from_le_bytes([b[12], b[13], b[14], b[15]]);
        core::array::from_fn(|i| {
            let a = match bits >> (3 * i) & 7 { 0 => h, 1 => l, k => ((8 - k as i32) * h + (k as i32 - 1) * l) / 7 };
            let c = t[(c >> (2 * i) & 3) as usize];
            [c[0] as u8, c[1] as u8, c[2] as u8, a as u8]
        })
    }
    #[test]
    fn sizes_of_a_costume() {
        // what the engine itself makes of 450x562
        assert_eq!((bytes(450, 562), sizes(450, 562).count(), bytes(1, 1)), (340_832, 10, 16));
    }
    #[test]
    fn near_the_original() {
        // a slope of colours and alpha: no channel is far off
        let px: Vec<u8> = (0..16).flat_map(|i| [60 + i * 10, 20 + i * 8, 90, 255 - i * 9]).map(|v| v as u8).collect();
        let p = pack(&Pixels { width: 4, height: 4, rgba: px.clone(), crop: None });
        assert_eq!(p.data.len(), bytes(4, 4));
        for (a, b) in unpack(&p.data).iter().zip(px.chunks(4)) { for i in 0..4 { assert!((a[i] as i32 - b[i] as i32).abs() <= 28, "{a:?} {b:?}"); } }
        let flat = pack(&Pixels { width: 2, height: 2, rgba: [255, 0, 0, 255].repeat(4), crop: None });
        assert!(unpack(&flat.data).iter().all(|p| *p == [255, 0, 0, 255]));
    }
    #[test]
    fn clear_pixels_do_not_count() {
        let mut px = vec![0u8; 64];
        px[..8].copy_from_slice(&[0, 200, 0, 255, 0, 200, 0, 255]);
        let b = unpack(&pack(&Pixels { width: 4, height: 4, rgba: px.clone(), crop: None }).data);
        assert!(b[0][1] > 190 && b[0][3] == 255 && b[5][3] == 0 && b[5][1] > 190, "{b:?}");
        // the next size keeps the colour, half as strong
        let h = half(&px, (4, 4), (2, 2));
        assert_eq!((&h[..4], &h[4..8]), (&[0, 200, 0, 128][..], &[0, 0, 0, 0][..]));
    }
}
