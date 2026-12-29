//! Reading a png on another thread: every kind the drawing tools write that is not interlaced, up to 8 bits per channel. The pictures of a kill
//! scene are cut to what is drawn and carry their place on the stage in a text "hkcrop".
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

/// Of the whole stage: width, height, and where the upper left corner of the picture lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop { pub stage_w: i32, pub stage_h: i32, pub x: i32, pub y: i32 }
/// RGBA, the lowest row first, as the engine wants it.
#[derive(Debug, PartialEq)]
pub struct Pixels { pub width: usize, pub height: usize, pub rgba: Vec<u8>, pub crop: Option<Crop> }

fn crop(text: &[u8]) -> Option<Crop> {
    let t = std::str::from_utf8(text.strip_prefix(b"hkcrop\0")?).ok()?;
    let v: Vec<i32> = t.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?;
    let [stage_w, stage_h, x, y] = v[..] else { return None };
    (stage_w > 0 && stage_h > 0).then_some(Crop { stage_w, stage_h, x, y })
}
pub fn decode(d: &[u8]) -> Result<Pixels, String> {
    let bad = || "damaged png".to_string();
    let n = |at: usize| d.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(bad);
    if !d.starts_with(b"\x89PNG\r\n\x1a\n") || d.len() < 33 { return Err("no png".into()); }
    let (width, height, depth, kind) = (n(16)?, n(20)?, d[24] as usize, d[25]);
    let channels = match (kind, depth) { (0 | 3, 1 | 2 | 4 | 8) => 1, (2, 8) => 3, (4, 8) => 2, (6, 8) => 4, _ => return Err("this kind of png is not supported".into()) };
    if d[28] != 0 { return Err("interlaced png".into()); }
    if width == 0 || height == 0 || width > 16384 || height > 16384 || width * height > 1 << 26 { return Err("bad size of the png".into()); }
    let (mut packed, mut colors, mut alphas, mut place, mut at) = (Vec::with_capacity(d.len()), &d[..0], &d[..0], None, 8);
    while at + 12 <= d.len() {
        let body = d.get(at + 8..at + 8 + n(at)?).ok_or_else(bad)?;
        match &d[at + 4..at + 8] {
            b"IDAT" => packed.extend_from_slice(body),
            b"PLTE" => colors = body,
            b"tRNS" => alphas = body,
            b"tEXt" if place.is_none() && packed.is_empty() => place = crop(body),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + body.len();
    }
    let (line, step) = ((width * channels * depth).div_ceil(8), (channels * depth / 8).max(1));
    let mut raw = decompress_to_vec_zlib_with_limit(&packed, (line + 1) * height).map_err(|e| e.to_string())?;
    drop(packed);
    if raw.len() != (line + 1) * height { return Err(bad()); }
    // the one colour that is not there, of pictures without an alpha channel
    let hole = |i: usize| alphas.get(i * 2..i * 2 + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as usize);
    let (gray_hole, rgb_hole) = (hole(0).filter(|_| kind == 0), if kind == 2 { hole(0).zip(hole(1)).zip(hole(2)).map(|((r, g), b)| [r as u8, g as u8, b as u8]) } else { None });
    let few = |i: usize| -> [u8; 4] { match kind {
        0 => { let g = (i * 255 / ((1 << depth) - 1)) as u8; [g, g, g, if gray_hole == Some(i) { 0 } else { 255 }] }
        _ => { let c = colors.get(i * 3..i * 3 + 3).unwrap_or(&[0; 3]); [c[0], c[1], c[2], alphas.get(i).copied().unwrap_or(255)] }
    } };
    if kind == 3 && colors.is_empty() { return Err(bad()); }
    let table: Vec<[u8; 4]> = if channels == 1 { (0..1 << depth).map(few).collect() } else { Vec::new() };
    let mut rgba = vec![0; width * height * 4];
    for y in 0..height {
        let (above, rest) = raw.split_at_mut(y * (line + 1));
        let (filter, row) = (rest[0], &mut rest[1..=line]);
        if filter > 4 { return Err(bad()); }
        let above = if y > 0 { &above[(y - 1) * (line + 1) + 1..] } else { &[] };
        undo(filter, row, above, step);
        let to = rgba[(height - 1 - y) * width * 4..][..width * 4].chunks_exact_mut(4);
        match channels {
            4 => for (f, t) in row.chunks_exact(4).zip(to) { t.copy_from_slice(f); },
            3 => for (f, t) in row.chunks_exact(3).zip(to) { t.copy_from_slice(&[f[0], f[1], f[2], if rgb_hole.is_some_and(|h| h == f) { 0 } else { 255 }]); },
            2 => for (f, t) in row.chunks_exact(2).zip(to) { t.copy_from_slice(&[f[0], f[0], f[0], f[1]]); },
            _ if depth == 8 => for (f, t) in row.iter().zip(to) { t.copy_from_slice(&table[*f as usize]); },
            _ => for (x, t) in to.enumerate() { let bit = x * depth; t.copy_from_slice(&table[(row[bit >> 3] >> (8 - depth - (bit & 7))) as usize & ((1 << depth) - 1)]); },
        }
    }
    Ok(Pixels { width, height, rgba, crop: place })
}
/// Every row is stored as the difference to its neighbours. `above` is empty for the first one.
fn undo(filter: u8, row: &mut [u8], above: &[u8], step: usize) {
    match (filter, above.is_empty()) {
        (0, _) | (2, true) => {}
        (2, _) => for (r, a) in row.iter_mut().zip(above) { *r = r.wrapping_add(*a); },
        (1, _) | (4, true) => for i in step..row.len() { row[i] = row[i].wrapping_add(row[i - step]); },
        (3, true) => for i in step..row.len() { row[i] = row[i].wrapping_add(row[i - step] / 2); },
        (3, _) => for i in 0..row.len() { let left = if i >= step { row[i - step] as u32 } else { 0 }; row[i] = row[i].wrapping_add(((left + above[i] as u32) / 2) as u8); },
        _ => for i in 0..row.len() {
            let up = above[i] as i32;
            let (left, corner) = if i >= step { (row[i - step] as i32, above[i - step] as i32) } else { (0, 0) };
            let (a, b, c) = ((up - corner).abs(), (left - corner).abs(), (left + up - 2 * corner).abs());
            row[i] = row[i].wrapping_add(if a <= b && a <= c { left } else if b <= c { up } else { corner } as u8);
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn png(kind: u8, depth: u8, width: u32, height: u32, rows: &[u8], more: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut d = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |name: &[u8; 4], body: &[u8]| { d.extend((body.len() as u32).to_be_bytes()); d.extend(name); d.extend(body); d.extend([0; 4]); };
        let mut head = [width.to_be_bytes(), height.to_be_bytes()].concat();
        head.extend([depth, kind, 0, 0, 0]);
        chunk(b"IHDR", &head);
        for (n, b) in more { chunk(n, b); }
        chunk(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(rows, 6));
        chunk(b"IEND", &[]);
        d
    }
    #[test]
    fn filters() {
        // every filter once, 2 pixels wide; worked out by hand from the specification
        let rows = [0, 10, 20, 30, 40, 50, 60, 70, 80, /* left */ 1, 1, 2, 3, 4, 1, 1, 1, 1, /* up */ 2, 1, 1, 1, 1, 1, 1, 1, 1,
            /* average */ 3, 0, 0, 0, 0, 0, 0, 0, 0, /* paeth */ 4, 5, 5, 5, 5, 5, 5, 5, 5];
        let i = decode(&png(6, 8, 2, 5, &rows, &[])).unwrap();
        let row = |y: usize| &i.rgba[(4 - y) * 8..(5 - y) * 8];
        assert_eq!(row(0), [10, 20, 30, 40, 50, 60, 70, 80]);
        assert_eq!(row(1), [1, 2, 3, 4, 2, 3, 4, 5]);
        assert_eq!(row(2), [2, 3, 4, 5, 3, 4, 5, 6]);
        assert_eq!(row(3), [1, 1, 2, 2, 2, 2, 3, 4]);
        assert_eq!(row(4), [6, 6, 7, 7, 11, 11, 12, 12]);
        // the first row has nothing above it
        for (f, want) in [(1, [1, 1, 1, 1, 2, 2, 2, 2]), (2, [1; 8]), (3, [1; 8]), (4, [1, 1, 1, 1, 2, 2, 2, 2])] {
            assert_eq!(decode(&png(6, 8, 2, 1, &[f, 1, 1, 1, 1, 1, 1, 1, 1], &[])).unwrap().rgba, want, "filter {f}");
        }
        assert_eq!(decode(&png(6, 8, 2, 1, &[3, 4, 4, 4, 4, 1, 1, 1, 1], &[])).unwrap().rgba, [4, 4, 4, 4, 3, 3, 3, 3]);
    }
    #[test]
    fn kinds() {
        let read = |d: Vec<u8>| decode(&d).unwrap().rgba;
        assert_eq!(read(png(2, 8, 1, 1, &[0, 1, 2, 3], &[])), [1, 2, 3, 255]);
        assert_eq!(read(png(2, 8, 2, 1, &[0, 1, 2, 3, 1, 2, 4], &[(b"tRNS", &[0, 1, 0, 2, 0, 3])])), [1, 2, 3, 0, 1, 2, 4, 255]);
        assert_eq!(read(png(4, 8, 1, 1, &[0, 9, 8], &[])), [9, 9, 9, 8]);
        assert_eq!(read(png(0, 8, 2, 1, &[0, 9, 7], &[(b"tRNS", &[0, 7])])), [9, 9, 9, 255, 7, 7, 7, 0]);
        assert_eq!(read(png(3, 8, 2, 1, &[0, 1, 0], &[(b"PLTE", &[1, 2, 3, 4, 5, 6]), (b"tRNS", &[7])])), [4, 5, 6, 255, 1, 2, 3, 7]);
        // two pictures of one bit, four of two bits
        assert_eq!(read(png(3, 1, 2, 1, &[0, 0b0100_0000], &[(b"PLTE", &[1, 2, 3, 4, 5, 6]), (b"tRNS", &[0])])), [1, 2, 3, 0, 4, 5, 6, 255]);
        assert_eq!(read(png(0, 2, 5, 1, &[0, 0b0001_1011, 0b1000_0000], &[])).chunks(4).map(|p| p[0]).collect::<Vec<_>>(), [0, 85, 170, 255, 170]);
        assert!(decode(&png(6, 8, 1, 2, &[0, 1, 2, 3, 4], &[])).is_err() && decode(b"GIF89a").is_err() && decode(&png(3, 8, 1, 1, &[0, 0], &[])).is_err());
    }
    #[test]
    fn cut_out() {
        let d = png(0, 8, 1, 1, &[0, 0], &[(b"tEXt", b"Software\0x"), (b"tEXt", b"hkcrop\x001280,800,12,-3")]);
        assert_eq!(decode(&d).unwrap().crop, Some(Crop { stage_w: 1280, stage_h: 800, x: 12, y: -3 }));
        assert_eq!((crop(b"hkcrop\x001,2,3"), crop(b"hkcrop\x000,2,3,4"), crop(b"other")), (None, None, None));
    }
}
