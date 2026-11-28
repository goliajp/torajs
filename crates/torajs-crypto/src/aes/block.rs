//! The public AES key types, one per key length.
#![forbid(unsafe_code)]

use core::fmt;

#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    not(torajs_crypto_portable)
))]
use super::aarch64;
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "sse2",
    not(torajs_crypto_portable)
))]
use super::x86_64;
use super::{BLOCK_LEN, expand_key, soft};
use crate::cpu::CpuFeatures;
use crate::ct::zeroize::zeroize;
use crate::dit;

// the variants live inline in the key: the crate has no allocator to box
// the larger one with
#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
enum Engine {
    Soft(soft::Keys),
    #[cfg(all(
        target_arch = "aarch64",
        target_endian = "little",
        not(torajs_crypto_portable)
    ))]
    Arm(aarch64::Block),
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "sse2",
        not(torajs_crypto_portable)
    ))]
    X86(x86_64::Block),
}

/// A keyed AES instance shared by the three public key types.
#[derive(Clone)]
struct Core {
    engine: Engine,
    dit: dit::Mode,
}

impl Drop for Core {
    fn drop(&mut self) {
        match &mut self.engine {
            Engine::Soft(k) => k.wipe(),
            #[cfg(all(
                target_arch = "aarch64",
                target_endian = "little",
                not(torajs_crypto_portable)
            ))]
            Engine::Arm(k) => k.wipe(),
            #[cfg(all(
                target_arch = "x86_64",
                target_feature = "sse2",
                not(torajs_crypto_portable)
            ))]
            Engine::X86(k) => k.wipe(),
        }
    }
}

/// The hardware engine `cpu` vouches for, or the portable one.
#[cfg_attr(
    not(any(
        all(
            target_arch = "aarch64",
            target_endian = "little",
            not(torajs_crypto_portable)
        ),
        all(
            target_arch = "x86_64",
            target_feature = "sse2",
            not(torajs_crypto_portable)
        )
    )),
    allow(unused_variables)
)]
fn pick(words: &[u32], rounds: usize, cpu: CpuFeatures) -> Engine {
    #[cfg(all(
        target_arch = "aarch64",
        target_endian = "little",
        not(torajs_crypto_portable)
    ))]
    if let Some(k) = aarch64::Block::new(words, rounds, cpu) {
        return Engine::Arm(k);
    }
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "sse2",
        not(torajs_crypto_portable)
    ))]
    if let Some(k) = x86_64::Block::new(words, rounds, cpu) {
        return Engine::X86(k);
    }
    Engine::Soft(soft::Keys::new(&words[..4 * (rounds + 1)], rounds))
}

/// Runs the bitsliced cipher over `blocks`, four at a time. A last group
/// of one to three blocks is filled up with copies of its first block, so
/// the spare lanes compute nothing the caller's data does not already
/// determine.
fn soft_blocks<const DECRYPT: bool>(keys: &soft::Keys, blocks: &mut [[u8; BLOCK_LEN]]) {
    let run = |group: &mut [[u8; BLOCK_LEN]; 4]| {
        if DECRYPT {
            keys.decrypt4(group);
        } else {
            keys.encrypt4(group);
        }
    };
    let (groups, rest) = blocks.as_chunks_mut::<4>();
    groups.iter_mut().for_each(run);
    if let Some(first) = rest.first() {
        let mut group = [*first; 4];
        group[..rest.len()].copy_from_slice(rest);
        run(&mut group);
        rest.copy_from_slice(&group[..rest.len()]);
        zeroize(group.as_flattened_mut());
    }
}

impl Core {
    fn new(key: &[u8], cpu: CpuFeatures) -> Core {
        let dit = dit::Mode::new(cpu);
        let _dit = dit.enter();
        let (mut words, rounds) = expand_key(key);
        let engine = pick(&words, rounds, cpu);
        zeroize(&mut words);
        Core { engine, dit }
    }

    #[cfg(test)]
    pub(super) fn is_hardware(&self) -> bool {
        !matches!(self.engine, Engine::Soft(_))
    }

    fn encrypt(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
        let _dit = self.dit.enter();
        match &self.engine {
            Engine::Soft(k) => soft_blocks::<false>(k, blocks),
            #[cfg(all(
                target_arch = "aarch64",
                target_endian = "little",
                not(torajs_crypto_portable)
            ))]
            Engine::Arm(k) => k.encrypt(blocks),
            #[cfg(all(
                target_arch = "x86_64",
                target_feature = "sse2",
                not(torajs_crypto_portable)
            ))]
            Engine::X86(k) => k.encrypt(blocks),
        }
    }

    fn decrypt(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
        let _dit = self.dit.enter();
        match &self.engine {
            Engine::Soft(k) => soft_blocks::<true>(k, blocks),
            #[cfg(all(
                target_arch = "aarch64",
                target_endian = "little",
                not(torajs_crypto_portable)
            ))]
            Engine::Arm(k) => k.decrypt(blocks),
            #[cfg(all(
                target_arch = "x86_64",
                target_feature = "sse2",
                not(torajs_crypto_portable)
            ))]
            Engine::X86(k) => k.decrypt(blocks),
        }
    }
}

