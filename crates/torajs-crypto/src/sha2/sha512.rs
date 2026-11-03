#![forbid(unsafe_code)]

use core::fmt;

use crate::ct::zeroize::zeroize;
use crate::digest::{Digest, sealed};

mod rounds;

use rounds::compress;

const BLOCK_LEN: usize = 128;

/// SHA-512 initial hash value (FIPS 180-4 §5.3.5): square roots of the
/// first 8 primes.
const H512: [u64; 8] = [
    0x6a09e667f3bcc908,
    0xbb67ae8584caa73b,
    0x3c6ef372fe94f82b,
    0xa54ff53a5f1d36f1,
    0x510e527fade682d1,
    0x9b05688c2b3e6c1f,
    0x1f83d9abfb41bd6b,
    0x5be0cd19137e2179,
];

/// SHA-384 initial hash value (FIPS 180-4 §5.3.4): square roots of the
/// 9th through 16th primes.
const H384: [u64; 8] = [
    0xcbbb9d5dc1059ed8,
    0x629a292a367cd507,
    0x9159015a3070dd17,
    0x152fecd8f70e5939,
    0x67332667ffc00b31,
    0x8eb44a8768581511,
    0xdb0c2e0d64f98fa7,
    0x47b5481dbefa4fa4,
];

/// The SHA-512 state; SHA-384 is the same computation with another initial
/// value and a truncated output.
#[derive(Clone)]
struct Core {
    h: [u64; 8],
    buf: [u8; BLOCK_LEN],
    buf_len: usize,
    total_len: u128,
}

