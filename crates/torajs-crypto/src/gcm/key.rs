//! The SP 800-38D construction over either engine, shared by the AES-GCM
//! key types.
#![forbid(unsafe_code)]

use crate::aead::{AeadError, NONCE_LEN, TAG_LEN};
use crate::aes::{BLOCK_LEN, expand_key};
use crate::cpu::CpuFeatures;
use crate::ct::ct_eq;
use crate::ct::zeroize::zeroize;
use crate::dit;

#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    not(torajs_crypto_portable)
))]
use super::aarch64;
use super::soft;
#[cfg(all(
    target_arch = "x86_64",
    target_feature = "sse2",
    not(torajs_crypto_portable)
))]
use super::x86_64;

/// Longest plaintext: `2^39 - 256` bits (SP 800-38D §5.2.1.1).
const MAX_DATA_LEN: u64 = (1 << 36) - 32;
/// Longest AAD and IV: `2^64 - 1` bits.
const MAX_AUX_LEN: u64 = (1 << 61) - 1;

// both variants live inline in the key: the crate has no allocator to box
// the larger one with
#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
enum Engine {
    Soft(soft::Gcm),
    #[cfg(all(
        target_arch = "aarch64",
        target_endian = "little",
        not(torajs_crypto_portable)
    ))]
    Arm(aarch64::Gcm),
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "sse2",
        not(torajs_crypto_portable)
    ))]
    X86(x86_64::Gcm),
}

/// Dispatches one call to whichever engine the key was built with.
macro_rules! engine {
    ($self:expr, $e:ident => $body:expr) => {
        match &$self.engine {
            Engine::Soft($e) => $body,
            #[cfg(all(
                target_arch = "aarch64",
                target_endian = "little",
                not(torajs_crypto_portable)
            ))]
            Engine::Arm($e) => $body,
            #[cfg(all(
                target_arch = "x86_64",
                target_feature = "sse2",
                not(torajs_crypto_portable)
            ))]
            Engine::X86($e) => $body,
        }
    };
}

/// A keyed AES-GCM instance shared by the three public key types.
#[derive(Clone)]
pub(super) struct Core {
    engine: Engine,
    dit: dit::Mode,
}

impl Drop for Core {
    fn drop(&mut self) {
        match &mut self.engine {
            Engine::Soft(e) => e.wipe(),
            #[cfg(all(
                target_arch = "aarch64",
                target_endian = "little",
                not(torajs_crypto_portable)
            ))]
            Engine::Arm(e) => e.wipe(),
            #[cfg(all(
                target_arch = "x86_64",
                target_feature = "sse2",
                not(torajs_crypto_portable)
            ))]
            Engine::X86(e) => e.wipe(),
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
    if let Some(e) = aarch64::Gcm::new(words, rounds, cpu) {
        return Engine::Arm(e);
    }
    #[cfg(all(
        target_arch = "x86_64",
        target_feature = "sse2",
        not(torajs_crypto_portable)
    ))]
    if let Some(e) = x86_64::Gcm::new(words, rounds, cpu) {
        return Engine::X86(e);
    }
    Engine::Soft(soft::Gcm::new(words, rounds))
}

