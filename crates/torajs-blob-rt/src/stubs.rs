//! The kernels the hook calls, for the unit tests, which link no
//! runtime and never reach them.

use core::ffi::c_void;

use super::{Body, FieldInfo};

pub(super) unsafe extern "C" fn __torajs_struct_inspect_hook_add(
    _class_tag: u32,
    _body: Body,
    _cut: *const u8,
    _cut_len: usize,
) {
    panic!("torajs-blob-rt test stub: __torajs_struct_inspect_hook_add");
}

pub(super) unsafe extern "C" fn __torajs_struct_layout_lookup(_class_tag: u32) -> *const c_void {
    panic!("torajs-blob-rt test stub: __torajs_struct_layout_lookup");
}

pub(super) unsafe extern "C" fn __torajs_struct_field_info(
    _layout: *const c_void,
    _idx: u32,
) -> FieldInfo {
    panic!("torajs-blob-rt test stub: __torajs_struct_field_info");
}

pub(super) unsafe extern "C" fn __torajs_typedarray_length(_av: u64) -> i64 {
    panic!("torajs-blob-rt test stub: __torajs_typedarray_length");
}

pub(super) unsafe extern "C" fn __torajs_anyv_to_number(_v: u64) -> f64 {
    panic!("torajs-blob-rt test stub: __torajs_anyv_to_number");
}

pub(super) unsafe extern "C" fn __torajs_anyv_box_from_pair(_tag: i64, _value: i64) -> u64 {
    panic!("torajs-blob-rt test stub: __torajs_anyv_box_from_pair");
}

pub(super) unsafe extern "C" fn __torajs_str_wtf8_into(
    _s: *const u8,
    _buf: *mut u8,
    _cap: u32,
) -> u32 {
    panic!("torajs-blob-rt test stub: __torajs_str_wtf8_into");
}

pub(super) unsafe extern "C" fn __torajs_io_write_out(_buf: *const u8, _len: u64) {
    panic!("torajs-blob-rt test stub: __torajs_io_write_out");
}
