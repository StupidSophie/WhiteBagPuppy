//! Reading a packet's fields: big-endian numbers, the game's short-prefixed strings and its "compressed" ints.
//!
//! Port of RealmShark's `BufferReader` (MIT). Unlike the Java one it never throws: running off the end, or a
//! negative length, is an [`Error`].

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Wanted more bytes than the packet has left.
    Short { at: usize, want: usize, have: usize },
    /// A length that can't be right (negative).
    BadLength { at: usize, len: i64 },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Short { at, want, have } => write!(
                f,
                "packet too short at byte {at}: wanted {want}, {have} left"
            ),
            Error::BadLength { at, len } => write!(f, "bad length {len} at byte {at}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(buf: &'a [u8]) -> Reader<'a> {
        Reader { buf, pos: 0 }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.remaining() < n {
            return Err(Error::Short {
                at: self.pos,
                want: n,
                have: self.remaining(),
            });
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.bytes(N)?.try_into().expect("length checked"))
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    pub fn i8(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }

    pub fn bool(&mut self) -> Result<bool> {
        Ok(self.u8()? != 0)
    }

    pub fn i16(&mut self) -> Result<i16> {
        Ok(i16::from_be_bytes(self.array()?))
    }

    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    pub fn i32(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(self.array()?))
    }

    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.array()?))
    }

    pub fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_be_bytes(self.array()?))
    }

    /// A count written as a signed short (lists in some packets).
    pub fn len16(&mut self) -> Result<usize> {
        let at = self.pos;
        let n = self.i16()?;
        if n < 0 {
            return Err(Error::BadLength { at, len: n as i64 });
        }
        Ok(n as usize)
    }

    /// A count written as a compressed int.
    pub fn len_compressed(&mut self) -> Result<usize> {
        let at = self.pos;
        let n = self.compressed()?;
        if n < 0 {
            return Err(Error::BadLength { at, len: n as i64 });
        }
        Ok(n as usize)
    }

    /// A count written as a signed byte.
    pub fn len8(&mut self) -> Result<usize> {
        let at = self.pos;
        let n = self.i8()?;
        if n < 0 {
            return Err(Error::BadLength { at, len: n as i64 });
        }
        Ok(n as usize)
    }

    /// A count written as a signed int.
    pub fn len32(&mut self) -> Result<usize> {
        let at = self.pos;
        let n = self.i32()?;
        if n < 0 {
            return Err(Error::BadLength { at, len: n as i64 });
        }
        Ok(n as usize)
    }

    /// `n` items, each read by `item`.
    pub fn list<T>(
        &mut self,
        n: usize,
        mut item: impl FnMut(&mut Self) -> Result<T>,
    ) -> Result<Vec<T>> {
        // a count can claim more than the packet holds: running out stops it, without reserving room for it all
        let mut out = Vec::with_capacity(n.min(self.remaining()));
        for _ in 0..n {
            out.push(item(self)?);
        }
        Ok(out)
    }

    /// A string: a signed short length, then that many bytes (UTF-8).
    pub fn string(&mut self) -> Result<String> {
        let n = self.len16()?;
        Ok(java_utf8(self.bytes(n)?))
    }

    /// The game's variable-length int: 6 bits and a sign in the first byte, then 7 bits a byte while the top bit is set.
    pub fn compressed(&mut self) -> Result<i32> {
        let mut b = self.u8()?;
        let negative = b & 0x40 != 0;
        let mut shift = 6u32;
        let mut value: i32 = (b & 0x3f) as i32;
        while b & 0x80 != 0 {
            b = self.u8()?;
            value |= ((b & 0x7f) as i32).wrapping_shl(shift); // like Java, the shift wraps at 32
            shift += 7;
        }
        Ok(if negative {
            value.wrapping_neg()
        } else {
            value
        })
    }
}

