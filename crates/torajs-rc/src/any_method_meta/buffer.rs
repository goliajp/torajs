//! The buffer families' rows of [`super::any_method_meta`].

use super::iter_method_meta;
use crate::any_method::*;

/// §25.1.6 / §23.2.3 rows — the ArrayBuffer and TypedArray
/// prototypes' own names. Extracted family; a miss falls through to
/// [`iter_method_meta`], so the parent's `None` is unchanged.
pub(super) fn buffer_method_meta(mid: i64) -> Option<(&'static str, u32)> {
    use crate::any_method_buffer::{ANY_METHOD_DV_GET_INT8, ANY_METHOD_DV_SET_BIGUINT64};
    // §25.3.4 — the DataView pairs are consecutive, get before set:
    // `getX(byteOffset [, littleEndian])` has length 1,
    // `setX(byteOffset, value [, littleEndian])` length 2.
    if (ANY_METHOD_DV_GET_INT8..=ANY_METHOD_DV_SET_BIGUINT64).contains(&mid) {
        const NAMES: [&str; 22] = [
            "getInt8",
            "setInt8",
            "getUint8",
            "setUint8",
            "getInt16",
            "setInt16",
            "getUint16",
            "setUint16",
            "getInt32",
            "setInt32",
            "getUint32",
            "setUint32",
            "getFloat16",
            "setFloat16",
            "getFloat32",
            "setFloat32",
            "getFloat64",
            "setFloat64",
            "getBigInt64",
            "setBigInt64",
            "getBigUint64",
            "setBigUint64",
        ];
        let k = (mid - ANY_METHOD_DV_GET_INT8) as usize;
        return Some((NAMES[k], 1 + (k % 2) as u32));
    }
    Some(match mid {
        ANY_METHOD_RESIZE => ("resize", 1),
        ANY_METHOD_SUBARRAY => ("subarray", 2),
        ANY_METHOD_TRANSFER => ("transfer", 0),
        ANY_METHOD_TRANSFER_TO_FIXED_LENGTH => ("transferToFixedLength", 0),
        ANY_METHOD_TRANSFER_TO_IMMUTABLE => ("transferToImmutable", 0),
        ANY_METHOD_SLICE_TO_IMMUTABLE => ("sliceToImmutable", 2),
        ANY_METHOD_TO_BASE64 => ("toBase64", 0),
        ANY_METHOD_TO_HEX => ("toHex", 0),
        ANY_METHOD_SET_FROM_BASE64 => ("setFromBase64", 1),
        ANY_METHOD_SET_FROM_HEX => ("setFromHex", 1),
        // §23.2.3.1 / .2 / .3 / .21 — the %TypedArray%.prototype
        // accessors (the `get size` posture: spec getter name, never
        // interns back).
        crate::any_method_buffer::ANY_METHOD_GET_TA_BUFFER => ("get buffer", 0),
        crate::any_method_buffer::ANY_METHOD_GET_TA_BYTE_LENGTH => ("get byteLength", 0),
        crate::any_method_buffer::ANY_METHOD_GET_TA_BYTE_OFFSET => ("get byteOffset", 0),
        crate::any_method_buffer::ANY_METHOD_GET_TA_LENGTH => ("get length", 0),
        crate::any_method_buffer::ANY_METHOD_GET_AB_BYTE_LENGTH => ("get byteLength", 0),
        crate::any_method_buffer::ANY_METHOD_GET_AB_MAX_BYTE_LENGTH => ("get maxByteLength", 0),
        crate::any_method_buffer::ANY_METHOD_GET_AB_DETACHED => ("get detached", 0),
        crate::any_method_buffer::ANY_METHOD_GET_AB_IMMUTABLE => ("get immutable", 0),
        crate::any_method_buffer::ANY_METHOD_GET_DV_BUFFER => ("get buffer", 0),
        crate::any_method_buffer::ANY_METHOD_GET_DV_BYTE_LENGTH => ("get byteLength", 0),
        crate::any_method_buffer::ANY_METHOD_GET_DV_BYTE_OFFSET => ("get byteOffset", 0),
        _ => return iter_method_meta(mid),
    })
}
