//! `Tag::Date` arm of `__torajs_any_method_call`
//! (Any-method-call RFC 20260704 C4-3a) — `d.getTime()` /
//! `d.toISOString()` / `d.setFullYear(y)` where the Date crossed
//! into the `any` world.
//!
//! Mirrors the typed tier's method table
//! (`ssa_lower_call_date_methods.rs`) one id per name onto the
//! `__torajs_date_*` kernels (RFC 20260713-date-invalid-time f64
//! ABI):
//!
//! - **f64 getters** (getTime / valueOf alias / getFullYear / UTC
//!   variants / getDay / getTimezoneOffset / annexB getYear) —
//!   receiver-only call, boxed f64 result (NaN when the receiver is
//!   an invalid date).
//! - **string renderings** (toISOString / toJSON alias /
//!   toUTCString / toGMTString alias / toDateString / toString /
//!   toLocale*) — the kernel returns a fresh +1 Str; the box
//!   transfers that ownership out. An invalid receiver makes
//!   toISOString/toJSON record a pending RangeError which the
//!   any-call site's `emit_throw_check` propagates.
//! - **setters** — arguments decode through `anyv_to_number` (ms
//!   values stay exact: f64 holds integers to 2^53); per-field
//!   setters (setFullYear 3 / setMonth 2 / setDate 1 / setHours 4 /
//!   setMinutes 3 / setSeconds 2 / setMilliseconds 1) carry a
//!   trailing present-bitmask exactly like the typed lowering —
//!   a supplied-but-undefined arg is NaN + present (ToNumber
//!   semantics, invalidates the date), a missing trailing arg keeps
//!   the current component, and the mandatory first arg is always
//!   present (missing ≡ undefined ≡ NaN). The boxed f64 return is
//!   the new time value or NaN (ES §21.4.4.20-27). They all call
//!   `__torajs_date_set_fields_at` with the time value read before
//!   the arguments decode (a valueOf may change the date).

use core::ffi::c_void;

use torajs_rc::{
    ANY_METHOD_GET_DATE, ANY_METHOD_GET_DAY, ANY_METHOD_GET_FULL_YEAR, ANY_METHOD_GET_HOURS,
    ANY_METHOD_GET_MILLISECONDS, ANY_METHOD_GET_MINUTES, ANY_METHOD_GET_MONTH,
    ANY_METHOD_GET_SECONDS, ANY_METHOD_GET_TIME, ANY_METHOD_GET_TIMEZONE_OFFSET,
    ANY_METHOD_GET_UTC_DATE, ANY_METHOD_GET_UTC_DAY, ANY_METHOD_GET_UTC_FULL_YEAR,
    ANY_METHOD_GET_UTC_HOURS, ANY_METHOD_GET_UTC_MILLISECONDS, ANY_METHOD_GET_UTC_MINUTES,
    ANY_METHOD_GET_UTC_MONTH, ANY_METHOD_GET_UTC_SECONDS, ANY_METHOD_GET_YEAR, ANY_METHOD_SET_DATE,
    ANY_METHOD_SET_FULL_YEAR, ANY_METHOD_SET_HOURS, ANY_METHOD_SET_MILLISECONDS,
    ANY_METHOD_SET_MINUTES, ANY_METHOD_SET_MONTH, ANY_METHOD_SET_SECONDS, ANY_METHOD_SET_TIME,
    ANY_METHOD_SET_UTC_DATE, ANY_METHOD_SET_UTC_FULL_YEAR, ANY_METHOD_SET_UTC_HOURS,
    ANY_METHOD_SET_UTC_MILLISECONDS, ANY_METHOD_SET_UTC_MINUTES, ANY_METHOD_SET_UTC_MONTH,
    ANY_METHOD_SET_UTC_SECONDS, ANY_METHOD_SET_YEAR, ANY_METHOD_TO_DATE_STRING,
    ANY_METHOD_TO_GMT_STRING, ANY_METHOD_TO_ISO_STRING, ANY_METHOD_TO_JSON, ANY_METHOD_TO_STRING,
    ANY_METHOD_TO_TIME_STRING, ANY_METHOD_TO_UTC_STRING, ANY_METHOD_VALUE_OF,
};

use crate::method_call::method_no_such;
use crate::nanbox::AnyValue;
use crate::nanbox_encode::{__torajs_anyv_box_f64, __torajs_anyv_box_from_pair};
use crate::nanbox_ffi::__torajs_anyv_to_number;

