use crate::Error;

pub const MAGIC: &[u8; 4] = b"ALK\0";
pub const VERSION: u32 = 1;
pub const NONE: u32 = u32::MAX;
// every size, offset and stride stays below this, so that it also fits an isize on wasm32
const MAX: usize = i32::MAX as usize;

pub fn size(parts: &[usize]) -> Result<usize, Error> {
    parts.iter().try_fold(1usize, |a, &b| a.checked_mul(b).filter(|&v| v <= MAX).ok_or(Error::Format("size past 2^31")))
}

pub fn add(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_add(b).filter(|&v| v <= MAX).ok_or(Error::Format("size past 2^31"))
}

pub struct Reader<'a> {
    words: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(words: &'a [u8]) -> Self {
        Reader { words, pos: 0 }
    }

    pub fn u32(&mut self) -> Result<u32, Error> {
        let b = self.words.get(self.pos..self.pos + 4).ok_or(Error::Format("file ends early"))?;
        self.pos += 4;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn usize(&mut self) -> Result<usize, Error> {
        let v = self.u32()? as usize;
        if v > MAX {
            return Err(Error::Format("size past 2^31"));
        }
        Ok(v)
    }

    pub fn f32(&mut self) -> Result<f32, Error> {
        Ok(f32::from_bits(self.u32()?))
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let b = self.words.get(self.pos..self.pos + n).ok_or(Error::Format("file ends early"))?;
        self.pos += n;
        Ok(b)
    }

    pub fn str(&mut self) -> Result<String, Error> {
        let n = self.usize()?;
        let b = self.words.get(self.pos..self.pos + n).ok_or(Error::Format("file ends early"))?;
        self.pos += (n + 3) & !3;
        String::from_utf8(b.to_vec()).map_err(|_| Error::Format("name not utf-8"))
    }

    pub fn done(&self) -> bool {
        self.pos == self.words.len()
    }
}

pub struct Header<'a> {
    pub body: &'a [u8],
    pub blobs: &'a [u8],
}

pub fn split(bytes: &[u8]) -> Result<Header<'_>, Error> {
    if bytes.len() < 16 || &bytes[..4] != MAGIC {
        return Err(Error::Format("not an .alk file"));
    }
    let word = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
    if word(4) as u32 != VERSION {
        return Err(Error::Version(word(4) as u32));
    }
    let (body, blob) = (word(8), word(12));
    if body % 4 != 0 || body.checked_add(16).is_none_or(|e| e > blob) || blob > bytes.len() {
        return Err(Error::Format("bad section bounds"));
    }
    Ok(Header { body: &bytes[16..16 + body], blobs: &bytes[blob..] })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dtype {
    F32,
    I8,
    Q4,
    F16,
}

fn f16(h: u16) -> f32 {
    let (sign, exp, man) = ((h as u32 & 0x8000) << 16, (h >> 10) as u32 & 0x1f, h as u32 & 0x3ff);
    let bits = match (exp, man) {
        (0, 0) => sign,
        (0, m) => {
            let shift = m.leading_zeros() - 21;
            sign | ((113 - shift) << 23) | ((m << shift) & 0x3ff) << 13
        }
        (31, m) => sign | 0x7f80_0000 | m << 13,
        (e, m) => sign | (e + 112) << 23 | m << 13,
    };
    f32::from_bits(bits)
}

// where one weight sits in the blob section and how to read element i of it as f32 (never the whole matrix at once)
pub enum Desc {
    F32 { off: usize, len: usize },
    F16 { off: usize, len: usize },
    I8 { off: usize, len: usize, inner: usize, scale: Vec<f32>, zero: usize },
    // codes [n][k / block][block / 2], low nibble first, as MatMulNBits; element [k][n]
    Q4 { off: usize, len: usize, n: usize, nb: usize, block: usize, zero: usize, scale: Vec<f32> },
}

impl Desc {
    pub fn len(&self) -> usize {
        match self {
            Desc::F32 { len, .. } | Desc::F16 { len, .. } | Desc::I8 { len, .. } | Desc::Q4 { len, .. } => *len,
        }
    }

