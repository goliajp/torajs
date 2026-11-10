//! The positional searches: `startsWith` / `endsWith` / `indexOf` /
//! `includes` / `lastIndexOf`, each in its `_from` shape (the compiler
//! passes the position a 1-argument call defaults to).

use torajs_str::lookup_from::{
    ends_with_from_impl, includes_from_impl, index_of_from_impl, last_index_of_from_impl,
    starts_with_from_impl,
};

use crate::ViewArg;

/// `__torajs_str_starts_with_from` where either operand may be a view.
///
/// # Safety
/// Both pointers are live Str or Substr cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_starts_with_from_v(
    s: *const u8,
    sub: *const u8,
    pos: i64,
) -> i64 {
    unsafe { starts_with_from_impl::<ViewArg>(s, sub, pos) }
}

/// `__torajs_str_ends_with_from` where either operand may be a view.
///
/// # Safety
/// Both pointers are live Str or Substr cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_ends_with_from_v(
    s: *const u8,
    sub: *const u8,
    end: i64,
) -> i64 {
    unsafe { ends_with_from_impl::<ViewArg>(s, sub, end) }
}

/// `__torajs_str_index_of_from` where either operand may be a view.
///
/// # Safety
/// Both pointers are live Str or Substr cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_index_of_from_v(
    s: *const u8,
    sub: *const u8,
    from: i64,
) -> i64 {
    unsafe { index_of_from_impl::<ViewArg>(s, sub, from) }
}

/// `__torajs_str_includes_from` where either operand may be a view.
///
/// # Safety
/// Both pointers are live Str or Substr cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_includes_from_v(
    s: *const u8,
    sub: *const u8,
    from: i64,
) -> i64 {
    unsafe { includes_from_impl::<ViewArg>(s, sub, from) }
}

/// `__torajs_str_last_index_of_from` where either operand may be a view.
///
/// # Safety
/// Both pointers are live Str or Substr cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_last_index_of_from_v(
    s: *const u8,
    sub: *const u8,
    from: i64,
) -> i64 {
    unsafe { last_index_of_from_impl::<ViewArg>(s, sub, from) }
}
