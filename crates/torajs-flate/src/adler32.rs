//! Adler-32 (RFC 1950 §8.2), the checksum of the zlib format.
//!
//! ```
//! use torajs_flate::adler32::{Adler32, adler32};
//!
//! assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
//!
//! let mut a = Adler32::new();
//! a.update(b"Wiki");
//! a.update(b"pedia");
//! assert_eq!(a.finish(), 0x11E6_0398);
//! ```

#![forbid(unsafe_code)]

const MOD: u32 = 65_521;
// the largest n with 255 * n * (n + 1) / 2 + (n + 1) * (MOD - 1) < 2^32,
// so the sums cannot overflow before they are reduced
const NMAX: usize = 5552;

/// Advances an Adler-32 value (`1` for the empty input) over `data`.
pub(crate) fn update(adler: u32, data: &[u8]) -> u32 {
    let mut a = adler & 0xffff;
    let mut b = adler >> 16;
    for block in data.chunks(NMAX) {
        for &x in block {
            a += u32::from(x);
            b += a;
        }
        a %= MOD;
        b %= MOD;
    }
    (b << 16) | a
}

/// The Adler-32 of `data`.
///
/// See the [module documentation](crate::adler32) for an example.
#[must_use]
pub fn adler32(data: &[u8]) -> u32 {
    update(1, data)
}

/// A streaming Adler-32 computation.
///
/// See the [module documentation](crate::adler32) for an example.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Adler32 {
    value: u32,
}

impl Adler32 {
    /// Starts a computation over the empty input.
    #[must_use]
    pub const fn new() -> Self {
        Adler32 { value: 1 }
    }

    /// Continues a computation from the Adler-32 of the data seen so far.
    ///
    /// ```
    /// use torajs_flate::adler32::{Adler32, adler32};
    ///
    /// let mut a = Adler32::resume(adler32(b"Wiki"));
    /// a.update(b"pedia");
    /// assert_eq!(a.finish(), 0x11E6_0398);
    /// ```
    #[must_use]
    pub const fn resume(adler: u32) -> Self {
        Adler32 { value: adler }
    }

    /// Feeds `data`.
    pub fn update(&mut self, data: &[u8]) {
        self.value = update(self.value, data);
    }

    /// The Adler-32 of everything fed so far. The computation can go on
    /// after this call.
    #[must_use]
    pub const fn finish(&self) -> u32 {
        self.value
    }
}

impl Default for Adler32 {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn naive(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u64, 0u64);
        for &x in data {
            a = (a + u64::from(x)) % u64::from(MOD);
            b = (b + a) % u64::from(MOD);
        }
        ((b << 16) | a) as u32
    }

    #[test]
    fn check_values() {
        assert_eq!(adler32(b""), 1);
        assert_eq!(adler32(b"a"), 0x0062_0062);
        assert_eq!(adler32(b"abc"), 0x024D_0127);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
        assert_eq!(Adler32::default().finish(), 1);
    }

    #[test]
    fn worst_case_blocks_do_not_overflow() {
        let ff = std::vec![0xffu8; 3 * NMAX + 17];
        assert_eq!(adler32(&ff), naive(&ff));
        let mut a = Adler32::new();
        for piece in ff.chunks(NMAX - 1) {
            a.update(piece);
        }
        assert_eq!(a.finish(), naive(&ff));
    }
}
