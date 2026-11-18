//! CRC-32 as used by gzip (ISO 3309 / ITU-T V.42, reflected polynomial
//! `0xEDB88320`, initial value and final XOR `0xFFFFFFFF`).
//!
//! The portable path is slicing-by-8 over tables computed at compile time.
//! On AArch64 a [`CpuFeatures`] value that vouches for
//! [`Feature::Aarch64Crc32`] selects the `crc32x` / `crc32b` instructions,
//! which compute the same polynomial.
//!
//! ```
//! use torajs_flate::cpu::CpuFeatures;
//! use torajs_flate::crc32::{Crc32, crc32};
//!
//! let cpu = CpuFeatures::compile_time();
//! assert_eq!(crc32(cpu, b"123456789"), 0xCBF4_3926);
//!
//! let mut c = Crc32::new(cpu);
//! c.update(b"1234");
//! c.update(b"56789");
//! assert_eq!(c.finish(), 0xCBF4_3926);
//! ```
//!
//! `unsafe` here is confined to the `aarch64` submodule.

#[cfg(target_arch = "aarch64")]
mod aarch64;

use crate::cpu::{CpuFeatures, Feature};

const POLY: u32 = 0xEDB8_8320;

const fn make_tables() -> [[u32; 256]; 8] {
    let mut t = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { POLY ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut s = 1;
    while s < 8 {
        let mut i = 0;
        while i < 256 {
            let prev = t[s - 1][i];
            t[s][i] = (prev >> 8) ^ t[0][(prev & 0xff) as usize];
            i += 1;
        }
        s += 1;
    }
    t
}

// integers only, so the table lands in read-only data with no relocations
static TABLES: [[u32; 256]; 8] = make_tables();

fn update_portable(mut crc: u32, data: &[u8]) -> u32 {
    let t = &TABLES;
    let (chunks, rest) = data.as_chunks::<8>();
    for c in chunks {
        let lo = u32::from_le_bytes([c[0], c[1], c[2], c[3]]) ^ crc;
        let hi = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
        crc = t[7][(lo & 0xff) as usize]
            ^ t[6][((lo >> 8) & 0xff) as usize]
            ^ t[5][((lo >> 16) & 0xff) as usize]
            ^ t[4][(lo >> 24) as usize]
            ^ t[3][(hi & 0xff) as usize]
            ^ t[2][((hi >> 8) & 0xff) as usize]
            ^ t[1][((hi >> 16) & 0xff) as usize]
            ^ t[0][(hi >> 24) as usize];
    }
    for &b in rest {
        crc = t[0][((crc ^ u32::from(b)) & 0xff) as usize] ^ (crc >> 8);
    }
    crc
}

/// Advances a CRC-32 value (as returned by [`Crc32::finish`] or
/// [`crc32`], `0` for the empty input) over `data`.
pub(crate) fn update(cpu: CpuFeatures, crc: u32, data: &[u8]) -> u32 {
    let inner = !crc;
    #[cfg(target_arch = "aarch64")]
    if cpu.has(Feature::Aarch64Crc32) {
        return !aarch64::update(cpu, inner, data);
    }
    let _ = (cpu, Feature::Aarch64Crc32);
    !update_portable(inner, data)
}

/// The CRC-32 of `data`.
///
/// See the [module documentation](crate::crc32) for an example.
#[must_use]
pub fn crc32(cpu: CpuFeatures, data: &[u8]) -> u32 {
    update(cpu, 0, data)
}

/// A streaming CRC-32 computation.
///
/// See the [module documentation](crate::crc32) for an example.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Crc32 {
    value: u32,
    cpu: CpuFeatures,
}

impl Crc32 {
    /// Starts a computation over the empty input; `cpu` selects the
    /// hardware path where it vouches for one.
    #[must_use]
    pub const fn new(cpu: CpuFeatures) -> Self {
        Crc32 { value: 0, cpu }
    }

    /// Continues a computation from the CRC-32 of the data seen so far.
    ///
    /// ```
    /// use torajs_flate::cpu::CpuFeatures;
    /// use torajs_flate::crc32::{Crc32, crc32};
    ///
    /// let cpu = CpuFeatures::portable();
    /// let mut c = Crc32::resume(cpu, crc32(cpu, b"1234"));
    /// c.update(b"56789");
    /// assert_eq!(c.finish(), 0xCBF4_3926);
    /// ```
    #[must_use]
    pub const fn resume(cpu: CpuFeatures, crc: u32) -> Self {
        Crc32 { value: crc, cpu }
    }

    /// Feeds `data`.
    pub fn update(&mut self, data: &[u8]) {
        self.value = update(self.cpu, self.value, data);
    }

    /// The CRC-32 of everything fed so far. The computation can go on
    /// after this call.
    #[must_use]
    pub const fn finish(&self) -> u32 {
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg_bytes(n: usize, seed: u64) -> std::vec::Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (x >> 56) as u8
            })
            .collect()
    }

    fn bitwise(data: &[u8]) -> u32 {
        let mut c = !0u32;
        for &b in data {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 { POLY ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }

    #[test]
    fn check_values() {
        for cpu in [CpuFeatures::portable(), CpuFeatures::compile_time()] {
            assert_eq!(crc32(cpu, b""), 0);
            assert_eq!(crc32(cpu, b"123456789"), 0xCBF4_3926);
            assert_eq!(crc32(cpu, b"Wikipedia"), 0xADAA_C02E);
            assert_eq!(
                crc32(cpu, b"The quick brown fox jumps over the lazy dog"),
                0x414F_A339
            );
        }
    }

    #[test]
    fn paths_agree_on_random_data() {
        let data = lcg_bytes(1 << 20, 7);
        let p = crc32(CpuFeatures::portable(), &data);
        assert_eq!(p, crc32(CpuFeatures::compile_time(), &data));
        assert_eq!(p, bitwise(&data));
        for split in [0, 1, 7, 8, 9, 4095, 65_537] {
            for cpu in [CpuFeatures::portable(), CpuFeatures::compile_time()] {
                let mut c = Crc32::new(cpu);
                c.update(&data[..split]);
                c.update(&data[split..]);
                assert_eq!(c.finish(), p);
            }
        }
        for len in 0..64 {
            let s = &data[3..3 + len];
            assert_eq!(crc32(CpuFeatures::portable(), s), bitwise(s));
            assert_eq!(crc32(CpuFeatures::compile_time(), s), bitwise(s));
        }
    }
}
