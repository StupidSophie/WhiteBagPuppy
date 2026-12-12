//! White Bag Puppy's capture side: frames from the network (live, or a pcap recording) down to TCP segments, TCP put
//! back in order, and each game connection's two directions turned into decrypted game packets.

pub mod conn;
pub mod live;
pub mod pcapfile;
pub mod scrub;
pub mod tcp;
pub mod wire;

pub use conn::{NetEvent, Tracker};
