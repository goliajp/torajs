//! Step 2 of the String.prototype methods whose pattern argument may
//! carry a user symbol method, for an any-typed string receiver: the
//! one GetMethod and Call of [`__torajs_any_str_symbol_try`], ahead of
//! the method-id switch.

use torajs_rc::{
    ANY_METHOD_MATCH, ANY_METHOD_MATCH_ALL, ANY_METHOD_REPLACE, ANY_METHOD_REPLACE_ALL,
    ANY_METHOD_SPLIT,
};

use super::{
    __torajs_any_str_symbol_try, ARGC_REPLACE_ALL, WK_MATCH, WK_MATCH_ALL, WK_REPLACE, WK_SEARCH,
    WK_SPLIT,
};
use crate::method_call_str::{reject_non_global_regex_search, str_method_switch};
use crate::nanbox::{AnyValue, VALUE_UNDEFINED};

/// Step 2 of every String.prototype method whose pattern argument
/// may carry a user symbol method (split, match, matchAll, replace,
/// replaceAll, search) for an any-typed string receiver, ahead of the
/// method-id switch so the arms keep only their step-4 lanes. matchAll
/// and replaceAll first reject a non-global RegExp (step 2.b). Answers
/// the custom method's result (undefined with a throw pending when
/// step 2.b or the custom method threw), else the method's own arm.
/// The caller only gates on the method id, so both of its exits stay
/// tail calls.
///
/// # Safety
/// `s` is a live Str cell; `argv` addresses `argc` valid AnyValues.
#[inline(never)]
pub(crate) unsafe fn str_method_step2(
    s: *mut u8,
    mid: i64,
    argv: *const u64,
    argc: i64,
) -> AnyValue {
    // «S, replaceValue» / «S, limit» take two arguments, the others
    // «S»; the callee reads `extra` only when told there are two
    let (wk_idx, n) = match mid {
        ANY_METHOD_SPLIT => (WK_SPLIT, 2),
        ANY_METHOD_MATCH => (WK_MATCH, 1),
        ANY_METHOD_MATCH_ALL => (WK_MATCH_ALL, 1),
        ANY_METHOD_REPLACE | ANY_METHOD_REPLACE_ALL => (WK_REPLACE, 2),
        // ANY_METHOD_SEARCH, the last id the caller lets through
        _ => (WK_SEARCH, 1),
    };
    if unsafe { reject_non_global_regex_search(mid, argv, argc) } {
        return VALUE_UNDEFINED;
    }
    let arg_at = |i: i64| {
        if i < argc {
            unsafe { *argv.add(i as usize) }
        } else {
            VALUE_UNDEFINED
        }
    };
    let mut out: AnyValue = VALUE_UNDEFINED;
    let n = if mid == ANY_METHOD_REPLACE_ALL {
        n | ARGC_REPLACE_ALL
    } else {
        n
    };
    let hit = unsafe {
        __torajs_any_str_symbol_try(s.cast(), arg_at(0), arg_at(1), n, wk_idx, &raw mut out)
    };
    if hit != 0 {
        return out;
    }
    unsafe { str_method_switch(s, mid, argv, argc) }
}
