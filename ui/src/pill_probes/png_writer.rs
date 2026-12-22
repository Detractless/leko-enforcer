//! The picture writer of `--render-probe`: turns drawn RGBA pixels into a PNG file that
//! stores the pixels as they are (no compression, no package), through a part file.

/// Turns the drawn bytes (color already scaled by alpha) into plain RGBA, as a PNG holds it.
pub fn straight_alpha(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a == 0 || a == 255 { continue; }
        for c in &mut px[..3] { *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8; }
    }
}

fn crc32(parts: &[&[u8]]) -> u32 {
    let mut c = !0u32;
    for b in parts.iter().flat_map(|p| p.iter()) {
        c ^= *b as u32;
        for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for piece in data.chunks(5552) {
        for &x in piece { a += x as u32; b += a; }
        (a, b) = (a % 65521, b % 65521);
    }
    (b << 16) | a
}

/// A PNG file for `width` x `height` RGBA pixels, row 0 on top. The pixels are stored as
/// they are, not packed, so no package is needed and the file holds exactly these bytes.
pub fn encode(rgba: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || width > 1 << 20 || height > 1 << 20 || rgba.len() != width * height * 4 {
        return Err(format!("{} bytes are not a {width} x {height} picture", rgba.len()));
    }
    // Every row starts with a 0, which says the row is stored plain.
    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for row in rgba.chunks_exact(width * 4) { raw.push(0); raw.extend_from_slice(row); }
    let mut packed = vec![0x78, 0x01];
    let mut pieces = raw.chunks(65535).peekable();
    while let Some(piece) = pieces.next() {
        packed.push(pieces.peek().is_none() as u8);
        packed.extend_from_slice(&(piece.len() as u16).to_le_bytes());
        packed.extend_from_slice(&(!(piece.len() as u16)).to_le_bytes());
        packed.extend_from_slice(piece);
    }
    packed.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut head = [(width as u32).to_be_bytes(), (height as u32).to_be_bytes()].concat();
    head.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    for (kind, body) in [(b"IHDR", &head[..]), (b"IDAT", &packed[..]), (b"IEND", &[][..])] {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out.extend_from_slice(&crc32(&[kind, body]).to_be_bytes());
    }
    Ok(out)
}

/// Writes the picture beside its final name first, so a half-written file is never left there.
pub fn write_png(path: &std::path::Path, rgba: &[u8], width: usize, height: usize) -> Result<(), String> {
    let bytes = encode(rgba, width, height)?;
    let part = path.with_extension("png.part");
    let done = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, path));
    if done.is_err() && part.is_file() { let _ = std::fs::remove_file(&part); }
    done.map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::pill_layers::{cg, rect};
    use crate::pill_probes::render_check::draw;
    use objc2::rc::autoreleasepool;
    use objc2_core_foundation::CGPoint;
    use objc2_quartz_core::CALayer;

    /// Reads a PNG made of plain stored pieces back by hand: (width, height, RGBA bytes).
    fn decode(png: &[u8]) -> (usize, usize, Vec<u8>) {
        assert_eq!(png[..8], [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        let word = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
        let (mut at, mut size, mut packed, mut kinds) = (8, (0, 0), Vec::new(), Vec::new());
        while at < png.len() {
            let len = word(at) as usize;
            let (kind, body) = (&png[at + 4..at + 8], &png[at + 8..at + 8 + len]);
            assert_eq!(word(at + 8 + len), crc32(&[kind, body]), "a chunk's check sum is wrong");
            if kind == b"IHDR" { size = (word(at + 8) as usize, word(at + 12) as usize); assert_eq!(body[8..], [8, 6, 0, 0, 0], "8 bit RGBA"); }
            if kind == b"IDAT" { packed.extend_from_slice(body); }
            kinds.push(String::from_utf8_lossy(kind).to_string());
            at += 12 + len;
        }
        assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
        let (mut raw, mut i) = (Vec::new(), 2);
        loop {
            let n = u16::from_le_bytes([packed[i + 1], packed[i + 2]]);
            assert_eq!(!n, u16::from_le_bytes([packed[i + 3], packed[i + 4]]));
            raw.extend_from_slice(&packed[i + 5..i + 5 + n as usize]);
            let last = packed[i] == 1;
            i += 5 + n as usize;
            if last { break; }
        }
        assert_eq!(packed[i..], adler32(&raw).to_be_bytes());
        let rows = raw.chunks_exact(size.0 * 4 + 1);
        (size.0, size.1, rows.flat_map(|row| { assert_eq!(row[0], 0); row[1..].to_vec() }).collect())
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("leko-png-writer-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_written_png_has_the_drawn_size_and_holds_the_same_pixels() {
        // The two check sums against their published values.
        assert_eq!((crc32(&[b"IEND"]), adler32(b"Wikipedia")), (0xAE42_6082, 0x11E6_0398));
        // A small odd-sized picture with every kind of byte.
        let tiny: Vec<u8> = (0..7 * 5 * 4).map(|i| (i * 37 % 256) as u8).collect();
        assert_eq!(decode(&encode(&tiny, 7, 5).unwrap()), (7, 5, tiny.clone()));
        for (w, h) in [(0, 5), (7, 0), (6, 5), (7, 6)] { assert!(encode(&tiny, w, h).is_err(), "{w} x {h} is not this picture"); }
        let mut half = [128, 64, 0, 128, 9, 9, 9, 255, 0, 0, 0, 0];
        straight_alpha(&mut half);
        assert_eq!(half, [255, 128, 0, 128, 9, 9, 9, 255, 0, 0, 0, 0]);
        // A real drawing, 340 x 100 pt: a solid gray box and a see-through one on a clear ground.
        let (mut buf, pw, ph) = autoreleasepool(|_| {
            let root = CALayer::new();
            root.setBounds(rect(0.0, 0.0, 340.0, 100.0));
            root.setPosition(CGPoint::new(170.0, 50.0));
            for (x, alpha) in [(12.0, 1.0), (180.0, 0.5)] {
                let part = CALayer::new();
                part.setFrame(rect(x, 20.0, 140.0, 60.0));
                part.setBackgroundColor(Some(&cg(crate::native::palette::Gray { level: 0.6, alpha })));
                root.addSublayer(&part);
            }
            draw(&root, 340.0, 100.0).expect("a bitmap")
        });
        assert_eq!((pw, ph, buf.len()), (680, 200, 680 * 200 * 4), "twice the point size");
        straight_alpha(&mut buf);
        assert!(buf.chunks_exact(4).any(|px| px[3] == 255) && buf.chunks_exact(4).any(|px| px[3] == 0) && buf.chunks_exact(4).any(|px| px[3] > 0 && px[3] < 255));
        let file = std::env::temp_dir().join(format!("leko-render-probe-{}.png", std::process::id()));
        write_png(&file, &buf, pw, ph).unwrap();
        let (w, h, pixels) = decode(&std::fs::read(&file).unwrap());
        assert_eq!((w, h), (680, 200));
        assert!(pixels == buf, "the file holds other pixels than the ones drawn");
        assert!(!file.with_extension("png.part").exists(), "no half-written file is left");
        // macOS reads the file as a picture of that size.
        let seen = std::process::Command::new("/usr/bin/sips").args(["-g", "pixelWidth", "-g", "pixelHeight"]).arg(&file).output().unwrap();
        let seen = String::from_utf8_lossy(&seen.stdout).to_string();
        assert!(seen.contains("pixelWidth: 680") && seen.contains("pixelHeight: 200"), "{seen}");
        std::fs::remove_file(&file).unwrap();
        assert!(write_png(std::path::Path::new("/no-such-folder-here/x.png"), &buf, pw, ph).is_err());
    }

    #[test]
    fn a_picture_is_written_to_a_part_file_first_and_then_renamed() {
        let dir = scratch("part");
        let (file, part) = (dir.join("a.png"), dir.join("a.png.part"));
        let (old, new) = (vec![1u8; 2 * 2 * 4], vec![2u8; 3 * 2 * 4]);
        write_png(&file, &old, 2, 2).unwrap();
        let before = std::fs::read(&file).unwrap();
        // Something that is not a file sits at the part name, so the write must fail there,
        // which shows the part name is used first and the older picture stays whole.
        std::fs::create_dir(&part).unwrap();
        assert!(write_png(&file, &new, 3, 2).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), before, "the older picture stays whole");
        std::fs::remove_dir(&part).unwrap();
        // A good write replaces it by rename and leaves no part file.
        write_png(&file, &new, 3, 2).unwrap();
        assert_eq!(decode(&std::fs::read(&file).unwrap()), (3, 2, new));
        assert!(!part.exists(), "no part file is left after a good write");
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["a.png"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_path_or_a_picture_that_cannot_be_written_gives_an_error_and_writes_nothing() {
        let dir = scratch("bad");
        let ok = vec![7u8; 2 * 2 * 4];
        let missing = dir.join("no-such-folder").join("x.png");
        assert!(write_png(&missing, &ok, 2, 2).is_err());
        assert!(!missing.exists() && !dir.join("no-such-folder").exists());
        let cases: [(&str, &[u8], usize, usize); 4] = [("w0", &ok, 0, 2), ("h0", &ok, 2, 0), ("short", &ok[..15], 2, 2), ("long", &ok, 2, 3)];
        for (name, pixels, w, h) in cases {
            let file = dir.join(format!("{name}.png"));
            let err = write_png(&file, pixels, w, h).expect_err(name);
            assert!(!err.is_empty());
            assert!(!file.exists() && !file.with_extension("png.part").exists(), "{name} left a file");
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "nothing was written");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
