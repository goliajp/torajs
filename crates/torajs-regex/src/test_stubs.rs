//! Cross-tier extern "C" stubs for cargo unit tests — real symbols
//! live in sibling staticlibs (torajs-rc, torajs-str, torajs-arr,
//! torajs-dynobj, torajs-throw) at `tr build` link time. cargo test
//! for torajs-regex doesn't link those, so panicking stubs keep the
//! test binary linking clean. Same pattern as torajs-promise /
//! torajs-cycle / torajs-weak / torajs-collections test stubs.

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_rc_dec(_p: *mut core::ffi::c_void) -> i32 {
    panic!("torajs-regex test stub: __torajs_rc_dec should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_rc_inc(_p: *mut core::ffi::c_void) {
    panic!("torajs-regex test stub: __torajs_rc_inc should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_slice(_s: *const u8, _start: i64, _end: i64) -> *mut u8 {
    panic!("torajs-regex test stub: __torajs_str_slice should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_cycle_buffer(_p: *mut core::ffi::c_void) {
    panic!("torajs-regex test stub: __torajs_cycle_buffer should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_cycle_unbuffer(_p: *mut core::ffi::c_void) {
    panic!("torajs-regex test stub: __torajs_cycle_unbuffer should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_subclass_drop_entry(_p: *mut core::ffi::c_void) {
    panic!(
        "torajs-regex test stub: __torajs_subclass_drop_entry should not be called from cargo test"
    );
}

// RFC 20260730 blade 2 — subclass mint/super kernel dep stubs
// (torajs-meta registry + torajs-anyvalue NaN-box faces).
/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_subclass_register(_c: *mut core::ffi::c_void, _t: i64, _p: u64) {
    panic!("torajs-regex test stub: __torajs_subclass_register");
}
/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proto_cell_raw(_t: i64) -> u64 {
    panic!("torajs-regex test stub: __torajs_proto_cell_raw");
}
/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_box_from_pair(_tag: i64, _value: i64) -> u64 {
    panic!("torajs-regex test stub: __torajs_anyv_box_from_pair");
}
/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_cell_ptr(_v: u64) -> i64 {
    panic!("torajs-regex test stub: __torajs_anyv_cell_ptr");
}
/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_unbox_value(_v: u64) -> i64 {
    panic!("torajs-regex test stub: __torajs_anyv_unbox_value");
}
/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_to_str(_v: u64) -> *mut core::ffi::c_void {
    panic!("torajs-regex test stub: __torajs_anyv_to_str");
}
/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_unbox_tag(_v: u64) -> i64 {
    panic!("torajs-regex test stub: __torajs_anyv_unbox_tag");
}
/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_check() -> i64 {
    panic!("torajs-regex test stub: __torajs_throw_check");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_mark_null_proto(_obj: *mut core::ffi::c_void) {
    panic!(
        "torajs-regex test stub: __torajs_dynobj_mark_null_proto should not be called from cargo test"
    );
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_alloc_pooled(_len: u64) -> *mut u8 {
    panic!(
        "torajs-regex test stub: __torajs_str_alloc_pooled should not be called from cargo test"
    );
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_drop(_s: *mut core::ffi::c_void) {
    panic!("torajs-regex test stub: __torajs_str_drop should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_alloc(_cap: u64) -> *mut core::ffi::c_void {
    panic!("torajs-regex test stub: __torajs_arr_alloc should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_push(
    _arr: *mut core::ffi::c_void,
    _val: i64,
) -> *mut core::ffi::c_void {
    panic!("torajs-regex test stub: __torajs_arr_push should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_alloc_any(_cap: u64) -> *mut core::ffi::c_void {
    panic!("torajs-regex test stub: __torajs_arr_alloc_any should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_push_any(
    _arr: *mut core::ffi::c_void,
    _tag: u64,
    _value: u64,
) -> *mut core::ffi::c_void {
    panic!("torajs-regex test stub: __torajs_arr_push_any should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_alloc() -> *mut core::ffi::c_void {
    panic!("torajs-regex test stub: __torajs_dynobj_alloc should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_set(
    _obj_slot: *mut *mut core::ffi::c_void,
    _key: *mut core::ffi::c_void,
    _tag: u64,
    _value: u64,
) {
    panic!("torajs-regex test stub: __torajs_dynobj_set should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arrprops_set(
    _arr_ptr: *mut core::ffi::c_void,
    _key: *mut core::ffi::c_void,
    _tag: i64,
    _value: i64,
) {
    panic!("torajs-regex test stub: __torajs_arrprops_set should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_type_error(_msg: *const u8) {
    panic!(
        "torajs-regex test stub: __torajs_throw_type_error should not be called from cargo test"
    );
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_syntax_error(_msg: *const u8) {
    panic!(
        "torajs-regex test stub: __torajs_throw_syntax_error should not be called from cargo test"
    );
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_too_long() -> *mut u8 {
    panic!("torajs-regex test stub: __torajs_str_too_long should not be called from cargo test");
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_regex_last_index_boxed_num(_v: u64) -> f64 {
    panic!(
        "torajs-regex test stub: __torajs_regex_last_index_boxed_num should not be called from cargo test (lastIndex stays in numeric form there)"
    );
}

/// # Safety
/// Never reached: a link-time stand-in for the cargo test binary that
/// panics on call.
#[cfg(test)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_value_drop_heap(_child: *mut core::ffi::c_void) {
    panic!(
        "torajs-regex test stub: __torajs_value_drop_heap should not be called from cargo test (lastIndex stays in numeric form there)"
    );
}
