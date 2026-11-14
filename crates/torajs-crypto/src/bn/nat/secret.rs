//! Arithmetic on [`Nat`] values that may be secret (RSA private keys and
//! the intermediates of the private-key operation). Only the limb counts
//! decide loop bounds; values reach selections and masks only through
//! [`crate::ct`]. The variable-time inversion, whose caller must blind its
//! input, is in `inv`.
#![forbid(unsafe_code)]

use super::{MAX_LIMBS, Modulus, Nat};
use crate::bn::limb::{adc, mac, sbb};
use crate::ct::zeroize::zeroize;
use crate::ct::{Choice, cmov, ct_eq_words};

/// Exponent bits consumed per multiplication in [`Modulus::pow_secret`].
const WINDOW: usize = 4;

impl Nat {
    /// The number with `len` limbs and value one.
    pub(crate) fn one(len: usize) -> Nat {
        let mut n = Nat::ZERO;
        n.len = len;
        n.limbs[0] = 1;
        n
    }

    /// The length in limbs.
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// Decodes a big-endian integer into exactly `len` limbs, reading every
    /// byte the same way whatever its value. `None` when the value does not
    /// fit in `len` limbs; only that verdict depends on the value.
    ///
    /// # Panics
    ///
    /// Panics if `len` exceeds [`MAX_LIMBS`].
    pub(crate) fn from_be_bytes_padded(bytes: &[u8], len: usize) -> Option<Nat> {
        assert!(len <= MAX_LIMBS, "from_be_bytes_padded: too many limbs");
        let mut n = Nat::ZERO;
        n.len = len;
        let mut overflow = 0u8;
        // i counts bytes from the least significant end
        for (i, &b) in bytes.iter().rev().enumerate() {
            if i < 8 * len {
                n.limbs[i / 8] |= u64::from(b) << (8 * (i % 8));
            } else {
                overflow |= b;
            }
        }
        if Choice::from_eq(overflow, 0).reveal() {
            Some(n)
        } else {
            n.wipe();
            None
        }
    }

    /// True when the values are equal, whatever the lengths.
    pub(crate) fn ct_eq(&self, other: &Nat) -> Choice {
        ct_eq_words(&self.limbs, &other.limbs)
    }

    /// True when the value of `self` is below that of `other`.
    pub(crate) fn ct_lt(&self, other: &Nat) -> Choice {
        let len = self.len.max(other.len);
        let mut borrow = 0;
        for (&a, &b) in self.limbs[..len].iter().zip(&other.limbs[..len]) {
            (_, borrow) = sbb(a, b, borrow);
        }
        Choice::from_bit(borrow as u8)
    }

    /// True when the value is zero.
    pub(crate) fn ct_is_zero(&self) -> Choice {
        ct_eq_words(&self.limbs, &[0; MAX_LIMBS])
    }

    /// Overwrites the limbs with zeros.
    pub(crate) fn wipe(&mut self) {
        zeroize(&mut self.limbs);
    }

    /// `a b + c` as a number of `len` limbs, `None` when it does not fit;
    /// only that verdict depends on the values.
    ///
    /// # Panics
    ///
    /// Panics if `len` exceeds [`MAX_LIMBS`].
    pub(crate) fn mul_add(a: &Nat, b: &Nat, c: &Nat, len: usize) -> Option<Nat> {
        assert!(len <= MAX_LIMBS, "mul_add: too many limbs");
        let mut w = [0u64; 2 * MAX_LIMBS + 1];
        for (i, &bi) in b.limbs[..b.len].iter().enumerate() {
            let mut carry = 0;
            for (wj, &aj) in w[i..i + a.len].iter_mut().zip(&a.limbs[..a.len]) {
                (*wj, carry) = mac(aj, bi, *wj, carry);
            }
            w[i + a.len] = carry;
        }
        let mut carry = 0;
        for (wi, &ci) in w.iter_mut().zip(&c.limbs[..c.len]) {
            (*wi, carry) = adc(*wi, ci, carry);
        }
        for wi in &mut w[c.len..] {
            (*wi, carry) = adc(*wi, 0, carry);
        }
        // a b + c < 2^(64 (a.len + b.len + 1)), so the last carry is zero
        let high = w[len..].iter().fold(0, |acc, &x| acc | x);
        let mut r = Nat::ZERO;
        r.len = len;
        r.limbs[..len].copy_from_slice(&w[..len]);
        zeroize(&mut w);
        if Choice::from_eq(high, 0).reveal() {
            Some(r)
        } else {
            r.wipe();
            None
        }
    }
}

impl Modulus {
    /// The limb count of the modulus.
    pub(crate) fn len(&self) -> usize {
        self.m.len
    }

    /// Overwrites the modulus and its constants with zeros.
    pub(crate) fn wipe(&mut self) {
        self.m.wipe();
        self.rr.wipe();
        zeroize(core::slice::from_mut(&mut self.m0inv));
    }

