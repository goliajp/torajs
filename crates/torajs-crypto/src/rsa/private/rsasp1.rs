//! RSASP1 (RFC 8017 §5.2.1, the same computation as RSADP of §5.1.2):
//! the CRT exponentiation, blinded and checked against the public key.
#![forbid(unsafe_code)]

use super::PrivateKey;
use crate::bn::nat::Nat;
use crate::ct::zeroize::zeroize;
use crate::rand::{EntropyError, EntropySource};

/// Draws of a random value allowed before the entropy source is reported
/// as failed. An honest source exhausts them with probability below
/// `2^-128`; a broken one that keeps returning the same bytes would
/// otherwise hang the caller.
const MAX_DRAWS: usize = 128;

impl PrivateKey {
    /// RSASP1 (RFC 8017 §5.2.1) on `m < n`, blinded with a fresh random
    /// `r` (`m r^e` goes into the exponentiation, the result is multiplied
    /// by `r^-1`) and checked: the signature is returned only when
    /// `s^e mod n = m`, so a fault in the CRT computation, which would
    /// reveal a prime through `gcd(s^e - m, n)`, never leaves this
    /// function. `Ok(None)` reports that fault.
    pub(in crate::rsa) fn sign_raw(
        &self,
        m: &Nat,
        rng: &mut impl EntropySource,
    ) -> Result<Option<Nat>, EntropyError> {
        let n = &self.public.modulus;
        let e = self.public.e;
        // r^-1 = b (r b)^-1: the variable-time inversion sees only r b,
        // which is uniform and independent of r while b stays secret
        let mut tries = 0;
        let (mut r, mut r_inv) = loop {
            if tries == MAX_DRAWS {
                return Err(EntropyError);
            }
            tries += 1;
            let mut r = self.random_unit(rng)?;
            let mut b = match self.random_unit(rng) {
                Ok(b) => b,
                Err(err) => {
                    r.wipe();
                    return Err(err);
                }
            };
            let mut rb = n.mul_mod(&r, &b);
            let inv = n.inv_vartime(&rb);
            rb.wipe();
            if let Some(mut inv) = inv {
                let r_inv = n.mul_mod(&b, &inv);
                inv.wipe();
                b.wipe();
                break (r, r_inv);
            }
            r.wipe();
            b.wipe();
        };
        let mut r_e = n.pow_pub(&r, e);
        let mut blinded = n.mul_mod(m, &r_e);
        let mut s_blinded = self.crt(&blinded);
        let mut s = n.mul_mod(&s_blinded, &r_inv);
        for v in [&mut r, &mut r_inv, &mut r_e, &mut blinded, &mut s_blinded] {
            v.wipe();
        }
        if n.pow_pub(&s, e).ct_eq(m).reveal() {
            Ok(Some(s))
        } else {
            s.wipe();
            Ok(None)
        }
    }

    /// A uniform value in `[1, n - 1]` by rejection sampling: `k` random
    /// bytes with the bits above the modulus's length cleared, drawn again
    /// while zero or not below `n` (probability below one half per draw).
    /// A source that fails [`MAX_DRAWS`] draws in a row is reported as
    /// failed rather than looped on.
    fn random_unit(&self, rng: &mut impl EntropySource) -> Result<Nat, EntropyError> {
        let n = self.public.modulus.modulus();
        let k = self.modulus_len();
        let mut buf = [0u8; crate::rsa::MAX_MODULUS_BITS / 8];
        let buf = &mut buf[..k];
        let top_mask = 0xff >> (8 * k - n.bits());
        let mut result = Err(EntropyError);
        for _ in 0..MAX_DRAWS {
            if rng.fill(buf).is_err() {
                break;
            }
            buf[0] &= top_mask;
            let mut x =
                Nat::from_be_bytes_padded(buf, n.len()).expect("k bytes fit in n.len() limbs");
            if (x.ct_lt(n) & !x.ct_is_zero()).reveal() {
                result = Ok(x);
                break;
            }
            x.wipe();
        }
        zeroize(buf);
        result
    }

    /// Adds one to `dP`, or to `qInv` when `qinv`, modulo `p`: a key that
    /// passed its checks and was then corrupted.
    #[cfg(test)]
    pub(in crate::rsa) fn corrupt(&mut self, qinv: bool) {
        let target = if qinv { &mut self.qinv } else { &mut self.dp };
        *target = self.p.add_mod(target, &Nat::one(self.p.len()));
    }

    /// `c^d mod n` for `c < n` by the Chinese remainder theorem (RFC 8017
    /// §5.1.2 step 2b): `m1 = c^dP mod p`, `m2 = c^dQ mod q`,
    /// `h = qInv (m1 - m2) mod p`, `m = m2 + q h`. Not blinded.
    pub(super) fn crt(&self, c: &Nat) -> Nat {
        let (p, q) = (&self.p, &self.q);
        let mut cp = p.reduce(c);
        let mut cq = q.reduce(c);
        let mut m1 = p.pow_secret(&cp, &self.dp);
        let mut m2 = q.pow_secret(&cq, &self.dq);
        let mut m2p = p.reduce(&m2);
        let mut diff = p.sub_mod(&m1, &m2p);
        let mut h = p.mul_mod(&self.qinv, &diff);
        // m2 + q h <= q - 1 + q (p - 1) = n - 1
        let n_len = self.public.modulus.len();
        let m = Nat::mul_add(q.modulus(), &h, &m2, n_len).expect("m2 + q h is below n");
        for v in [
            &mut cp, &mut cq, &mut m1, &mut m2, &mut m2p, &mut diff, &mut h,
        ] {
            v.wipe();
        }
        m
    }
}
