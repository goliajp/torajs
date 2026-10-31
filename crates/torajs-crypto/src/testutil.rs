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