impl Core {
    const fn new(h: [u64; 8]) -> Core {
        Core {
            h,
            buf: [0; BLOCK_LEN],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u128);
        if self.buf_len > 0 {
            let take = (BLOCK_LEN - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len < BLOCK_LEN {
                return;
            }
            compress(&mut self.h, core::slice::from_ref(&self.buf));
            self.buf_len = 0;
        }
        let (full, rest) = data.as_chunks::<BLOCK_LEN>();
        compress(&mut self.h, full);
        self.buf[..rest.len()].copy_from_slice(rest);
        self.buf_len = rest.len();
    }

    /// FIPS 180-4 §5.1.2 padding: 0x80, zeros up to 112 mod 128, then the
    /// length in bits as a big-endian u128. Writes the first `out.len()`
    /// bytes of the big-endian state and wipes the state.
    fn finish_into(&mut self, out: &mut [u8]) {
        let mut tail = [0u8; 2 * BLOCK_LEN];
        let rest = self.buf_len;
        tail[..rest].copy_from_slice(&self.buf[..rest]);
        tail[rest] = 0x80;
        let n = if rest < 112 { BLOCK_LEN } else { 2 * BLOCK_LEN };
        tail[n - 16..n].copy_from_slice(&self.total_len.wrapping_mul(8).to_be_bytes());
        compress(&mut self.h, tail[..n].as_chunks::<BLOCK_LEN>().0);
        zeroize(&mut tail);
        let mut full = [0u8; 64];
        for (dst, word) in full.as_chunks_mut::<8>().0.iter_mut().zip(self.h) {
            *dst = word.to_be_bytes();
        }
        out.copy_from_slice(&full[..out.len()]);
        zeroize(&mut full);
        self.wipe();
    }

    fn wipe(&mut self) {
        zeroize(&mut self.h);
        zeroize(&mut self.buf);
    }
}

macro_rules! sha512_family {
    ($name:ident, $iv:expr, $len:expr, $oid_last:expr, $oneshot:ident, $doc:literal, $abc:literal) => {
        #[doc = concat!("Streaming ", $doc, ".")]
        ///
        /// The inherent `new`, `update`, `chain` and `finish` are the
        /// [`Digest`] methods, callable without importing the trait.
        ///
        /// ```
        #[doc = concat!("use torajs_crypto::sha2::{", stringify!($name), ", ", stringify!($oneshot), "};")]
        ///
        #[doc = concat!("let d = ", stringify!($name), "::new().chain(b\"ab\").chain(b\"c\").finish();")]
        #[doc = concat!("assert_eq!(d, ", stringify!($oneshot), "(b\"abc\"));")]
        /// ```
        #[derive(Clone)]
        pub struct $name(Core);

        impl $name {
            /// Starts a new hash computation ([`Digest::new`]).
            #[must_use]
            pub const fn new() -> Self {
                $name(Core::new($iv))
            }

            /// Absorbs `data` ([`Digest::update`]).
            pub fn update(&mut self, data: &[u8]) {
                <Self as Digest>::update(self, data);
            }

            /// Absorbs `data` and returns the state, for call chains
            /// ([`Digest::chain`]).
            #[must_use]
            pub fn chain(self, data: &[u8]) -> Self {
                <Self as Digest>::chain(self, data)
            }

            /// Pads the message and returns the digest ([`Digest::finish`]).
            #[must_use]
            pub fn finish(self) -> [u8; $len] {
                <Self as Digest>::finish(self)
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(stringify!($name))
            }
        }

        impl sealed::Sealed for $name {
            const OID: &'static [u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, $oid_last];

            fn wipe(&mut self) {
                self.0.wipe();
            }
        }

        impl Digest for $name {
            const OUTPUT_LEN: usize = $len;
            const BLOCK_LEN: usize = BLOCK_LEN;
            type Output = [u8; $len];

            fn zero_output() -> Self::Output {
                [0; $len]
            }

            fn new() -> Self {
                Self::default()
            }

            fn update(&mut self, data: &[u8]) {
                self.0.update(data);
            }

            fn finish(mut self) -> Self::Output {
                let mut out = [0u8; $len];
                self.0.finish_into(&mut out);
                out
            }
        }

        #[doc = concat!("Hashes `bytes` with ", $doc, " in one call.")]
        ///
        /// ```
        #[doc = concat!("let d = torajs_crypto::sha2::", stringify!($oneshot), "(b\"abc\");")]
        #[doc = concat!("assert_eq!(d[..4], ", $abc, ");")]
        /// ```
        #[must_use]
        pub fn $oneshot(bytes: &[u8]) -> [u8; $len] {
            $name::digest(bytes)
        }
    };
}

// 2.16.840.1.101.3.4.2.3 and .2
sha512_family!(
    Sha512,
    H512,
    64,
    0x03,
    sha512,
    "SHA-512",
    "[0xdd, 0xaf, 0x35, 0xa1]"
);
sha512_family!(
    Sha384,
    H384,
    48,
    0x02,
    sha384,
    "SHA-384",
    "[0xcb, 0x00, 0x75, 0x3f]"
);

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::String;
    use std::vec;
    use std::vec::Vec;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| std::format!("{b:02x}")).collect()
    }

    fn both<D: Digest>(input: &[u8]) -> String {
        let one = D::digest(input);
        let mut st = D::new();
        for piece in input.chunks(53) {
            st.update(piece);
        }
        assert_eq!(st.finish(), one, "streaming disagrees with one-shot");
        hex(one.as_ref())
    }

    const MSG_896: &[u8] = b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";

    /// FIPS 180-4 examples (NIST CSRC "Examples with intermediate values").
    #[test]
    fn fips_examples_sha512() {
        assert_eq!(
            both::<Sha512>(b"abc"),
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        );
        assert_eq!(
            both::<Sha512>(MSG_896),
            "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909"
        );
        assert_eq!(
            both::<Sha512>(&vec![b'a'; 1_000_000]),
            "e718483d0ce769644e2e42c7bc15b4638e1f98b13b2044285632a803afa973ebde0ff244877ea60a4cb0432ce577c31beb009c5c2c49aa2e4eadb217ad8cc09b"
        );
        assert_eq!(
            both::<Sha512>(b""),
            "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e"
        );
    }

    #[test]
    fn fips_examples_sha384() {
        assert_eq!(
            both::<Sha384>(b"abc"),
            "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7"
        );
        assert_eq!(
            both::<Sha384>(MSG_896),
            "09330c33f71147e83d192fc782cd1b4753111b173b3b05d22fa08086e3b0f712fcc7c71a557e2db966c3e9fa91746039"
        );
        assert_eq!(
            both::<Sha384>(&vec![b'a'; 1_000_000]),
            "9d0e1809716474cb086e834e310a4a1ced149e9c00f248527972cec5704c2a5b07b8b3dc38ecc4ebae97ddd87f3d8985"
        );
        assert_eq!(
            both::<Sha384>(b""),
            "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b"
        );
    }

    #[test]
    fn padding_boundaries_and_split_points() {
        let msg: Vec<u8> = (0..400u32).map(|i| (i * 13 + 1) as u8).collect();
        for len in [111, 112, 127, 128, 129, 239, 240, 256] {
            let want = sha512(&msg[..len]);
            for cut in 0..=len {
                let got = Sha512::new()
                    .chain(&msg[..cut])
                    .chain(&msg[cut..len])
                    .finish();
                assert_eq!(got, want, "len {len} cut {cut}");
            }
        }
    }

    #[test]
    fn debug_prints_type_name_only() {
        assert_eq!(std::format!("{:?}", Sha384::new().chain(b"x")), "Sha384");
    }
}
