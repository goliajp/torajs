//! `JSON.parse` number and string token helpers, which the any-lane
//! parse (torajs-anyvalue `json_any.rs`) calls for those two tokens.
//! State is threaded through a `*int64 pos` cursor; each helper
//! advances it and returns the parsed token (or raises a
//! SyntaxError).
//!
//! | file              | fns                                       |
//! |-------------------|-------------------------------------------|
//! | `mod.rs` (this)   | shared helpers                            |
//! | `parse_float.rs`  | `__torajs_json_parse_float`               |
//! | `parse_string.rs` | `__torajs_json_parse_string`              |

pub mod parse_float;
pub mod parse_string;

pub use parse_float::__torajs_json_parse_float;
pub use parse_string::__torajs_json_parse_string;

use alloc::string::String;

use crate::layout::{STR_DATA_OFF, STR_FLAG_IS_LATIN1, STR_LEN_OFF};
use torajs_rc::HeapHeader;

unsafe extern "C" {
    fn __torajs_throw_syntax_error(msg: *const core::ffi::c_char);
    fn __torajs_throw_check() -> i64;
}

// ============================================================
// Shared helpers (pub(super) so the per-fn sibling modules can use)
// ============================================================

/// Throw a JSON.parse error: §25.5.1 step 2 makes a text that does
/// not parse a SyntaxError, raised with the message and a
/// `" at pos N"` suffix.
///
/// Only the first error is kept: raising another over a pending one
/// would replace it and strand its Error.
pub(super) fn json_throw(msg: &str, pos: i64) {
    if unsafe { __torajs_throw_check() } != 0 {
        return;
    }
    let mut buf = String::with_capacity(msg.len() + 16);
    buf.push_str(msg);
    buf.push_str(" at pos ");
    {
        use core::fmt::Write;
        let _ = write!(&mut buf, "{pos}");
    }
    buf.push('\0');
    unsafe { __torajs_throw_syntax_error(buf.as_ptr().cast()) };
}

/// Advance `*pos` past JSON whitespace (` `, `\t`, `\n`, `\r`).
pub(super) fn json_skip_ws(data: &JsonSrc, pos: &mut i64) {
    while (*pos as usize) < data.len() {
        let c = data.ascii(*pos as usize);
        if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' {
            *pos += 1;
        } else {
            break;
        }
    }
}

/// The source text of one `JSON.parse`, addressed by **code unit**.
///
/// The JSON grammar is defined over code units and every unit that
/// shapes it — braces, brackets, commas, colons, quotes, digits,
/// the three keywords, whitespace — is ASCII. So the parser indexes
/// units and compares them against byte constants; a unit above
/// ASCII matches none of them and only ever reaches string content.
///
/// Post-P11.1-S2 a Str payload is Latin-1 (one byte per unit) or
/// UTF-16 LE (two), with `length` counting units either way. Reading
/// `length` bytes and calling them the text was right only for the
/// first: a UTF-16 source handed the parser half its own payload,
/// and `JSON.parse(JSON.stringify(["中"]))` threw SyntaxError on the
/// opening bracket.
pub(super) struct JsonSrc {
    base: *const u8,
    len: usize,
    latin1: bool,
}

impl JsonSrc {
    /// Code units in the source.
    #[inline]
    pub(super) fn len(&self) -> usize {
        self.len
    }

    /// Whether the payload is one byte per unit — the numeric-token
    /// path borrows the bytes directly when it is.
    #[inline]
    pub(super) fn is_latin1(&self) -> bool {
        self.latin1
    }

    /// First payload byte, for the borrow above.
    #[inline]
    pub(super) fn base(&self) -> *const u8 {
        self.base
    }

    /// The code unit at `i`. Callers keep `i < len()`.
    #[inline]
    pub(super) fn unit(&self, i: usize) -> u16 {
        debug_assert!(i < self.len);
        unsafe {
            if self.latin1 {
                *self.base.add(i) as u16
            } else {
                u16::from_le_bytes([*self.base.add(i * 2), *self.base.add(i * 2 + 1)])
            }
        }
    }

    /// The unit at `i` when it is ASCII, else `0`. Every caller of
    /// this compares against a token byte, and NUL is not one: a raw
    /// NUL is a control character JSON forbids unescaped, and an
    /// escaped one arrives as `\u0000` through the string parser,
    /// which reads units rather than this.
    #[inline]
    pub(super) fn ascii(&self, i: usize) -> u8 {
        let u = self.unit(i);
        if u < 0x80 { u as u8 } else { 0 }
    }
}

/// View a Str pointer's payload as JSON source.
///
/// # Safety
///
/// `str_ptr` must be a live Str heap block; the view borrows it and
/// must not outlive the parse.
#[inline]
pub(super) unsafe fn json_src(str_ptr: *const u8) -> JsonSrc {
    let latin1 = unsafe { (*(str_ptr as *const HeapHeader)).flags & STR_FLAG_IS_LATIN1 != 0 };
    JsonSrc {
        base: unsafe { str_ptr.add(STR_DATA_OFF) },
        len: unsafe { (str_ptr.add(STR_LEN_OFF) as *const u32).read() } as usize,
        latin1,
    }
}
