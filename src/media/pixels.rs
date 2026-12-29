//! The pixels of a picture, which are decoded once one of them is asked for.
use std::{
    fmt,
    ops::Deref,
    sync::{Arc, LazyLock},
};

type Decode = Box<dyn FnOnce() -> Vec<u8> + Send>;

/// Straight (unassociated) RGBA, eight bits per channel.
#[derive(Clone)]
pub struct Pixels(Arc<LazyLock<Vec<u8>, Decode>>);

impl Pixels {
    pub(super) fn later(decode: impl FnOnce() -> Vec<u8> + Send + 'static) -> Self {
        Self(Arc::new(LazyLock::new(Box::new(decode))))
    }
}

impl From<Vec<u8>> for Pixels {
    fn from(pixels: Vec<u8>) -> Self {
        Self::later(move || pixels)
    }
}

impl Deref for Pixels {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl PartialEq for Pixels {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || **self == **other
    }
}

impl fmt::Debug for Pixels {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} bytes", self.len())
    }
}
