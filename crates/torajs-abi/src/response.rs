//! Layout of a `fetch` `Response`: a [`Tag::Response`](crate::Tag::Response)
//! cell holding the HTTP status and the body string.
//!
//! ```text
//! +0   heap header
//! +8   status, i64
//! +16  body, *Str (owned)
//! ```

/// `status`, the HTTP status code as an i64.
pub const STATUS_OFF: usize = 8;

/// `body`, the owned body Str.
pub const BODY_OFF: usize = 16;

/// Size of the whole cell.
pub const SIZE: usize = 24;