impl Core {
    pub(super) fn new(key: &[u8], cpu: CpuFeatures) -> Core {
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

    /// The pre-counter block `J0` (SP 800-38D §7.1 step 2).
    fn j0(&self, iv: &[u8]) -> [u8; BLOCK_LEN] {
        let mut j0 = [0u8; BLOCK_LEN];
        if iv.len() == NONCE_LEN {
            j0[..NONCE_LEN].copy_from_slice(iv);
            j0[15] = 1;
            return j0;
        }
        let mut y = [0u64; 2];
        let mut lens = [0u8; BLOCK_LEN];
        lens[8..].copy_from_slice(&(iv.len() as u64 * 8).to_be_bytes());
        engine!(self, e => {
            e.ghash(&mut y, iv);
            e.ghash(&mut y, &lens);
        });
        // a hashed J0 is a polynomial in H with known coefficients
        let j0 = soft::store(y);
        zeroize(&mut y);
        j0
    }

    /// Runs GCM over `data` and returns the tag; `SEAL` encrypts, otherwise
    /// decrypts. The hash always covers the ciphertext.
    fn crypt<const SEAL: bool>(&self, iv: &[u8], aad: &[u8], data: &mut [u8]) -> [u8; TAG_LEN] {
        let mut j0 = self.j0(iv);
        let mut prefix: [u8; 12] = j0[..12].try_into().unwrap();
        let ctr = u32::from_be_bytes(j0[12..].try_into().unwrap()).wrapping_add(1);
        let mut lens = [0u8; BLOCK_LEN];
        lens[..8].copy_from_slice(&(aad.len() as u64 * 8).to_be_bytes());
        lens[8..].copy_from_slice(&(data.len() as u64 * 8).to_be_bytes());
        let mut y = [0u64; 2];
        let mut mask = engine!(self, e => {
            e.ghash(&mut y, aad);
            if SEAL {
                e.seal(&prefix, ctr, &mut y, data);
            } else {
                e.open(&prefix, ctr, &mut y, data);
            }
            e.ghash(&mut y, &lens);
            e.encrypt_block(j0)
        });
        let mut tag = soft::store(y);
        for (t, m) in tag.iter_mut().zip(mask) {
            *t ^= m;
        }
        // the hash is a polynomial in H with public coefficients, so it
        // reveals the hash key; E_K(J0) is secret too, and so is J0 when it
        // was hashed from the IV
        zeroize(&mut y);
        zeroize(&mut mask);
        if iv.len() != NONCE_LEN {
            zeroize(&mut j0);
            zeroize(&mut prefix);
        }
        tag
    }

    /// Clears the stack below the caller's frame that an unscrubbed seal
    /// or open ran on, if the AArch64 engine did the work: what the
    /// compiler spilled there of round keys, hash powers, hash states, the
    /// tag mask and keystream can only be found by clearing the whole
    /// depth. The caller must hold none of these itself.
    #[inline(always)]
    fn scrub_stack(&self) {
        #[cfg(all(
            target_arch = "aarch64",
            target_endian = "little",
            not(torajs_crypto_portable)
        ))]
        if matches!(self.engine, Engine::Arm(_)) {
            aarch64::Gcm::scrub_stack();
        }
    }

    fn lengths_ok(iv: &[u8], aad: &[u8], data: &[u8]) -> bool {
        !iv.is_empty()
            && iv.len() as u64 <= MAX_AUX_LEN
            && aad.len() as u64 <= MAX_AUX_LEN
            && data.len() as u64 <= MAX_DATA_LEN
    }

    pub(super) fn seal(
        &self,
        iv: &[u8],
        aad: &[u8],
        in_out: &mut [u8],
    ) -> Result<[u8; TAG_LEN], AeadError> {
        let tag = self.seal_unscrubbed(iv, aad, in_out);
        self.scrub_stack();
        tag
    }

    /// [`Core::seal`] without the stack clearing. Never inlined, so that
    /// every secret it holds stays in its own frame or below, where the
    /// clearing reaches, and none in its caller's.
    #[inline(never)]
    pub(super) fn seal_unscrubbed(
        &self,
        iv: &[u8],
        aad: &[u8],
        in_out: &mut [u8],
    ) -> Result<[u8; TAG_LEN], AeadError> {
        if !Self::lengths_ok(iv, aad, in_out) {
            return Err(AeadError);
        }
        let _dit = self.dit.enter();
        Ok(self.crypt::<true>(iv, aad, in_out))
    }

    pub(super) fn open(
        &self,
        iv: &[u8],
        aad: &[u8],
        in_out: &mut [u8],
        tag: &[u8],
    ) -> Result<(), AeadError> {
        let verdict = self.open_unscrubbed(iv, aad, in_out, tag);
        self.scrub_stack();
        verdict
    }

    /// [`Core::open`] without the stack clearing, never inlined for the
    /// reason given at [`Core::seal_unscrubbed`].
    #[inline(never)]
    pub(super) fn open_unscrubbed(
        &self,
        iv: &[u8],
        aad: &[u8],
        in_out: &mut [u8],
        tag: &[u8],
    ) -> Result<(), AeadError> {
        // the caller vouches that `tag` is a length SP 800-38D allows
        debug_assert!((4..=TAG_LEN).contains(&tag.len()));
        if !Self::lengths_ok(iv, aad, in_out) {
            zeroize(in_out);
            return Err(AeadError);
        }
        let _dit = self.dit.enter();
        // decryption is fused with hashing, so the plaintext exists in the
        // buffer before the verdict; a mismatch wipes it
        let mut ours = self.crypt::<false>(iv, aad, in_out);
        let ok = ct_eq(&ours[..tag.len()], tag).reveal();
        zeroize(&mut ours);
        if ok {
            Ok(())
        } else {
            zeroize(in_out);
            Err(AeadError)
        }
    }
}
