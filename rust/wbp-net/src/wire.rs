//! Captured frames down to TCP segments: Ethernet (with VLAN tags), Npcap's loopback, Linux "cooked" captures and
//! raw IP, then IPv4 and TCP. Only what the pup needs; anything else is skipped.

/// Link types (pcap's DLT numbers) the pup understands.
pub mod link {
    pub const NULL: u32 = 0; // BSD/Npcap loopback: 4-byte address family
    pub const ETHERNET: u32 = 1;
    pub const RAW: u32 = 101;
    pub const RAW_OLD: u32 = 12;
    pub const LOOP: u32 = 108;
    pub const LINUX_SLL: u32 = 113;
    pub const IPV4: u32 = 228;
    pub const LINUX_SLL2: u32 = 276;
}

/// One TCP segment, borrowed from the captured frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment<'a> {
    pub src: [u8; 4],
    pub dst: [u8; 4],
    pub src_port: u16,
    pub dst_port: u16,
    pub seq: u32,
    pub syn: bool,
    pub fin: bool,
    pub rst: bool,
    pub payload: &'a [u8],
}

/// Why a frame isn't a usable TCP segment (counted, for the connection check).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    NotIpv4,
    NotTcp,
    Fragment,
    Truncated,
    UnknownLink,
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

/// The IPv4 packet inside a captured frame of this link type.
pub fn ip_of(link_type: u32, frame: &[u8]) -> Result<&[u8], Skip> {
    match link_type {
        link::ETHERNET => {
            let mut at = 12;
            let mut ether = be16(frame, at).ok_or(Skip::Truncated)?;
            while ether == 0x8100 || ether == 0x88a8 {
                at += 4; // VLAN tag
                ether = be16(frame, at).ok_or(Skip::Truncated)?;
            }
            if ether != 0x0800 {
                return Err(Skip::NotIpv4);
            }
            frame.get(at + 2..).ok_or(Skip::Truncated)
        }
        link::NULL | link::LOOP => {
            let fam = frame.get(..4).ok_or(Skip::Truncated)?;
            // AF_INET is 2, in the capturing machine's byte order (or network order for LOOP)
            if fam != [2, 0, 0, 0] && fam != [0, 0, 0, 2] {
                return Err(Skip::NotIpv4);
            }
            Ok(&frame[4..])
        }
        link::RAW | link::RAW_OLD | link::IPV4 => Ok(frame),
        link::LINUX_SLL => {
            if be16(frame, 14).ok_or(Skip::Truncated)? != 0x0800 {
                return Err(Skip::NotIpv4);
            }
            frame.get(16..).ok_or(Skip::Truncated)
        }
        link::LINUX_SLL2 => {
            if be16(frame, 0).ok_or(Skip::Truncated)? != 0x0800 {
                return Err(Skip::NotIpv4);
            }
            frame.get(20..).ok_or(Skip::Truncated)
        }
        _ => Err(Skip::UnknownLink),
    }
}

/// The TCP segment in an IPv4 packet.
pub fn tcp_of(ip: &[u8]) -> Result<Segment<'_>, Skip> {
    if ip.len() < 20 || ip[0] >> 4 != 4 {
        return Err(Skip::NotIpv4);
    }
    let ihl = (ip[0] & 0x0f) as usize * 4;
    let total = be16(ip, 2).unwrap() as usize;
    if ihl < 20 || total < ihl || ip.len() < ihl {
        return Err(Skip::Truncated);
    }
    let frag = be16(ip, 6).unwrap();
    if frag & 0x2000 != 0 || frag & 0x1fff != 0 {
        return Err(Skip::Fragment); // TCP to the game server doesn't fragment; Java put fragments back together, rare
    }
    if ip[9] != 6 {
        return Err(Skip::NotTcp);
    }
    // the IP total length, not the frame's (Ethernet pads short frames)
    let ip = &ip[..total.min(ip.len())];
    let tcp = &ip[ihl..];
    if tcp.len() < 20 {
        return Err(Skip::Truncated);
    }
    let off = (tcp[12] >> 4) as usize * 4;
    if off < 20 || tcp.len() < off {
        return Err(Skip::Truncated);
    }
    let flags = tcp[13];
    Ok(Segment {
        src: ip[12..16].try_into().unwrap(),
        dst: ip[16..20].try_into().unwrap(),
        src_port: be16(tcp, 0).unwrap(),
        dst_port: be16(tcp, 2).unwrap(),
        seq: u32::from_be_bytes(tcp[4..8].try_into().unwrap()),
        fin: flags & 0x01 != 0,
        syn: flags & 0x02 != 0,
        rst: flags & 0x04 != 0,
        payload: &tcp[off..],
    })
}

/// A captured frame straight to its TCP segment.
pub fn segment(link_type: u32, frame: &[u8]) -> Result<Segment<'_>, Skip> {
    tcp_of(ip_of(link_type, frame)?)
}

/// Builds an Ethernet + IPv4 + TCP frame (for tests and recordings).
#[allow(clippy::too_many_arguments)]
pub fn build_frame(
    src: [u8; 4],
    dst: [u8; 4],
    sport: u16,
    dport: u16,
    seq: u32,
    flags: u8,
    payload: &[u8],
) -> Vec<u8> {
    let mut f = Vec::with_capacity(54 + payload.len());
    f.extend_from_slice(&[0x02, 0, 0, 0, 0, 1, 0x02, 0, 0, 0, 0, 2, 0x08, 0x00]);
    let total = (20 + 20 + payload.len()) as u16;
    f.extend_from_slice(&[
        0x45,
        0,
        (total >> 8) as u8,
        total as u8,
        0,
        0,
        0x40,
        0,
        64,
        6,
        0,
        0,
    ]);
    f.extend_from_slice(&src);
    f.extend_from_slice(&dst);
    f.extend_from_slice(&sport.to_be_bytes());
    f.extend_from_slice(&dport.to_be_bytes());
    f.extend_from_slice(&seq.to_be_bytes());
    f.extend_from_slice(&[0, 0, 0, 0, 0x50, flags, 0xff, 0xff, 0, 0, 0, 0]);
    f.extend_from_slice(payload);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_builds() {
        let f = build_frame(
            [10, 0, 0, 2],
            [1, 2, 3, 4],
            50000,
            2050,
            0xfffffff0,
            0x18,
            b"hello",
        );
        let s = segment(link::ETHERNET, &f).unwrap();
        assert_eq!(
            (s.src_port, s.dst_port, s.seq, s.payload),
            (50000, 2050, 0xfffffff0, &b"hello"[..])
        );
        assert!(!s.syn && !s.fin && !s.rst);
        // Ethernet padding past the IP length isn't payload
        let mut padded = build_frame([10, 0, 0, 2], [1, 2, 3, 4], 1, 2050, 9, 0x10, b"");
        padded.extend_from_slice(&[0; 6]);
        assert_eq!(segment(link::ETHERNET, &padded).unwrap().payload, b"");
    }
}
