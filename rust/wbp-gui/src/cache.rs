//! A value worked out from the files next to the pup, kept until one of them changes (the files version moves on)
//! or a few seconds pass, so pages don't read files on every frame.

use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Cached<T> {
    made: Option<(u64, String, Instant, Arc<T>)>,
}

impl<T> Default for Cached<T> {
    fn default() -> Self {
        Cached { made: None }
    }
}

impl<T> std::fmt::Debug for Cached<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "Cached({})",
            if self.made.is_some() { "made" } else { "empty" }
        )
    }
}

impl<T> Cached<T> {
    /// The value for this files version and key (an account, a map...), made again when either changed or `max`
    /// has passed.
    pub fn get(
        &mut self,
        version: u64,
        key: &str,
        max: Duration,
        make: impl FnOnce() -> T,
    ) -> Arc<T> {
        match &self.made {
            Some((v, k, at, val)) if *v == version && k == key && at.elapsed() < max => val.clone(),
            _ => {
                let val = Arc::new(make());
                self.made = Some((version, key.to_string(), Instant::now(), val.clone()));
                val
            }
        }
    }
}
