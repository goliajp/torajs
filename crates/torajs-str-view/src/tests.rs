use core::ffi::c_void;
use std::sync::Mutex;

use torajs_str::block::StrBlock;
use torajs_str::eq::resolve_payload;
use torajs_str::substr::{__torajs_substr_create, __torajs_substr_drop};

use crate::edit::*;
use crate::search::*;
use crate::{narrow_result, view_needle};

// torajs-rc and torajs-str call into torajs-weak and torajs-throw,
// which only a built program links; no-op stand-ins
/// # Safety
/// No-op stand-in; the pointer is never read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_weakref_target_dying(_target: *mut c_void) {}
/// # Safety
/// No-op stand-in; the message is never read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_throw_range_error(_msg: *const u8) {}

// the Str pool is process-global and unsynchronized
static LOCK: Mutex<()> = Mutex::new(());

fn latin1(bytes: &[u8]) -> *mut u8 {
    let mut block = StrBlock::alloc_with_encoding(bytes.len() as u32, true);
    unsafe { block.as_bytes_mut(bytes.len() as u32) }.copy_from_slice(bytes);
    block.into_raw()
}

fn utf16(units: &[u16]) -> *mut u8 {
    let mut block = StrBlock::alloc_with_encoding(units.len() as u32, false);
    let dst = unsafe { block.as_bytes_mut(units.len() as u32 * 2) };
    for (i, u) in units.iter().enumerate() {
        dst[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
    }
    block.into_raw()
}

fn view(parent: *mut u8, offset: u64, len: u64) -> *mut u8 {
    unsafe { __torajs_substr_create(parent as *mut c_void, offset, len) as *mut u8 }
}

fn drop_view(v: *mut u8) {
    unsafe { __torajs_substr_drop(v as *mut c_void) };
}

fn drop_str(p: *mut u8) {
    unsafe { torajs_str::str_drop::__torajs_str_drop(p) };
}

/// `(payload, Latin-1)` of an owned result, released.
fn take(p: *mut u8) -> (std::vec::Vec<u8>, bool) {
    let (payload, latin1) = unsafe { resolve_payload(p) };
    let out = (payload.to_vec(), latin1);
    drop_str(p);
    out
}

#[test]
fn search_twins_read_a_view_operand() {
    let _g = LOCK.lock().unwrap();
    let parent = latin1(b"x-y");
    let hay = latin1(b"x-yab-cab");
    let dash = view(parent, 1, 1);
    unsafe {
        assert_eq!(__torajs_str_index_of_from_v(hay, dash, 0), 1);
        assert_eq!(__torajs_str_index_of_from_v(hay, dash, 2), 5);
        assert_eq!(__torajs_str_last_index_of_from_v(hay, dash, i64::MAX), 5);
        assert_eq!(__torajs_str_includes_from_v(hay, dash, 6), 0);
        assert_eq!(__torajs_str_starts_with_from_v(hay, dash, 1), 1);
        assert_eq!(__torajs_str_ends_with_from_v(hay, dash, 2), 1);
        assert_eq!(__torajs_str_ends_with_from_v(hay, dash, i64::MAX), 0);
        // the receiver may be a view as well
        let xy = view(hay, 0, 3);
        assert_eq!(__torajs_str_index_of_from_v(xy, dash, 0), 1);
        assert_eq!(__torajs_str_last_index_of_from_v(xy, dash, i64::MAX), 1);
        drop_view(xy);
    }
    drop_view(dash);
    drop_str(hay);
    drop_str(parent);
}

#[test]
fn search_twins_narrow_a_latin1_window_of_a_utf16_string() {
    let _g = LOCK.lock().unwrap();
    // "é—a": UTF-16 because of the dash, while "é" and "a" alone fit Latin-1
    let parent = utf16(&[0xe9, 0x2014, 0x61]);
    let hay = latin1(b"x\xe9a");
    let a = view(parent, 2, 1);
    let e_acute = view(parent, 0, 1);
    let dash = view(parent, 1, 1);
    unsafe {
        assert_eq!(__torajs_str_index_of_from_v(hay, a, 0), 2);
        assert_eq!(__torajs_str_index_of_from_v(hay, e_acute, 0), 1);
        assert_eq!(__torajs_str_includes_from_v(hay, dash, 0), 0);
        assert_eq!(__torajs_str_ends_with_from_v(hay, a, i64::MAX), 1);
    }
    for v in [a, e_acute, dash] {
        drop_view(v);
    }
    drop_str(hay);
    drop_str(parent);
}

#[test]
fn view_needle_narrows_only_a_latin1_window_against_latin1() {
    let _g = LOCK.lock().unwrap();
    // "ab—": UTF-16 because of the dash
    let parent = utf16(&[0x61, 0x62, 0x2014]);
    let ab = view(parent, 0, 2);
    let b_dash = view(parent, 1, 2);
    let owned = latin1(b"ab");
    unsafe {
        let (n, len, latin1) = view_needle(true, ab);
        assert_eq!((n.as_ref(), len, latin1), (&b"ab"[..], 2, true));
        // a unit past 0xFF has no Latin-1 spelling: the view reads as is
        let (n, len, latin1) = view_needle(true, b_dash);
        assert_eq!(
            (n.as_ref(), len, latin1),
            (&[0x62, 0, 0x14, 0x20][..], 2, false)
        );
        // a UTF-16 haystack takes the needle as it reads
        let (n, _, latin1) = view_needle(false, ab);
        assert_eq!((n.as_ref(), latin1), (&[0x61, 0, 0x62, 0][..], false));
        // an owned Str reads through the same entry
        let (n, len, latin1) = view_needle(true, owned);
        assert_eq!((n.as_ref(), len, latin1), (&b"ab"[..], 2, true));
    }
    drop_view(ab);
    drop_view(b_dash);
    drop_str(owned);
    drop_str(parent);
}

#[test]
fn results_built_from_a_latin1_window_are_latin1() {
    let _g = LOCK.lock().unwrap();
    let parent = utf16(&[0xe9, 0x2014, 0x61]);
    let a = view(parent, 2, 1);
    let dash = view(parent, 1, 1);
    let seven = latin1(b"7");
    let xbxb = latin1(b"xbxb");
    let b = latin1(b"b");
    unsafe {
        assert_eq!(
            take(__torajs_str_pad_start_v(seven, 3, a)),
            (b"aa7".to_vec(), true)
        );
        assert_eq!(
            take(__torajs_str_pad_end_v(seven, 3, a)),
            (b"7aa".to_vec(), true)
        );
        assert_eq!(
            take(__torajs_str_replace_v(xbxb, b, a)),
            (b"xaxb".to_vec(), true)
        );
        assert_eq!(
            take(__torajs_str_replace_all_v(xbxb, b, a)),
            (b"xaxa".to_vec(), true)
        );
        // a unit past 0xFF keeps the result UTF-16
        let (out, latin1) = take(__torajs_str_pad_start_v(seven, 2, dash));
        assert_eq!((out, latin1), ([0x14, 0x20, 0x37, 0].to_vec(), false));
        // a view receiver whose window drops the parent's wide unit
        let tail = view(parent, 2, 1);
        assert_eq!(
            take(__torajs_str_pad_end_v(tail, 2, b)),
            (b"ab".to_vec(), true)
        );
        drop_view(tail);
    }
    for p in [seven, xbxb, b] {
        drop_str(p);
    }
    drop_view(a);
    drop_view(dash);
    drop_str(parent);
}

#[test]
fn narrow_result_keeps_a_wide_or_latin1_result() {
    let _g = LOCK.lock().unwrap();
    let wide = utf16(&[0x61, 0x2014]);
    assert_eq!(unsafe { narrow_result(wide) }, wide);
    let l1 = latin1(b"ab");
    assert_eq!(unsafe { narrow_result(l1) }, l1);
    assert_eq!(
        take(unsafe { narrow_result(utf16(&[0x61, 0xe9])) }),
        (b"a\xe9".to_vec(), true)
    );
    drop_str(wide);
    drop_str(l1);
}