    /// `a + b mod m` for `a, b < m`.
    pub(crate) fn add_mod(&self, a: &Nat, b: &Nat) -> Nat {
        let len = self.m.len;
        let mut s = [0u64; MAX_LIMBS];
        let mut carry = 0;
        for (si, (&x, &y)) in s[..len].iter_mut().zip(a.limbs.iter().zip(&b.limbs)) {
            (*si, carry) = adc(x, y, carry);
        }
        let mut r = Nat::ZERO;
        r.sub_if_not_below(&s, carry, &self.m);
        r
    }

    /// `a - b mod m` for `a, b < m`.
    pub(crate) fn sub_mod(&self, a: &Nat, b: &Nat) -> Nat {
        let len = self.m.len;
        let mut r = Nat::ZERO;
        r.len = len;
        let mut borrow = 0;
        for (ri, (&x, &y)) in r.limbs[..len].iter_mut().zip(a.limbs.iter().zip(&b.limbs)) {
            (*ri, borrow) = sbb(x, y, borrow);
        }
        let mut plus = [0u64; MAX_LIMBS];
        let mut carry = 0;
        for (pi, (&x, &mi)) in plus[..len]
            .iter_mut()
            .zip(r.limbs.iter().zip(&self.m.limbs))
        {
            (*pi, carry) = adc(x, mi, carry);
        }
        cmov(
            Choice::from_bit(borrow as u8),
            &mut r.limbs[..len],
            &plus[..len],
        );
        r
    }

    /// `a b mod m` for `a, b < m`, through Montgomery form.
    pub(crate) fn mul_mod(&self, a: &Nat, b: &Nat) -> Nat {
        let mut am = self.mont_mul(a, &self.rr);
        let r = self.mont_mul(&am, b);
        am.wipe();
        r
    }

    /// `a mod m` for any `a`. The limbs of `a` are taken in chunks of the
    /// modulus's length from the top, `acc = acc R + chunk` in Montgomery
    /// form, so the work depends on the limb counts only.
    pub(crate) fn reduce(&self, a: &Nat) -> Nat {
        let len = self.m.len;
        let mut acc = Nat::ZERO;
        acc.len = len;
        let mut chunk = Nat::ZERO;
        chunk.len = len;
        for i in (0..a.len.div_ceil(len)).rev() {
            let lo = i * len;
            let hi = (lo + len).min(MAX_LIMBS);
            chunk.limbs = [0; MAX_LIMBS];
            chunk.limbs[..hi - lo].copy_from_slice(&a.limbs[lo..hi]);
            // acc R^2 R^-1 = acc R, the Montgomery form of acc shifted by R;
            // chunk < R and R^2 mod m < m, so chunk R^2 R^-1 = chunk R mod m
            let shifted = self.mont_mul(&acc, &self.rr);
            let mut cm = self.mont_mul(&chunk, &self.rr);
            acc = self.add_mod(&shifted, &cm);
            cm.wipe();
        }
        chunk.wipe();
        let r = self.mont_mul(&acc, &Nat::one(len));
        acc.wipe();
        r
    }

    /// `x^e mod m` for `x < m` and a secret exponent `e`, by fixed windows
    /// of [`WINDOW`] bits over all `64 e.len` bits of `e`: every window
    /// costs the same squarings and one multiplication by a table entry
    /// picked by scanning the whole table with [`cmov`].
    pub(crate) fn pow_secret(&self, x: &Nat, e: &Nat) -> Nat {
        let len = self.m.len;
        let mut table = [Nat::ZERO; 1 << WINDOW];
        table[0] = self.mont_mul(&Nat::one(len), &self.rr);
        table[1] = self.mont_mul(x, &self.rr);
        for i in 2..table.len() {
            table[i] = self.mont_mul(&table[i - 1], &table[1]);
        }
        let mut acc = table[0];
        let mut pick = Nat::ZERO;
        pick.len = len;
        for w in (0..64 * e.len / WINDOW).rev() {
            for _ in 0..WINDOW {
                acc = self.mont_mul(&acc, &acc);
            }
            let bit = w * WINDOW;
            let digit = (e.limbs[bit / 64] >> (bit % 64)) & ((1 << WINDOW) - 1);
            for (i, entry) in table.iter().enumerate() {
                cmov(
                    Choice::from_eq(i as u64, digit),
                    &mut pick.limbs[..len],
                    &entry.limbs[..len],
                );
            }
            acc = self.mont_mul(&acc, &pick);
        }
        let r = self.mont_mul(&acc, &Nat::one(len));
        for t in &mut table {
            t.wipe();
        }
        pick.wipe();
        acc.wipe();
        r
    }
}

#[cfg(test)]
#[path = "secret_tests.rs"]
mod tests;