macro_rules! aes {
    ($name:ident, $len:literal, $bits:literal) => {
        #[doc = concat!("An AES-", $bits, " key: the block cipher itself, both directions.")]
        ///
        /// The round keys are wiped on drop; `Debug` prints the type name
        /// only. A clone holds its own copy of the key schedule, wiped
        /// when that copy drops.
        ///
        /// ```
        #[doc = concat!("use torajs_crypto::aes::", stringify!($name), ";")]
        /// use torajs_crypto::cpu::CpuFeatures;
        ///
        #[doc = concat!("let key = ", stringify!($name), "::new(&[0x42; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
        /// let mut block = *b"sixteen byte msg";
        /// key.encrypt_block(&mut block);
        /// assert_ne!(&block, b"sixteen byte msg");
        /// key.decrypt_block(&mut block);
        /// assert_eq!(&block, b"sixteen byte msg");
        /// ```
        #[derive(Clone)]
        pub struct $name(Core);

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(stringify!($name))
            }
        }

        impl $name {
            /// Key length in bytes.
            pub const KEY_LEN: usize = $len;

            #[doc = concat!("Expands a ", $bits, "-bit key. `cpu` selects the")]
            /// hardware path when it vouches for the AES instructions;
            /// [`CpuFeatures::portable`] forces the portable code.
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::aes::", stringify!($name), ";")]
            /// use torajs_crypto::cpu::CpuFeatures;
            ///
            #[doc = concat!("let hardware = ", stringify!($name), "::new(&[1; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
            #[doc = concat!("let portable = ", stringify!($name), "::new(&[1; ", stringify!($name), "::KEY_LEN], CpuFeatures::portable());")]
            /// let (mut a, mut b) = ([7u8; 16], [7u8; 16]);
            /// hardware.encrypt_block(&mut a);
            /// portable.encrypt_block(&mut b);
            /// assert_eq!(a, b);
            /// ```
            #[must_use]
            pub fn new(key: &[u8; $len], cpu: CpuFeatures) -> Self {
                $name(Core::new(key, cpu))
            }

            /// Encrypts one block in place (FIPS 197 §5.1).
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::aes::", stringify!($name), ";")]
            /// use torajs_crypto::cpu::CpuFeatures;
            ///
            #[doc = concat!("let key = ", stringify!($name), "::new(&[0; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
            /// let mut block = [0u8; 16];
            /// key.encrypt_block(&mut block);
            /// assert_ne!(block, [0; 16]);
            /// ```
            pub fn encrypt_block(&self, block: &mut [u8; BLOCK_LEN]) {
                self.0.encrypt(core::slice::from_mut(block));
            }

            /// Decrypts one block in place (FIPS 197 §5.3).
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::aes::", stringify!($name), ";")]
            /// use torajs_crypto::cpu::CpuFeatures;
            ///
            #[doc = concat!("let key = ", stringify!($name), "::new(&[0; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
            /// let mut block = [9u8; 16];
            /// key.encrypt_block(&mut block);
            /// key.decrypt_block(&mut block);
            /// assert_eq!(block, [9; 16]);
            /// ```
            pub fn decrypt_block(&self, block: &mut [u8; BLOCK_LEN]) {
                self.0.decrypt(core::slice::from_mut(block));
            }

            /// Encrypts every block of `blocks` in place, each one
            /// independently of the others. Any number of blocks is
            /// accepted, none included; the result is the same as calling
            /// [`Self::encrypt_block`] on each, and faster for more than
            /// one, since the implementations work on several blocks at a
            /// time.
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::aes::", stringify!($name), ";")]
            /// use torajs_crypto::cpu::CpuFeatures;
            ///
            #[doc = concat!("let key = ", stringify!($name), "::new(&[3; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
            /// let mut data = [0x5au8; 80];
            /// // five blocks out of a byte buffer whose length is a multiple of 16
            /// let (blocks, rest) = data.as_chunks_mut::<16>();
            /// assert!(rest.is_empty());
            /// key.encrypt_blocks(blocks);
            /// let mut one = [0x5au8; 16];
            /// key.encrypt_block(&mut one);
            /// assert!(blocks.iter().all(|b| *b == one));
            /// key.encrypt_blocks(&mut []);
            /// ```
            pub fn encrypt_blocks(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
                self.0.encrypt(blocks);
            }

            /// Decrypts every block of `blocks` in place, each one
            /// independently of the others. Any number of blocks is
            /// accepted, none included; the result is the same as calling
            /// [`Self::decrypt_block`] on each.
            ///
            /// CBC decryption is this call on a copy of the ciphertext
            /// followed by an XOR with the ciphertext shifted by one
            /// block:
            ///
            /// ```
            #[doc = concat!("use torajs_crypto::aes::", stringify!($name), ";")]
            /// use torajs_crypto::cpu::CpuFeatures;
            ///
            #[doc = concat!("let key = ", stringify!($name), "::new(&[3; ", stringify!($name), "::KEY_LEN], CpuFeatures::compile_time());")]
            /// let iv = [1u8; 16];
            /// let plain = [[0x10u8; 16], [0x20; 16], [0x30; 16]];
            ///
            /// // CBC encryption, one block after the other
            /// let mut cipher = plain;
            /// let mut prev = iv;
            /// for block in &mut cipher {
            ///     for (b, p) in block.iter_mut().zip(prev) {
            ///         *b ^= p;
            ///     }
            ///     key.encrypt_block(block);
            ///     prev = *block;
            /// }
            ///
            /// // CBC decryption, all blocks at once
            /// let mut out = cipher;
            /// key.decrypt_blocks(&mut out);
            /// let chain = core::iter::once(&iv).chain(&cipher);
            /// for (block, prev) in out.iter_mut().zip(chain) {
            ///     for (b, p) in block.iter_mut().zip(prev) {
            ///         *b ^= p;
            ///     }
            /// }
            /// assert_eq!(out, plain);
            /// ```
            pub fn decrypt_blocks(&self, blocks: &mut [[u8; BLOCK_LEN]]) {
                self.0.decrypt(blocks);
            }

            #[cfg(test)]
            pub(super) fn is_hardware(&self) -> bool {
                self.0.is_hardware()
            }
        }
    };
}

aes!(Aes128, 16, "128");
aes!(Aes192, 24, "192");
aes!(Aes256, 32, "256");
