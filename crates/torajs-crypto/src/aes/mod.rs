//! The AES block cipher (FIPS 197) with 128-, 192- and 256-bit keys:
//! encryption and decryption of single 16-byte blocks.
//!
//! This is the bare cipher, for callers that build a mode of operation on
//! it. Used on its own it hides little: equal plaintext blocks give equal
//! ciphertext blocks under one key, and nothing detects a modified
//! ciphertext. For authenticated encryption use [`gcm`](crate::gcm).
//!
//! The portable code is bitsliced in both directions: the S-box and its
//! inverse are a fixed Boolean circuit, and no memory access depends on
//! the key or the data.
//!
//! ```
//! use torajs_crypto::aes::{Aes256, BLOCK_LEN};
//! use torajs_crypto::cpu::CpuFeatures;
//!
//! let key = Aes256::new(&[0x42; Aes256::KEY_LEN], CpuFeatures::compile_time());
//! let mut blocks = [[1u8; BLOCK_LEN], [2; BLOCK_LEN]];
//! key.encrypt_blocks(&mut blocks);
//! key.decrypt_block(&mut blocks[1]);
//! assert_eq!(blocks[1], [2; BLOCK_LEN]);
//! ```
#[cfg(all(target_arch = "aarch64", not(torajs_crypto_portable)))]
pub(crate) mod aarch64;
mod block;
pub(crate) mod soft;
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "sse2",
    not(torajs_crypto_portable)
))]
pub(crate) mod x86_64;

pub use block::{Aes128, Aes192, Aes256};
#[cfg(all(test, target_arch = "aarch64"))]
use block::{CRYPT_SCRUB, Core, SETUP_SCRUB};
pub(crate) use soft::expand_key;

/// Block length in bytes.
pub const BLOCK_LEN: usize = 16;
pub(crate) const MAX_ROUNDS: usize = 14;
/// Expanded key words for the largest key: `4 * (MAX_ROUNDS + 1)`.
pub(crate) const MAX_WORDS: usize = 4 * (MAX_ROUNDS + 1);

#[cfg(all(test, target_arch = "aarch64"))]
mod stack_tests;
#[cfg(test)]
mod tests;
