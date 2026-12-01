//! The twin table's rows, and the twin a handler pointer names.

use core::ffi::c_void;

use super::{BOXED_ENTRY_OFF, CAP0_OFF, table};

/// What a twin-table row says about a handler pointer.
enum Row {
    /// The handler's adapter.
    Entry(usize),
    /// A bits-ABI wrap whose capture 0 is the real handler, a closure.
    Wrap,
}

/// The row naming code address `code`, if the module lists one.
unsafe fn row(code: usize) -> Option<Row> {
    unsafe {
        let base = table();
        let at = base as usize;
        let mut p = base.add(1);
        loop {
            let key = *p;
            if key == 0 {
                return None;
            }
            if at.wrapping_add(key as usize) == code {
                let twin = *p.add(1);
                return Some(if twin == key {
                    Row::Wrap
                } else {
                    Row::Entry(at.wrapping_add(twin as usize))
                });
            }
            p = p.add(2);
        }
    }
}

/// The env and adapter a handler's twin call takes: `cb` is a closure
/// cell when `closure`, else a bare fn.
pub(super) unsafe fn twin_of(cb: *mut c_void, closure: bool) -> Option<(*mut c_void, usize)> {
    unsafe {
        if !closure {
            return match row(cb as usize)? {
                Row::Entry(e) => Some((core::ptr::null_mut(), e)),
                Row::Wrap => None,
            };
        }
        let at = (cb as *const u8).add(BOXED_ENTRY_OFF) as *const usize;
        if *at != 0 {
            return Some((cb, *at));
        }
        match row(crate::closure_abi::fn_ptr(cb) as usize)? {
            Row::Entry(e) => Some((cb, e)),
            Row::Wrap => twin_of(
                *((cb as *const u8).add(CAP0_OFF) as *const *mut c_void),
                true,
            ),
        }
    }
}
