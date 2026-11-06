//! Per-field Date setters over an earlier time value — the entry a
//! call site takes when an argument's ToNumber may run user code.
//!
//! §21.4.4.20-34 and annexB §B.2.3.2 read `t = [[DateValue]]` before
//! the arguments' `? ToNumber` steps and compute from that `t`, so a
//! `valueOf` that calls `setTime` on the receiver changes the stored
//! value but not the result. The caller reads `t` (via `getTime`),
//! converts the arguments, then calls here. Call sites whose
//! arguments are all primitives keep the per-setter entries in
//! [`crate::api`] / [`crate::setters_utc`], which read `t` themselves.

use core::ffi::c_void;

use crate::api::set_fields_local_at;
use crate::make_time::{make_full_year, time_clip};
use crate::setters_utc::set_fields_utc_at;
use crate::{Date, as_date_mut};

/// Low three bits of the selector: the first patched component slot
/// (0 = year … 6 = milliseconds).
pub const SET_AT_SLOT_MASK: i64 = 0b111;
/// Selector bit: the UTC family (no local-time round trip).
pub const SET_AT_UTC: i64 = 1 << 3;
/// Selector bit: annexB `setYear` (MakeFullYear on the one value).
pub const SET_AT_YEAR: i64 = 1 << 4;

/// Which setter a selector names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Setter {
    start: usize,
    utc: bool,
    annexb_year: bool,
}

impl Setter {
    fn from_selector(sel: i64) -> Self {
        Setter {
            start: (sel & SET_AT_SLOT_MASK) as usize,
            utc: sel & SET_AT_UTC != 0,
            annexb_year: sel & SET_AT_YEAR != 0,
        }
    }

    /// Patch `date` from `t` with the converted values `v` (slot
    /// `start + k` takes `v[k]` when bit k of `present` is set).
    fn apply(self, date: &mut Date, t: i64, v: [f64; 4], present: i64) -> f64 {
        // only the year family treats an invalid `t` as +0
        let nan_t_zero = self.start == 0;
        let n = 7 - self.start;
        let mut vals = v;
        if self.annexb_year {
            vals[0] = make_full_year(vals[0]);
        }
        let vals = &vals[..n.min(4)];
        if self.utc {
            set_fields_utc_at(date, t, self.start, vals, present, nan_t_zero)
        } else {
            set_fields_local_at(date, t, self.start, vals, present, nan_t_zero)
        }
    }
}

/// Run the setter `sel` names on `d_ptr` from time value `t` (a
/// `getTime` result: NaN for an invalid date). Returns the new time
/// value, NaN when invalid.
///
/// # Safety
///
/// `d_ptr` is null or a live `*Date` (exclusive borrow).
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)] // flat C ABI: four component slots + mask
pub unsafe extern "C" fn __torajs_date_set_fields_at(
    d_ptr: *mut c_void,
    t: f64,
    sel: i64,
    v0: f64,
    v1: f64,
    v2: f64,
    v3: f64,
    present: i64,
) -> f64 {
    if d_ptr.is_null() {
        return f64::NAN;
    }
    let date = unsafe { as_date_mut(d_ptr) };
    Setter::from_selector(sel).apply(date, time_clip(t), [v0, v1, v2, v3], present)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DATE_INVALID, HeapHeader, TAG_DATE};

    fn date(ms: i64) -> Date {
        Date {
            header: HeapHeader {
                refcount: 1,
                type_tag: TAG_DATE,
                flags: 0,
            },
            ms,
            props: core::ptr::null_mut(),
        }
    }

    #[test]
    fn computes_from_the_earlier_time_value() {
        // the stored value changed after `t` was read; the result follows `t`
        let mut d = date(DATE_INVALID);
        let r = Setter::from_selector(3 | SET_AT_UTC).apply(&mut d, 0, [1.0; 4], 1);
        assert_eq!(r, 3_600_000.0);
        assert_eq!(d.ms, 3_600_000);
    }

    #[test]
    fn invalid_earlier_value_returns_nan_and_keeps_the_date() {
        let mut d = date(0);
        let r = Setter::from_selector(3 | SET_AT_UTC).apply(&mut d, DATE_INVALID, [1.0; 4], 1);
        assert!(r.is_nan());
        assert_eq!(d.ms, 0);
    }

    #[test]
    fn year_family_treats_invalid_as_zero() {
        let mut d = date(5);
        let r = Setter::from_selector(SET_AT_UTC).apply(&mut d, DATE_INVALID, [1971.0; 4], 1);
        assert_eq!(r, 365.0 * 86_400_000.0);
    }

    #[test]
    fn selector_decodes() {
        let s = Setter::from_selector(6 | SET_AT_YEAR);
        assert_eq!(
            s,
            Setter {
                start: 6,
                utc: false,
                annexb_year: true
            }
        );
    }
}
