//! The RC4 stream cipher the game uses on each direction of a connection.
//!
//! Port of RealmShark's `RC4` (MIT). Each direction has its own key; the cipher runs from the start of the
//! connection, so to read a connection already in progress the stream position has to be found first (see
//! [`crate::align`]).

/// An RC4 keystream with its starting state kept, so it can be reset, forked and skipped.
#[derive(Clone)]
pub struct Rc4 {
    state: [u8; 256],
    init: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    /// The cipher for this key.
    pub fn new(key: &[u8]) -> Rc4 {
        assert!(!key.is_empty(), "an RC4 key can't be empty");
        let mut state = [0u8; 256];
        for (k, s) in state.iter_mut().enumerate() {
            *s = k as u8;
        }
        let mut j: u8 = 0;
        for i in 0..256 {
            j = j.wrapping_add(state[i]).wrapping_add(key[i % key.len()]);
            state.swap(i, j as usize);
        }
        Rc4 {
            state,
            init: state,
            i: 0,
            j: 0,
        }
    }

    /// The cipher for a key written in hex, like `"c91d9eec420160730d825604e0"`.
    pub fn from_hex(hex: &str) -> Rc4 {
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|k| u8::from_str_radix(&hex[k..k + 2], 16).expect("RC4 key must be hex"))
            .collect();
        Rc4::new(&bytes)
    }

    /// The next keystream byte.
    #[inline]
    pub fn next_byte(&mut self) -> u8 {
        self.i = self.i.wrapping_add(1);
        self.j = self.j.wrapping_add(self.state[self.i as usize]);
        self.state.swap(self.i as usize, self.j as usize);
        let k = self.state[self.i as usize].wrapping_add(self.state[self.j as usize]);
        self.state[k as usize]
    }

    /// Moves the keystream on by `n` bytes.
    pub fn skip(&mut self, n: usize) -> &mut Self {
        for _ in 0..n {
            self.next_byte();
        }
        self
    }

    /// Decrypts (or encrypts: it's the same) the bytes in place.
    pub fn apply(&mut self, data: &mut [u8]) {
        for b in data {
            *b ^= self.next_byte();
        }
    }

    /// Back to the start of the keystream.
    pub fn reset(&mut self) {
        self.state = self.init;
        self.i = 0;
        self.j = 0;
    }

    /// Takes on another cipher's position (same key).
    pub fn copy_from(&mut self, other: &Rc4) {
        self.state = other.state;
        self.i = other.i;
        self.j = other.j;
    }
}

/// The game's keys: client to server (outgoing) and server to client (incoming).
pub const OUTGOING_KEY: &str = "5a4d2016bc16dc64883194ffd9";
pub const INCOMING_KEY: &str = "c91d9eec420160730d825604e0";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_rc4_vector() {
        // RFC 6229 test vector: key 0x0102030405, first keystream bytes
        let mut c = Rc4::new(&[1, 2, 3, 4, 5]);
        let first: Vec<u8> = (0..8).map(|_| c.next_byte()).collect();
        assert_eq!(first, [0xb2, 0x39, 0x63, 0x05, 0xf0, 0x3d, 0xc0, 0x27]);
    }

    #[test]
    fn reset_skip_and_copy() {
        let mut a = Rc4::from_hex(INCOMING_KEY);
        let ks: Vec<u8> = (0..100).map(|_| a.next_byte()).collect();
        a.reset();
        a.skip(40);
        assert_eq!(a.next_byte(), ks[40]);
        let mut b = Rc4::from_hex(INCOMING_KEY);
        b.copy_from(&a);
        assert_eq!(b.next_byte(), ks[41]);
    }
}
