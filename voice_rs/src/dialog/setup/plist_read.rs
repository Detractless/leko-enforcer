//! Reads one string value, such as `CFBundleIdentifier`, from an app's `Info.plist`. Both the XML
//! form and the binary `bplist00` form are read with no extra library. Anything malformed gives
//! None, so the app is skipped and never guessed.

use std::path::Path;

/// The string stored under `key` in the plist at `path`.
pub fn plist_string(path: &Path, key: &str) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.starts_with(b"bplist00") {
        return binary_string(&bytes, key);
    }
    xml_string(&String::from_utf8_lossy(&bytes), key)
}

fn xml_string(text: &str, key: &str) -> Option<String> {
    let at = text.find(&format!("<key>{key}</key>"))?;
    let rest = &text[at..];
    let open = rest.find("<string>")? + "<string>".len();
    let close = rest[open..].find("</string>")? + open;
    let next_key = rest["<key>".len()..].find("<key>").map(|k| k + "<key>".len());
    if next_key.is_some_and(|k| k < open) {
        return None;
    }
    let value = rest[open..close].trim();
    (!value.is_empty()).then(|| value.replace("&amp;", "&"))
}

/// The parts of a binary plist needed to walk it.
struct Binary<'a> {
    bytes: &'a [u8],
    offset_size: usize,
    ref_size: usize,
    offsets_at: usize,
    count: usize,
}

fn be(bytes: &[u8]) -> usize {
    bytes.iter().fold(0usize, |acc, b| acc.wrapping_shl(8) | *b as usize)
}

impl Binary<'_> {
    fn object_at(&self, index: usize) -> Option<usize> {
        if index >= self.count {
            return None;
        }
        let start = self.offsets_at + index * self.offset_size;
        Some(be(self.bytes.get(start..start + self.offset_size)?))
    }

    /// The length of the object at `at` and where its body starts.
    fn length(&self, at: usize) -> Option<(usize, usize)> {
        let marker = *self.bytes.get(at)?;
        if marker & 0x0F != 0x0F {
            return Some(((marker & 0x0F) as usize, at + 1));
        }
        let int_marker = *self.bytes.get(at + 1)?;
        if int_marker >> 4 != 0x1 {
            return None;
        }
        let size = 1usize << (int_marker & 0x0F);
        Some((be(self.bytes.get(at + 2..at + 2 + size)?), at + 2 + size))
    }

    fn string(&self, index: usize) -> Option<String> {
        let at = self.object_at(index)?;
        let kind = *self.bytes.get(at)? >> 4;
        let (len, body) = self.length(at)?;
        match kind {
            0x5 => Some(String::from_utf8_lossy(self.bytes.get(body..body + len)?).into_owned()),
            0x6 => {
                let raw = self.bytes.get(body..body + len * 2)?;
                let units: Vec<u16> = raw.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                String::from_utf16(&units).ok()
            }
            _ => None,
        }
    }

    fn reference(&self, at: usize) -> Option<usize> {
        Some(be(self.bytes.get(at..at + self.ref_size)?))
    }
}

fn binary_string(bytes: &[u8], key: &str) -> Option<String> {
    let trailer = bytes.get(bytes.len().checked_sub(32)?..)?;
    let plist = Binary {
        bytes,
        offset_size: trailer[6] as usize,
        ref_size: trailer[7] as usize,
        count: be(&trailer[8..16]),
        offsets_at: be(&trailer[24..32]),
    };
    if plist.offset_size == 0 || plist.ref_size == 0 {
        return None;
    }
    let top = plist.object_at(be(&trailer[16..24]))?;
    if *bytes.get(top)? >> 4 != 0xD {
        return None;
    }
    let (entries, body) = plist.length(top)?;
    for n in 0..entries {
        let key_ref = plist.reference(body + n * plist.ref_size)?;
        if plist.string(key_ref).as_deref() == Some(key) {
            let value_ref = plist.reference(body + (entries + n) * plist.ref_size)?;
            return plist.string(value_ref);
        }
    }
    None
}