    // element i of the weight as the file stores it, dequantized as onnxruntime would
    #[inline(always)]
    pub fn at(&self, blobs: &[u8], i: usize) -> f32 {
        match self {
            Desc::F32 { off, .. } => f32::from_le_bytes([blobs[off + 4 * i], blobs[off + 4 * i + 1], blobs[off + 4 * i + 2], blobs[off + 4 * i + 3]]),
            Desc::F16 { off, .. } => f16(u16::from_le_bytes([blobs[off + 2 * i], blobs[off + 2 * i + 1]])),
            Desc::I8 { off, inner, scale, zero, .. } => {
                // as onnxruntime's DequantizeLinear: (q - zero) in int32, to float, times the scale
                let c = (i / inner) % scale.len();
                ((blobs[off + i] as i8 as i32) - (blobs[zero + c] as i8 as i32)) as f32 * scale[c]
            }
            Desc::Q4 { off, n, nb, block, zero, scale, .. } => {
                let (row, col) = (i / n, i % n);
                let blk = col * nb + row / block;
                let byte = blobs[off + blk * block / 2 + (row % block) / 2];
                let code = if row % 2 == 0 { byte & 15 } else { byte >> 4 };
                (code as i32 - blobs[zero + blk] as i32) as f32 * scale[blk]
            }
        }
    }

    pub fn to_vec(&self, blobs: &[u8]) -> Vec<f32> {
        (0..self.len()).map(|i| self.at(blobs, i)).collect()
    }
}

pub fn desc(r: &mut Reader, blobs: &[u8]) -> Result<Desc, Error> {
    let dtype = match r.u32()? {
        0 => Dtype::F32,
        1 => Dtype::I8,
        2 => Dtype::Q4,
        3 => Dtype::F16,
        _ => return Err(Error::Format("unknown weight type")),
    };
    let len = r.usize()?;
    let off = r.usize()?;
    let bytes = |off: usize, n: usize| blobs.get(off..add(off, n)?).ok_or(Error::Format("weight past the end"));
    let f32s = |off: usize, n: usize| -> Result<Vec<f32>, Error> { Ok(bytes(off, size(&[4, n])?)?.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()) };
    let f16s = |off: usize, n: usize| -> Result<Vec<f32>, Error> { Ok(bytes(off, size(&[2, n])?)?.as_chunks::<2>().0.iter().map(|b| f16(u16::from_le_bytes(*b))).collect()) };
    match dtype {
        Dtype::F32 => bytes(off, size(&[4, len])?).map(|_| Desc::F32 { off, len }),
        Dtype::F16 => bytes(off, size(&[2, len])?).map(|_| Desc::F16 { off, len }),
        Dtype::I8 => {
            let channels = r.usize()?;
            let inner = r.usize()?;
            let scale = f32s(r.usize()?, channels)?;
            let zero = r.usize()?;
            bytes(zero, channels)?;
            if channels == 0 || inner == 0 || len % size(&[channels, inner])? != 0 {
                return Err(Error::Format("bad int8 weight"));
            }
            bytes(off, len)?;
            Ok(Desc::I8 { off, len, inner, scale, zero })
        }
        Dtype::Q4 => {
            let (k, n, block) = (r.usize()?, r.usize()?, r.usize()?);
            let (zero, scales) = (r.usize()?, r.usize()?);
            if block == 0 || block % 2 != 0 || k % block != 0 || len != size(&[k, n])? {
                return Err(Error::Format("bad 4-bit weight"));
            }
            let nb = k / block;
            bytes(off, len / 2)?;
            bytes(zero, size(&[n, nb])?)?;
            Ok(Desc::Q4 { off, len, n, nb, block, zero, scale: f16s(scales, size(&[n, nb])?)? })
        }
    }
}

// the whole weight as f32
#[cfg(test)]
pub fn weight(r: &mut Reader, blobs: &[u8]) -> Result<Vec<f32>, Error> {
    desc(r, blobs).map(|d| d.to_vec(blobs))
}

#[cfg(test)]
mod tests {
    #[test]
    fn f16_to_f32() {
        for (h, want) in [(0x3c00u16, 1.0f32), (0xc000, -2.0), (0x0001, 5.960_464_5e-8), (0x03ff, 6.097_555e-5), (0x7bff, 65504.0), (0x0000, 0.0), (0x3555, 0.333_251_95)] {
            assert_eq!(super::f16(h), want, "{h:#x}");
        }
        assert_eq!(super::f16(0x7c00), f32::INFINITY);
        assert!(super::f16(0x7e00).is_nan());
    }

    #[test]
    fn f16_weight() {
        let words: Vec<u8> = [3u32, 3, 16].iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut blobs = vec![0u8; 16];
        blobs.extend([0x3c00u16, 0xc000, 0x3555].iter().flat_map(|h| h.to_le_bytes()));
        let got = super::weight(&mut super::Reader::new(&words), &blobs).unwrap();
        assert_eq!(got, vec![1.0, -2.0, 0.333_251_95]);
        let short: Vec<u8> = [3u32, 4, 16].iter().flat_map(|w| w.to_le_bytes()).collect();
        assert!(super::weight(&mut super::Reader::new(&short), &blobs).is_err());
    }
}
