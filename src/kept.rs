//! Values that are kept as long as they are asked for.
use std::collections::HashMap;

/// Values by their keys, each with the times that all have aged since it was asked for.
pub(crate) struct Kept<T>(HashMap<u64, (T, u8)>);

const LONGEST_REST: u8 = 2;

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<T: Clone> Kept<T> {
    pub fn get(&mut self, key: u64) -> Option<T> {
        let (value, rest) = self.0.get_mut(&key)?;
        *rest = 0;
        Some(value.clone())
    }

    pub fn insert(&mut self, key: u64, value: T) {
        self.0.insert(key, (value, 0));
    }

    /// Forgets what nobody has asked for of late.
    pub fn age(&mut self) {
        self.0.retain(|_, (_, rest)| {
            *rest += 1;
            *rest <= LONGEST_REST
        });
    }
}