/// UTF-8 to text the way Java's `new String(bytes, UTF_8)` does it, broken sequences included: Java puts one `\u{FFFD}`
/// for a broken sequence where Rust's `from_utf8_lossy` can put several, and names and chat go into posts, so they
/// should read the same as the pup's.
pub fn java_utf8(src: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(src) {
        return s.to_string();
    }
    const REPL: char = '\u{FFFD}';
    let cont = |b: u8| b & 0xc0 == 0x80;
    let mut out = String::with_capacity(src.len());
    let sl = src.len();
    let mut sp = 0;
    while sp < sl {
        let b1 = src[sp];
        sp += 1;
        if b1 < 0x80 {
            out.push(b1 as char);
        } else if b1 >> 5 == 0b110 && b1 & 0x1e != 0 {
            // two bytes
            if sp < sl {
                let b2 = src[sp];
                if !cont(b2) {
                    out.push(REPL); // b2 is read again as the start of what follows
                } else {
                    sp += 1;
                    out.push(
                        char::from_u32(((b1 as u32 & 0x1f) << 6) | (b2 as u32 & 0x3f)).unwrap(),
                    );
                }
                continue;
            }
            out.push(REPL);
            break;
        } else if b1 >> 4 == 0b1110 {
            // three bytes
            let malformed3_2 = |b2: u8| (b1 == 0xe0 && b2 & 0xe0 == 0x80) || !cont(b2);
            if sp + 1 < sl {
                let (b2, b3) = (src[sp], src[sp + 1]);
                if malformed3_2(b2) || !cont(b3) {
                    out.push(REPL);
                    // Java skips the lead byte, and the second too if it could have belonged
                    sp += if malformed3_2(b2) { 0 } else { 1 };
                } else {
                    let c =
                        ((b1 as u32 & 0x0f) << 12) | ((b2 as u32 & 0x3f) << 6) | (b3 as u32 & 0x3f);
                    out.push(char::from_u32(c).unwrap_or(REPL)); // a surrogate is one replacement for all three
                    sp += 2;
                }
                continue;
            }
            if sp < sl && malformed3_2(src[sp]) {
                out.push(REPL);
                continue;
            }
            out.push(REPL);
            break;
        } else if b1 >> 3 == 0b11110 {
            // four bytes
            let malformed4_2 = |b2: u8| {
                b1 > 0xf4
                    || (b1 == 0xf0 && !(0x90..=0xbf).contains(&b2))
                    || (b1 == 0xf4 && b2 & 0xf0 != 0x80)
                    || !cont(b2)
            };
            if sp + 2 < sl {
                let (b2, b3, b4) = (src[sp], src[sp + 1], src[sp + 2]);
                let c = ((b1 as u32 & 0x07) << 18)
                    | ((b2 as u32 & 0x3f) << 12)
                    | ((b3 as u32 & 0x3f) << 6)
                    | (b4 as u32 & 0x3f);
                if !cont(b2) || !cont(b3) || !cont(b4) || !(0x10000..=0x10ffff).contains(&c) {
                    out.push(REPL);
                    sp += if malformed4_2(b2) {
                        0
                    } else if !cont(b3) {
                        1
                    } else {
                        2
                    };
                } else {
                    out.push(char::from_u32(c).unwrap());
                    sp += 3;
                }
                continue;
            }
            if b1 > 0xf4 || (sp < sl && malformed4_2(src[sp])) {
                out.push(REPL);
                continue;
            }
            sp += 1;
            if sp < sl && !cont(src[sp]) {
                out.push(REPL);
                continue;
            }
            out.push(REPL);
            break;
        } else {
            out.push(REPL);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compressed_ints() {
        assert_eq!(Reader::new(&[0x05]).compressed().unwrap(), 5);
        assert_eq!(Reader::new(&[0x45]).compressed().unwrap(), -5);
        // 100 = 0b1100100: low 6 bits 100100 (0x24) with the continue bit, then 1
        assert_eq!(Reader::new(&[0xa4, 0x01]).compressed().unwrap(), 100);
    }

    #[test]
    fn short_and_negative() {
        assert!(matches!(
            Reader::new(&[0, 5, b'a']).string(),
            Err(Error::Short { .. })
        ));
        assert!(matches!(
            Reader::new(&[0xff, 0xff]).string(),
            Err(Error::BadLength { .. })
        ));
    }
}
