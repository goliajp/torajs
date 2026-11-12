//! Layout of a `fetch` `Response`: a [`Tag::Response`](crate::Tag::Response)
//! cell, the one a `fetch(url)` the injection left free answers.
//!
//! ```text
//! +0   heap header
//! +8   status, i64
//! +16  body, *Str (owned)
//! +24  statusText, *Str (owned)
//! +32  url, *Str (owned)
//! +40  redirected, i64 (0 or 1)
//! +48  bodyUsed, i64 (0 or 1)
//! +56  ok, i64 (0 or 1)
//! +64  type, *Str (owned; `"default"` for every fetched response)
//! ```

use core::ffi::c_void;

use crate::nanbox::AnyValue;

/// `status`, the HTTP status code as an i64.
pub const STATUS_OFF: usize = 8;

/// `body`, the owned body Str.
pub const BODY_OFF: usize = 16;

/// `statusText`, the owned reason phrase Str.
pub const STATUS_TEXT_OFF: usize = 24;

/// `url`, the owned Str of the URL the response came from.
pub const URL_OFF: usize = 32;

/// `redirected`, a word the typed lane loads as a boolean.
pub const REDIRECTED_OFF: usize = 40;

/// `bodyUsed`, a word the body readers set.
pub const USED_OFF: usize = 48;

/// `ok`, a word: the status is in 200..=299.
pub const OK_OFF: usize = 56;

/// `type`, the owned Str of the response type.
pub const TYPE_OFF: usize = 64;

/// Size of the whole cell.
pub const SIZE: usize = 72;

/// The members of a Response cell as `torajs-fetch` answers them to the
/// any lane, which reaches them through the face `torajs-anyvalue`
/// holds; `torajs-fetch` installs it before it hands out a cell.
#[derive(Debug)]
#[repr(C)]
pub struct ResponseFace {
    /// The own member named by the WTF-8 bytes `key[..len]`, written
    /// to `out` as a borrow-shaped `(tag, value)` pair (the cell keeps
    /// the stake); false for a name the cell does not carry.
    pub member:
        unsafe extern "C" fn(cell: *mut c_void, key: *const u8, len: usize, out: *mut u64) -> bool,
    /// The method named by `name[..len]` called with no argument, its
    /// boxed result written to `out` and owned by the caller; false for
    /// a name the cell has no method for.
    pub call: unsafe extern "C" fn(
        cell: *mut c_void,
        name: *const u8,
        len: usize,
        out: *mut AnyValue,
    ) -> bool,
}
