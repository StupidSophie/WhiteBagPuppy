//! White Bag Puppy's UPE contest (port of the pup's `Contest` and `ClassMax`): one character's run, scoring UT and
//! ST drops, upgrades and Forge crafts, kept in the same run file as the Java pup so a run can carry on between them.

pub mod contest;
pub mod flow;

pub use contest::{Contest, It, Props, Score};
