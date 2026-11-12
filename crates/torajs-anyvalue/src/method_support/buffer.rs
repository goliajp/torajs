//! The ArrayBuffer and DataView method-id tables of
//! [`crate::method_support`].

use torajs_rc::any_method_buffer::{
    ANY_METHOD_SLICE_TO_IMMUTABLE, ANY_METHOD_TRANSFER_TO_IMMUTABLE,
};
use torajs_rc::{
    ANY_METHOD_RESIZE, ANY_METHOD_SLICE, ANY_METHOD_TRANSFER, ANY_METHOD_TRANSFER_TO_FIXED_LENGTH,
};

/// §25.3.4 `DataView.prototype`'s own methods — exactly the set
/// `method_call_buffer_dataview::dataview_method` resolves.
pub(crate) fn dataview_supports(mid: i64) -> bool {
    crate::method_call_buffer_dataview::dataview_mid(mid).is_some()
}

/// §25.1.6 `ArrayBuffer.prototype`'s own methods (RFC
/// 20260823-typedarray-substrate). The accessors (`byteLength`,
/// `maxByteLength`, `resizable`, `detached`, `immutable`) are getters, not
/// methods, and answer through the member-read face instead.
pub(crate) fn arraybuffer_supports(mid: i64) -> bool {
    matches!(
        mid,
        ANY_METHOD_SLICE
            | ANY_METHOD_RESIZE
            | ANY_METHOD_TRANSFER
            | ANY_METHOD_TRANSFER_TO_FIXED_LENGTH
            | ANY_METHOD_TRANSFER_TO_IMMUTABLE
            | ANY_METHOD_SLICE_TO_IMMUTABLE
    )
}
