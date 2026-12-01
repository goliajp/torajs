//! The twin table's rows, and the twin a handler pointer names.

use core::ffi::c_void;

use super::{BOXED_ENTRY_OFF, CAP0_OFF, table};

/// What a twin-table row says about a handler pointer.
#[derive(Debug, PartialEq)]
enum Row {
    /// The handler's adapter.
    Entry(usize),
    /// A bits-ABI wrap whose capture 0 is the real handler, a closure.
    Wrap,
    /// A bits-ABI wrap whose capture 0 is the real handler, a bare fn
    /// with a row of its own. Its adapter word is 0: an offset of 0
    /// names the table itself, never an adapter.
    WrapFn,
}

/// The row naming code address `code`, if the module lists one.
unsafe fn row(code: usize) -> Option<Row> {
    unsafe { row_in(table(), code) }
}

/// The row naming code address `code` in the table at `base`.
///
/// # Safety
/// `base` points at a table laid out as `__torajs_then_twins` is.
unsafe fn row_in(base: *const i64, code: usize) -> Option<Row> {
    unsafe {
        let at = base as usize;
        let mut p = base.add(1);
        loop {
            let key = *p;
            if key == 0 {
                return None;
            }
            if at.wrapping_add(key as usize) == code {
                let twin = *p.add(1);
                return Some(match twin {
                    0 => Row::WrapFn,
                    t if t == key => Row::Wrap,
                    t => Row::Entry(at.wrapping_add(t as usize)),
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
                Row::Wrap | Row::WrapFn => None,
            };
        }
        let at = (cb as *const u8).add(BOXED_ENTRY_OFF) as *const usize;
        if *at != 0 {
            return Some((cb, *at));
        }
        let cap0 = || *((cb as *const u8).add(CAP0_OFF) as *const *mut c_void);
        match row(crate::closure_abi::fn_ptr(cb) as usize)? {
            Row::Entry(e) => Some((cb, e)),
            Row::Wrap => twin_of(cap0(), true),
            Row::WrapFn => twin_of(cap0(), false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Row, row_in};

    /// A table whose rows are an adapter row, a closure wrap and a bare
    /// fn wrap, keyed by offsets from the table's own address.
    const TABLE: [i64; 8] = [8, 0x100, 0x180, 0x200, 0x200, 0x300, 0, 0];

    fn at(base: *const i64, off: usize) -> usize {
        (base as usize).wrapping_add(off)
    }

    #[test]
    fn each_row_kind_answers_by_its_adapter_word() {
        let base = TABLE.as_ptr();
        unsafe {
            assert_eq!(
                row_in(base, at(base, 0x100)),
                Some(Row::Entry(at(base, 0x180)))
            );
            assert_eq!(row_in(base, at(base, 0x200)), Some(Row::Wrap));
            assert_eq!(row_in(base, at(base, 0x300)), Some(Row::WrapFn));
        }
    }

    #[test]
    fn an_address_no_row_names_has_no_row() {
        let base = TABLE.as_ptr();
        unsafe {
            assert_eq!(row_in(base, at(base, 0x180)), None);
            assert_eq!(row_in(base, at(base, 0x400)), None);
        }
    }
}
