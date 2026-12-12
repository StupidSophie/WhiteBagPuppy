//! White Bag Puppy's game-traffic core: the RC4 cipher, packet framing and cipher sync for one direction of a
//! connection, and decoders for the packets the pup reads.
//!
//! Ported from RealmShark (MIT, <https://github.com/X-com/RealmShark>) and the Puppy library White Bag Puppy builds
//! on, with the Java version kept as the reference: `tests/java_parity.rs` checks both read the same bytes the same way.

pub mod game;
pub mod packets;
pub mod rc4;
pub mod reader;
pub mod show;
pub mod stream;

pub use packets::Packet;
pub use stream::{Event, Frame, Stream};
