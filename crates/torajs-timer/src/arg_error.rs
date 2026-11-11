//! The TypeError a timer function raises for a callback that is not
//! callable, as bun raises it: coded `ERR_INVALID_ARG_TYPE`, with a
//! message that says whether the callback was missing or not a
//! function.

use core::ffi::{CStr, c_void};

use torajs_abi::AnySlotTag;
use torajs_abi::dynobj::{
    DEFINE_FLAG_CONFIGURABLE, DEFINE_FLAG_WRITABLE, DEFINE_PRESENT_CONFIGURABLE,
    DEFINE_PRESENT_ENUMERABLE, DEFINE_PRESENT_VALUE, DEFINE_PRESENT_WRITABLE,
};

unsafe extern "C" {
    fn __torajs_throw_check() -> i64;
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    fn __torajs_throw_take_tag() -> i64;
    fn __torajs_throw_take() -> i64;
    fn __torajs_throw_set(tag: i64, value: i64);
    fn __torajs_str_alloc(bytes: *const u8, len: i64) -> *mut u8;
    fn __torajs_str_drop(p: *mut c_void);
    /// torajs-dynobj — [[DefineOwnProperty]] on any object receiver,
    /// answering 0 instead of raising on a refusal; takes the value's
    /// stake either way
    fn __torajs_dynobj_define_soft(
        obj_slot: *mut *mut c_void,
        key: *mut c_void,
        tag: u64,
        value: u64,
        flags_byte: u64,
    ) -> i64;
}

/// The setter whose callback argument was not callable.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Setter {
    Timeout,
    Interval,
    Immediate,
}

impl Setter {
    /// The message: the callback missing from the argument list
    /// (`argc` 0), or there but not a function.
    pub(crate) fn message(self, argc: i64) -> &'static CStr {
        match (self, argc > 0) {
            (Setter::Timeout, true) => c"setTimeout expects a function",
            (Setter::Interval, true) => c"setInterval expects a function",
            (Setter::Immediate, true) => c"setImmediate expects a function",
            (Setter::Timeout, false) => c"setTimeout requires 1 argument (a function)",
            (Setter::Interval, false) => c"setInterval requires 1 argument (a function)",
            (Setter::Immediate, false) => c"setImmediate requires 1 argument (a function)",
        }
    }
}

const CODE_KEY: &[u8] = b"code";
const CODE: &[u8] = b"ERR_INVALID_ARG_TYPE";

/// `code` is no own enumerable key of bun's error (`Object.keys` lists
/// nothing): a writable, configurable, non-enumerable data property.
const CODE_FLAGS: u64 = DEFINE_PRESENT_VALUE
    | DEFINE_PRESENT_WRITABLE
    | DEFINE_PRESENT_ENUMERABLE
    | DEFINE_PRESENT_CONFIGURABLE
    | DEFINE_FLAG_WRITABLE
    | DEFINE_FLAG_CONFIGURABLE;

/// Raise the TypeError of `setter` called with `argc` arguments whose
/// first is not callable, its `code` `ERR_INVALID_ARG_TYPE`. A throw
/// already pending stays the one that propagates.
///
/// # Safety
/// The torajs-throw and torajs-dynobj entries are linked.
pub(crate) unsafe fn raise_not_callable(setter: Setter, argc: i64) {
    unsafe {
        if __torajs_throw_check() != 0 {
            return;
        }
        __torajs_throw_type_error(setter.message(argc).as_ptr());
        let tag = __torajs_throw_take_tag();
        let mut err = __torajs_throw_take() as u64 as *mut c_void;
        if tag == AnySlotTag::Heap as i64 {
            let key = __torajs_str_alloc(CODE_KEY.as_ptr(), CODE_KEY.len() as i64);
            let code = __torajs_str_alloc(CODE.as_ptr(), CODE.len() as i64);
            // the define may move the object and rewrite `err`
            __torajs_dynobj_define_soft(
                &mut err,
                key as *mut c_void,
                AnySlotTag::Heap as u64,
                code as u64,
                CODE_FLAGS,
            );
            __torajs_str_drop(key as *mut c_void);
        }
        __torajs_throw_set(tag, err as i64);
    }
}
