//! A map from ids, which are hashes already and needn't be hashed again.

use std::{
    collections::HashMap,
    hash::{BuildHasherDefault, Hasher},
};

pub type IdMap<V> = HashMap<u64, V, BuildHasherDefault<IdHasher>>;

#[derive(Default)]
pub struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0.rotate_left(8)) ^ u64::from(*byte);
        }
    }

    fn write_u64(&mut self, id: u64) {
        // The table takes its control byte from the top bits and its slot from the bottom ones
        self.0 = id ^ id.rotate_left(32);
    }
}
