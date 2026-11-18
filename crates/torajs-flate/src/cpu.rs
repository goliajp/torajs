//! CPU capabilities that select hardware code paths.
//!
//! This crate does not probe the CPU. The caller detects the features
//! (with `mrs`, `getauxval`, `sysctl`, ...) and passes the result in as a
//! [`CpuFeatures`]. A value claiming a feature the CPU lacks would make a
//! hardware path execute an unsupported instruction, so building one with
//! feature bits set is `unsafe`; [`CpuFeatures::portable`] and
//! [`CpuFeatures::compile_time`] are safe.
//!
//! ```
//! use torajs_flate::cpu::{CpuFeatures, Feature};
//!
//! let none = CpuFeatures::portable();
//! assert!(!none.has(Feature::Aarch64Crc32));
//!
//! // SAFETY: example only; a real caller sets a bit after detecting it.
//! let claimed = unsafe { CpuFeatures::portable().with(Feature::Aarch64Crc32) };
//! assert!(claimed.has(Feature::Aarch64Crc32));
//! ```
//!
//! `unsafe` in this module is limited to the declaration of
//! [`CpuFeatures::with`]; the crate-wide `deny(unsafe_code)` is lifted for
//! that one item only.

use core::fmt;

/// One hardware capability.
///
/// See the [module documentation](crate::cpu) for an example.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Feature {
    /// AArch64 `FEAT_CRC32`: the `crc32b` / `crc32h` / `crc32w` / `crc32x`
    /// instructions (the CRC-32 polynomial used by gzip).
    Aarch64Crc32,
}

const ALL: [Feature; 1] = [Feature::Aarch64Crc32];

impl Feature {
    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// A set of CPU features the caller vouches for.
///
/// See the [module documentation](crate::cpu) for an example.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CpuFeatures {
    bits: u32,
}

impl CpuFeatures {
    /// No hardware features: every routine takes its portable path.
    #[must_use]
    pub const fn portable() -> Self {
        CpuFeatures { bits: 0 }
    }

    /// The features the target enables at build time
    /// (`cfg(target_feature)`). Code compiled this way only runs on CPUs
    /// that have them, so no runtime detection is needed.
    #[must_use]
    pub const fn compile_time() -> Self {
        let mut bits = 0;
        if cfg!(all(target_arch = "aarch64", target_feature = "crc")) {
            bits |= Feature::Aarch64Crc32.bit();
        }
        CpuFeatures { bits }
    }

    /// Returns a copy with `feature` added.
    ///
    /// # Safety
    ///
    /// The CPU this value will be used on must support `feature`.
    #[must_use]
    #[allow(unsafe_code)]
    pub const unsafe fn with(self, feature: Feature) -> Self {
        CpuFeatures {
            bits: self.bits | feature.bit(),
        }
    }

    /// Returns a copy with `feature` removed. Always safe: dropping a
    /// feature only steers code to a slower path.
    ///
    /// ```
    /// use torajs_flate::cpu::{CpuFeatures, Feature};
    ///
    /// let cpu = CpuFeatures::compile_time().without(Feature::Aarch64Crc32);
    /// assert!(!cpu.has(Feature::Aarch64Crc32));
    /// ```
    #[must_use]
    pub const fn without(self, feature: Feature) -> Self {
        CpuFeatures {
            bits: self.bits & !feature.bit(),
        }
    }

    /// Whether `feature` is in the set.
    #[must_use]
    pub const fn has(self, feature: Feature) -> bool {
        self.bits & feature.bit() != 0
    }

    // decoder states keep the set as a plain integer; the bits were
    // vouched for when the value this came from was built
    pub(crate) const fn to_bits(self) -> u32 {
        self.bits
    }

    pub(crate) const fn from_bits(bits: u32) -> Self {
        let mut known = 0;
        let mut i = 0;
        while i < ALL.len() {
            known |= ALL[i].bit();
            i += 1;
        }
        CpuFeatures { bits: bits & known }
    }
}

impl fmt::Debug for CpuFeatures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set()
            .entries(ALL.iter().filter(|&&x| self.has(x)))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(unsafe_code)]
    fn set_operations() {
        let p = CpuFeatures::portable();
        assert_eq!(p, CpuFeatures::default());
        assert!(!p.has(Feature::Aarch64Crc32));
        // SAFETY: the value is only inspected, never used to pick a path.
        let s = unsafe { p.with(Feature::Aarch64Crc32) };
        assert!(s.has(Feature::Aarch64Crc32));
        assert_eq!(s.without(Feature::Aarch64Crc32), p);
        assert_eq!(std::format!("{s:?}"), "{Aarch64Crc32}");
        assert_eq!(CpuFeatures::from_bits(s.to_bits() | 0x8000_0000), s);
    }

    #[test]
    fn compile_time_matches_cfg() {
        assert_eq!(
            CpuFeatures::compile_time().has(Feature::Aarch64Crc32),
            cfg!(all(target_arch = "aarch64", target_feature = "crc"))
        );
    }
}
