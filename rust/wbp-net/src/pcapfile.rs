//! Reading and writing pcap recordings (the classic format), to replay a play session through the pup and test it.

use std::io::{self, Read, Write};

pub struct Record {
    pub ts_us: u64,
    pub data: Vec<u8>,
}

pub struct Reader<R: Read> {
    inner: R,
    swapped: bool,
    nanos: bool,
    pub link_type: u32,
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_string())
}

impl<R: Read> Reader<R> {
    pub fn new(mut inner: R) -> io::Result<Reader<R>> {
        let mut h = [0u8; 24];
        inner.read_exact(&mut h)?;
        let magic = u32::from_le_bytes(h[0..4].try_into().unwrap());
        let (swapped, nanos) = match magic {
            0xa1b2c3d4 => (false, false),
            0xa1b23c4d => (false, true),
            0xd4c3b2a1 => (true, false),
            0x4d3cb2a1 => (true, true),
            0x0a0d0d0a => return Err(bad(
                "this is a pcapng recording; save it as pcap (Wireshark: File > Save As > pcap)",
            )),
            _ => return Err(bad("not a pcap recording")),
        };
        let mut r = Reader {
            inner,
            swapped,
            nanos,
            link_type: 0,
        };
        r.link_type = r.u32(&h[20..24]) & 0x0fff_ffff;
        Ok(r)
    }

    fn u32(&self, b: &[u8]) -> u32 {
        let a: [u8; 4] = b.try_into().unwrap();
        if self.swapped {
            u32::from_be_bytes(a)
        } else {
            u32::from_le_bytes(a)
        }
    }

    /// The next frame, or None at the end.
    pub fn next_record(&mut self) -> io::Result<Option<Record>> {
        let mut h = [0u8; 16];
        match self.inner.read_exact(&mut h) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(e) => return Err(e),
        }
        let (sec, frac, len) = (
            self.u32(&h[0..4]),
            self.u32(&h[4..8]),
            self.u32(&h[8..12]) as usize,
        );
        if len > 1 << 20 {
            return Err(bad("a frame in the recording is too big"));
        }
        let mut data = vec![0u8; len];
        self.inner.read_exact(&mut data)?;
        let us = if self.nanos {
            frac as u64 / 1000
        } else {
            frac as u64
        };
        Ok(Some(Record {
            ts_us: sec as u64 * 1_000_000 + us,
            data,
        }))
    }
}

pub struct Writer<W: Write> {
    inner: W,
}

impl<W: Write> Writer<W> {
    pub fn new(mut inner: W, link_type: u32) -> io::Result<Writer<W>> {
        inner.write_all(&0xa1b2c3d4u32.to_le_bytes())?;
        inner.write_all(&2u16.to_le_bytes())?;
        inner.write_all(&4u16.to_le_bytes())?;
        inner.write_all(&[0; 8])?;
        inner.write_all(&65535u32.to_le_bytes())?;
        inner.write_all(&link_type.to_le_bytes())?;
        Ok(Writer { inner })
    }

    pub fn write(&mut self, ts_us: u64, frame: &[u8]) -> io::Result<()> {
        self.inner
            .write_all(&((ts_us / 1_000_000) as u32).to_le_bytes())?;
        self.inner
            .write_all(&((ts_us % 1_000_000) as u32).to_le_bytes())?;
        self.inner.write_all(&(frame.len() as u32).to_le_bytes())?;
        self.inner.write_all(&(frame.len() as u32).to_le_bytes())?;
        self.inner.write_all(frame)
    }

    pub fn into_inner(self) -> W {
        self.inner
    }
}
