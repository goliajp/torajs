//! What resolving a view's bytes yields: private bytes, shared bytes,
//! or the reason there are none. There are no shortcut accessors, so
//! every caller writes one arm per variant and shared bytes cannot be
//! taken for a raw pointer.

#[cfg(target_arch = "aarch64")]
use crate::bytes::SharedBytes;

/// The bytes behind a TypedArray or DataView.
#[must_use]
#[derive(Clone, Copy, Debug)]
pub enum Resolved<'a> {
    Private(PrivateSpan),
    #[cfg(target_arch = "aarch64")]
    Shared(SharedSpan<'a>),
    Unavailable(Unavailable),
    #[doc(hidden)]
    #[cfg(not(target_arch = "aarch64"))]
    _Lifetime(core::marker::PhantomData<&'a ()>),
}

/// Why a view has no bytes to access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// The buffer's data has been detached.
    Detached,
    /// The view's offset or length lies past the buffer's current end.
    OutOfBounds,
    /// The view's buffer slot holds neither kind of buffer.
    NotBuffer,
}

/// Bytes only the current thread can reach.
#[derive(Clone, Copy, Debug)]
pub struct PrivateSpan {
    pub base: *mut u8,
    pub len: i64,
}

/// Bytes of a shared block.
#[cfg(target_arch = "aarch64")]
#[derive(Clone, Copy, Debug)]
pub struct SharedSpan<'a> {
    pub bytes: SharedBytes<'a>,
    pub len: i64,
}
