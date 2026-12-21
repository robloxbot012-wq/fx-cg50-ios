mod cpu_tests;
mod periph_tests;

use crate::{RomImage};

pub fn make_tiny_rom(words: &[u16]) -> RomImage {
    let mut raw = Vec::with_capacity(words.len() * 2);
    for &w in words {
        raw.extend_from_slice(&w.to_be_bytes());
    }
    RomImage::from_selftest_bytes(raw).unwrap()
}