unsafe extern "C" {
    fn __torajs_throw_check() -> i64;
    fn __torajs_date_get_time(d: *const c_void) -> f64;
    fn __torajs_date_get_year(d: *const c_void) -> f64;
    fn __torajs_date_get_full_year(d: *const c_void) -> f64;
    fn __torajs_date_get_month(d: *const c_void) -> f64;
    fn __torajs_date_get_date(d: *const c_void) -> f64;
    fn __torajs_date_get_hours(d: *const c_void) -> f64;
    fn __torajs_date_get_minutes(d: *const c_void) -> f64;
    fn __torajs_date_get_seconds(d: *const c_void) -> f64;
    fn __torajs_date_get_milliseconds(d: *const c_void) -> f64;
    fn __torajs_date_get_day(d: *const c_void) -> f64;
    fn __torajs_date_get_timezone_offset(d: *const c_void) -> f64;
    fn __torajs_date_get_utc_full_year(d: *const c_void) -> f64;
    fn __torajs_date_get_utc_month(d: *const c_void) -> f64;
    fn __torajs_date_get_utc_date(d: *const c_void) -> f64;
    fn __torajs_date_get_utc_hours(d: *const c_void) -> f64;
    fn __torajs_date_get_utc_minutes(d: *const c_void) -> f64;
    fn __torajs_date_get_utc_seconds(d: *const c_void) -> f64;
    fn __torajs_date_get_utc_milliseconds(d: *const c_void) -> f64;
    fn __torajs_date_get_utc_day(d: *const c_void) -> f64;
    fn __torajs_date_to_iso_string(d: *const c_void) -> *mut u8;
    fn __torajs_date_to_gmt_string(d: *const c_void) -> *mut u8;
    fn __torajs_date_to_date_string(d: *const c_void) -> *mut u8;
    fn __torajs_date_to_time_string(d: *const c_void) -> *mut u8;
    fn __torajs_date_to_string(d: *const c_void) -> *mut u8;
    fn __torajs_date_set_time(d: *mut c_void, ms: f64) -> f64;
    fn __torajs_date_set_fields_at(
        d: *mut c_void,
        t: f64,
        sel: i64,
        v0: f64,
        v1: f64,
        v2: f64,
        v3: f64,
        present: i64,
    ) -> f64;
}

/// Decoded per-field setter arguments: 4 f64 value slots + the
/// present bitmask (bit k = argv[k] supplied). The mandatory first
/// argument is always marked present — a missing first arg decodes
/// as undefined → NaN per ToNumber, invalidating the date.
struct Fields {
    v: [f64; 4],
    present: i64,
}

/// `None` = a `? ToNumber(arg)` step threw (a user valueOf/toString
/// recorded a pending throw): the setter must NOT run — §21.4.4.20
/// step 2 et al. abort BEFORE the kernel writes [[DateValue]], and
/// the t262 Date `-err` family asserts both faces (the throw
/// propagates AND getTime() is unchanged). The caller's throw check
/// fires on the pending record; the returned box is discarded.
fn decode_fields(argv: *const u64, argc: i64, arity: usize) -> Option<Fields> {
    let mut v = [0f64; 4];
    let mut present = 1i64; // first arg mandatory (missing ≡ undefined ≡ NaN)
    v[0] = f64::NAN;
    for (k, slot) in v.iter_mut().enumerate().take(arity) {
        if (k as i64) < argc {
            *slot = unsafe { __torajs_anyv_to_number(*argv.add(k)) };
            if unsafe { __torajs_throw_check() } != 0 {
                return None;
            }
            present |= 1 << k;
        }
    }
    Some(Fields { v, present })
}

/// The per-field setters as `(selector, arity)` for
/// `__torajs_date_set_fields_at`: selector = first patched component
/// slot (0 = year … 6 = milliseconds) | 8 for the UTC family | 16
/// for annexB `setYear`.
fn field_setter(mid: i64) -> Option<(i64, usize)> {
    Some(match mid {
        m if m == ANY_METHOD_SET_FULL_YEAR => (0, 3),
        m if m == ANY_METHOD_SET_MONTH => (1, 2),
        m if m == ANY_METHOD_SET_DATE => (2, 1),
        m if m == ANY_METHOD_SET_HOURS => (3, 4),
        m if m == ANY_METHOD_SET_MINUTES => (4, 3),
        m if m == ANY_METHOD_SET_SECONDS => (5, 2),
        m if m == ANY_METHOD_SET_MILLISECONDS => (6, 1),
        m if m == ANY_METHOD_SET_UTC_FULL_YEAR => (8, 3),
        m if m == ANY_METHOD_SET_UTC_MONTH => (9, 2),
        m if m == ANY_METHOD_SET_UTC_DATE => (10, 1),
        m if m == ANY_METHOD_SET_UTC_HOURS => (11, 4),
        m if m == ANY_METHOD_SET_UTC_MINUTES => (12, 3),
        m if m == ANY_METHOD_SET_UTC_SECONDS => (13, 2),
        m if m == ANY_METHOD_SET_UTC_MILLISECONDS => (14, 1),
        m if m == ANY_METHOD_SET_YEAR => (16, 1),
        _ => return None,
    })
}

