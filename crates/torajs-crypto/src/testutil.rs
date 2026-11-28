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

/// Checks an inversion chain for the modulus of `m` against the bit-by-bit
/// [`crate::bn::Mont::pow_const`] with exponent `m - 2`, on zero, one,
/// `m - 1`, the raw limb 1 and `count` pseudo-random values (all in
/// Montgomery form), and that every non-zero value times its inverse is one.
pub(crate) fn check_inv_chain<const N: usize>(
    m: &crate::bn::Mont<N>,
    chain: impl Fn(&[u64; N]) -> [u64; N],
    count: usize,
) {
    let mut e = m.modulus;
    e[0] -= 2;
    let mut unit = [0u64; N];
    unit[0] = 1;
    let mut minus_one = m.modulus;
    minus_one[0] -= 1;
    let mut inputs = Vec::from([[0u64; N], m.one, m.enter_mont(&minus_one), unit]);
    let mut s = 0x9e3779b97f4a7c15u64;
    for _ in 0..count {
        let mut r = [0u64; N];
        for w in &mut r {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            *w = s;
        }
        // any value below R times R^2 reduces exactly (see Mont::mul)
        inputs.push(m.enter_mont(&r));
    }
    for a in &inputs {
        let inv = chain(a);
        assert_eq!(inv, m.pow_const(a, &e), "chain differs on {a:x?}");
        if m.is_zero(a).reveal() {
            assert_eq!(inv, [0u64; N]);
        } else {
            assert_eq!(m.mul(a, &inv), m.one, "a a^-1 != 1 for {a:x?}");
        }
    }
}

/// The compile-time features plus the AEAD-relevant ones this CPU reports
/// at run time. Test builds carry no `-C target-feature`, so without this
/// the hardware engines are never reached on a Linux runner.
#[allow(unsafe_code)]
pub(crate) fn detected() -> crate::cpu::CpuFeatures {
    #[allow(unused_mut)]
    let mut cpu = crate::cpu::CpuFeatures::compile_time();
    #[cfg(target_arch = "x86_64")]
    {
        use crate::cpu::Feature;
        for (on, f) in [
            (std::is_x86_feature_detected!("aes"), Feature::X86Aes),
            (
                std::is_x86_feature_detected!("pclmulqdq"),
                Feature::X86Pclmulqdq,
            ),
            (std::is_x86_feature_detected!("ssse3"), Feature::X86Ssse3),
        ] {
            if on {
                // SAFETY: the feature was just detected on this CPU.
                cpu = unsafe { cpu.with(f) };
            }
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        use crate::cpu::Feature;
        for (on, f) in [
            (
                std::arch::is_aarch64_feature_detected!("aes"),
                Feature::Aarch64Aes,
            ),
            (
                std::arch::is_aarch64_feature_detected!("pmull"),
                Feature::Aarch64Pmull,
            ),
            (
                std::arch::is_aarch64_feature_detected!("neon"),
                Feature::Aarch64Neon,
            ),
        ] {
            if on {
                // SAFETY: the feature was just detected on this CPU.
                cpu = unsafe { cpu.with(f) };
            }
        }
    }
    cpu
}

/// Whether [`detected`] found everything the GCM hardware engine needs.
pub(crate) fn gcm_hardware_detected() -> bool {
    #[cfg(target_arch = "x86_64")]
    return std::is_x86_feature_detected!("aes")
        && std::is_x86_feature_detected!("pclmulqdq")
        && std::is_x86_feature_detected!("ssse3");
    #[cfg(target_arch = "aarch64")]
    return cfg!(target_endian = "little")
        && std::arch::is_aarch64_feature_detected!("aes")
        && std::arch::is_aarch64_feature_detected!("pmull");
    #[allow(unreachable_code)]
    false
}

/// Whether [`detected`] found what the AES block engine needs.
pub(crate) fn aes_hardware_detected() -> bool {
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "sse2",
        not(torajs_crypto_portable)
    ))]
    return std::is_x86_feature_detected!("aes");
    #[cfg(all(
        target_arch = "aarch64",
        target_endian = "little",
        not(torajs_crypto_portable)
    ))]
    return std::arch::is_aarch64_feature_detected!("aes");
    #[allow(unreachable_code)]
    false
}
