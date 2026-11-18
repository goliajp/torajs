//! CRC-32 on the AArch64 `FEAT_CRC32` instructions.

#![allow(unsafe_code)]

use core::arch::aarch64::{__crc32b, __crc32d};

use crate::cpu::{CpuFeatures, Feature};

/// Advances the inverted CRC state `crc` over `data`. `cpu` must vouch
/// for [`Feature::Aarch64Crc32`]; the caller checks it.
pub(super) fn update(cpu: CpuFeatures, crc: u32, data: &[u8]) -> u32 {
    debug_assert!(cpu.has(Feature::Aarch64Crc32));
    // SAFETY: `cpu` vouches for FEAT_CRC32 (the caller checked
    // `cpu.has(Feature::Aarch64Crc32)`, and building such a value is an
    // unsafe promise that the CPU has the feature).
    unsafe { update_crc(crc, data) }
}

#[target_feature(enable = "crc")]
unsafe fn update_crc(mut crc: u32, data: &[u8]) -> u32 {
    let (chunks, rest) = data.as_chunks::<8>();
    for c in chunks {
        crc = __crc32d(crc, u64::from_le_bytes(*c));
    }
    for &b in rest {
        crc = __crc32b(crc, b);
    }
    crc
}