/// `Tag::Date` arm — id-switch onto the torajs-date kernels (see
/// module doc).
pub(crate) unsafe fn date_method(
    d: *mut c_void,
    mid: i64,
    argv: *const u64,
    argc: i64,
) -> AnyValue {
    let fields = |arity: usize| decode_fields(argv, argc, arity);
    unsafe {
        let n = |x: f64| __torajs_anyv_box_f64(x);
        let s = |p: *mut u8| __torajs_anyv_box_from_pair(4, p as i64);
        if let Some(v) = crate::locale_args::date_to_locale(d, mid, argv, argc) {
            return v;
        }
        if let Some((sel, arity)) = field_setter(mid) {
            // §21.4.4.20-34 / §B.2.3.2 — `t` is read before the
            // arguments' ToNumber, which may run a valueOf that
            // changes this date
            let t = __torajs_date_get_time(d);
            let Some(f) = fields(arity) else {
                return crate::nanbox::VALUE_UNDEFINED;
            };
            let [v0, v1, v2, v3] = f.v;
            return n(__torajs_date_set_fields_at(
                d, t, sel, v0, v1, v2, v3, f.present,
            ));
        }
        match mid {
            m if m == ANY_METHOD_GET_TIME || m == ANY_METHOD_VALUE_OF => {
                n(__torajs_date_get_time(d))
            }
            m if m == ANY_METHOD_TO_ISO_STRING => s(__torajs_date_to_iso_string(d)),
            // §21.4.4.37 steps 2-3 — an invalid date answers null
            // (toISOString would record the RangeError; toJSON's
            // non-finite gate fires first).
            m if m == ANY_METHOD_TO_JSON => {
                if __torajs_date_get_time(d).is_finite() {
                    s(__torajs_date_to_iso_string(d))
                } else {
                    crate::nanbox::VALUE_NULL
                }
            }
            m if m == ANY_METHOD_GET_FULL_YEAR => n(__torajs_date_get_full_year(d)),
            m if m == ANY_METHOD_GET_UTC_FULL_YEAR => n(__torajs_date_get_utc_full_year(d)),
            m if m == ANY_METHOD_GET_MONTH => n(__torajs_date_get_month(d)),
            m if m == ANY_METHOD_GET_UTC_MONTH => n(__torajs_date_get_utc_month(d)),
            m if m == ANY_METHOD_GET_DATE => n(__torajs_date_get_date(d)),
            m if m == ANY_METHOD_GET_UTC_DATE => n(__torajs_date_get_utc_date(d)),
            m if m == ANY_METHOD_GET_HOURS => n(__torajs_date_get_hours(d)),
            m if m == ANY_METHOD_GET_UTC_HOURS => n(__torajs_date_get_utc_hours(d)),
            m if m == ANY_METHOD_GET_MINUTES => n(__torajs_date_get_minutes(d)),
            m if m == ANY_METHOD_GET_UTC_MINUTES => n(__torajs_date_get_utc_minutes(d)),
            m if m == ANY_METHOD_GET_SECONDS => n(__torajs_date_get_seconds(d)),
            m if m == ANY_METHOD_GET_UTC_SECONDS => n(__torajs_date_get_utc_seconds(d)),
            m if m == ANY_METHOD_GET_MILLISECONDS => n(__torajs_date_get_milliseconds(d)),
            m if m == ANY_METHOD_GET_UTC_MILLISECONDS => n(__torajs_date_get_utc_milliseconds(d)),
            m if m == ANY_METHOD_GET_DAY => n(__torajs_date_get_day(d)),
            m if m == ANY_METHOD_GET_UTC_DAY => n(__torajs_date_get_utc_day(d)),
            m if m == ANY_METHOD_GET_TIMEZONE_OFFSET => n(__torajs_date_get_timezone_offset(d)),
            m if m == ANY_METHOD_GET_YEAR => n(__torajs_date_get_year(d)),
            m if m == ANY_METHOD_TO_GMT_STRING || m == ANY_METHOD_TO_UTC_STRING => {
                s(__torajs_date_to_gmt_string(d))
            }
            m if m == ANY_METHOD_TO_DATE_STRING => s(__torajs_date_to_date_string(d)),
            m if m == ANY_METHOD_TO_TIME_STRING => s(__torajs_date_to_time_string(d)),
            m if m == ANY_METHOD_TO_STRING => s(__torajs_date_to_string(d)),
            m if m == ANY_METHOD_SET_TIME => {
                let Some(f) = fields(1) else {
                    return crate::nanbox::VALUE_UNDEFINED;
                };
                n(__torajs_date_set_time(d, f.v[0]))
            }
            _ => method_no_such(),
        }
    }
}
