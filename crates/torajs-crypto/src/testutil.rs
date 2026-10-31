use std::string::String;
use std::vec::Vec;

pub(crate) fn unhex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2), "odd hex length");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex digit"))
        .collect()
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| std::format!("{b:02x}")).collect()
}

/// A deterministic xorshift entropy source for tests.
pub(crate) struct TestRng(pub(crate) u64);

impl crate::rand::EntropySource for TestRng {
    fn fill(&mut self, buf: &mut [u8]) -> Result<(), crate::rand::EntropyError> {
        for b in buf {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            *b = self.0 as u8;
        }
        Ok(())
    }
}

/// An entropy source that always fails.
pub(crate) struct BrokenRng;

impl crate::rand::EntropySource for BrokenRng {
    fn fill(&mut self, _: &mut [u8]) -> Result<(), crate::rand::EntropyError> {
        Err(crate::rand::EntropyError)
    }
}
