//! Constant-time comparison, selection and wiping.
//!
//! Every comparison or selection that involves a secret goes through this
//! module. Lengths are treated as public: [`ct_eq`] returns early when the
//! two slices differ in length, never on their contents.
//!
//! ```
//! use torajs_crypto::ct::zeroize::zeroize;
//! use torajs_crypto::ct::{cmov, ct_eq, ct_select};
//!
//! let equal = ct_eq(b"secret tag", b"secret tag");
//! assert!(equal.reveal());
//!
//! // pick a value or copy a buffer without branching on the condition
//! assert_eq!(ct_select(equal, 1u32, 2u32), 1);
//! let mut dst = [0u8; 4];
//! cmov(equal, &mut dst, &[1, 2, 3, 4]);
//! assert_eq!(dst, [1, 2, 3, 4]);
//!
//! let mut key = [0x42u8; 32];
//! zeroize(&mut key);
//! assert_eq!(key, [0; 32]);
//! ```

mod choice;
pub mod zeroize;

pub(crate) use choice::ct_eq_words;
pub use choice::{Choice, Word, cmov, ct_eq, ct_select};
