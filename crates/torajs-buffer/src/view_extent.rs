//! How an ArrayBuffer view's length is decided, for the injected
//! `structuredClone` (HTML §2.7.3 serializes a view's `[[ArrayLength]]`
//! or `[[ByteLength]]` as `auto` when it tracks its buffer, and throws
//! a DataCloneError for a view out of bounds). Nothing a program can
//! read tells a length-tracking view from a fixed one that happens to
//! have the same length, so the clone asks the cell.

use torajs_anyvalue::nanbox::{AnyValue, as_void_ptr};

use crate::{dataview, typedarray};

/// The view's length tracks its buffer.
const TRACKS: i64 = 1;
/// The view has a length of its own.
const FIXED: i64 = 0;
/// The view is out of bounds, or its buffer is detached.
const OUT_OF_BOUNDS: i64 = -1;
/// The value is no typed array and no DataView.
const NO_VIEW: i64 = -2;

/// [`TRACKS`], [`FIXED`], [`OUT_OF_BOUNDS`] or [`NO_VIEW`] for `av`.
///
/// # Safety
/// `av` is a live AnyValue (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_view_extent(av: AnyValue) -> i64 {
    let ptr = as_void_ptr(av);
    let (in_bounds, stored, auto) = if typedarray::is_typedarray(av) {
        let stored = unsafe { typedarray::array_len_of(ptr) };
        let in_bounds = unsafe { typedarray::resolve(ptr) }.is_some();
        (in_bounds, stored, typedarray::AUTO_LENGTH)
    } else if dataview::is_dataview(av) {
        let stored = unsafe { dataview::stored_byte_len(ptr) };
        let in_bounds = unsafe { dataview::resolve(ptr) }.is_some();
        (in_bounds, stored, dataview::AUTO_LENGTH)
    } else {
        return NO_VIEW;
    };
    match (in_bounds, stored == auto) {
        (false, _) => OUT_OF_BOUNDS,
        (true, true) => TRACKS,
        (true, false) => FIXED,
    }
}
