//! The native `Response` cell a `fetch(url)` the injection left free
//! answers ([`torajs_abi::response`] has the layout): the GET that
//! builds one, `text()`, and the drop.
//!
//! Its members follow the injected `Response` class field for field:
//! the status line, the URL and the reason phrase are bytes read as the
//! code unit of each (isomorphic decode), the body is decoded as UTF-8
//! with replacement, `redirected` says a redirect was followed, and a
//! reader marks the body used unless the status is a null body status.

use core::ffi::{c_char, c_void};
use core::sync::atomic::{AtomicPtr, Ordering};
use torajs_abi::AnySlotTag;
use torajs_abi::HeapHeader;
use torajs_abi::nanbox::AnyValue;
use torajs_abi::promise::{REPR_HEAP, REPR_STR};
use torajs_abi::response::{
    BODY_OFF, OK_OFF, REDIRECTED_OFF, ResponseFace, SIZE, STATUS_OFF, STATUS_TEXT_OFF, TYPE_OFF,
    URL_OFF, USED_OFF,
};

use crate::client::{self, Settle};
use crate::{TAG_RESPONSE, exchange, native};

unsafe extern "C" {
    fn __torajs_str_alloc(src: *const u8, len: i64) -> *mut u8;
    fn __torajs_str_alloc_latin1(src: *const u8, len: i64) -> *mut u8;
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_rc_dec(p: *mut c_void) -> i32;
    fn __torajs_value_drop_heap(p: *mut c_void);
    fn __torajs_promise_alloc_fulfilled_heap_repr(value: i64, repr: i64) -> *mut c_void;
    fn __torajs_async_rejected(tag: i64, value: i64) -> *mut c_void;
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_throw_take_tag() -> i64;
    fn __torajs_throw_take() -> i64;
    fn __torajs_anyv_box_pointer(p: *mut c_void) -> AnyValue;
    /// torajs-anyvalue — where the any lane asks a cell for its members
    static __torajs_response_face: AtomicPtr<ResponseFace>;
    /// torajs-value-drop — where a release of a cell finds its drop
    static __torajs_response_drop_slot: AtomicPtr<c_void>;
}

static FACE: ResponseFace = ResponseFace {
    member: any_member,
    call: any_call,
};

/// Layout of the cell (alignment of u64).
fn layout() -> std::alloc::Layout {
    // SAFETY: a constant size and a power-of-two alignment. The
    // unchecked constructor keeps Layout's error formatting out of the
    // program.
    unsafe { std::alloc::Layout::from_size_align_unchecked(SIZE, 8) }
}

/// The Fetch standard's null body statuses.
fn null_body(status: i64) -> bool {
    matches!(status, 101 | 103 | 204 | 205 | 304)
}

/// The Str of `bytes`, each byte the code unit of its value.
unsafe fn latin1(bytes: &[u8]) -> *mut c_void {
    unsafe { __torajs_str_alloc_latin1(bytes.as_ptr(), bytes.len() as i64) as *mut c_void }
}

/// A fresh cell for `resp`, refcount 1.
unsafe fn alloc(resp: &torajs_syscall::HttpResponse) -> *mut c_void {
    let block = unsafe { std::alloc::alloc(layout()) };
    if block.is_null() {
        return core::ptr::null_mut();
    }
    let body = if !null_body(resp.status) {
        // past the longest Str, a RangeError
        let text = String::from_utf8_lossy(&resp.body);
        unsafe { __torajs_str_alloc(text.as_ptr(), text.len() as i64) as *mut c_void }
    } else {
        unsafe { __torajs_str_alloc(b"".as_ptr(), 0) as *mut c_void }
    };
    unsafe {
        let h = block as *mut HeapHeader;
        (*h).refcount = 1;
        (*h).type_tag = TAG_RESPONSE;
        (*h).flags = 0;
        *(block.add(STATUS_OFF) as *mut i64) = resp.status;
        *(block.add(BODY_OFF) as *mut *mut c_void) = body;
        *(block.add(STATUS_TEXT_OFF) as *mut *mut c_void) = latin1(&resp.status_text);
        *(block.add(URL_OFF) as *mut *mut c_void) = latin1(&resp.url);
        *(block.add(REDIRECTED_OFF) as *mut u64) = (resp.redirects > 0) as u64;
        *(block.add(USED_OFF) as *mut u64) = 0;
        *(block.add(OK_OFF) as *mut u64) = (200..=299).contains(&resp.status) as u64;
        *(block.add(TYPE_OFF) as *mut *mut c_void) = latin1(b"default");
    }
    block as *mut c_void
}

/// The GET a `fetch(url)` the injection left free sends. Returns the
/// promise of a Response cell once a response came back; rejected with
/// a TypeError when none did, as `__torajs_fetch_sync`'s is. A URL the
/// runtime's own client covers answers the promise pending.
///
/// # Safety
///
/// `url` is a live Str (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_fetch_response(url: *mut c_void) -> *mut c_void {
    let url = native::c_string(unsafe { exchange::wtf8(url) });
    let req = torajs_syscall::HttpRequest {
        url: &url,
        method: c"GET",
        headers: &[],
        body: None,
    };
    if let Some(p) = unsafe { client::start(&url, req.method, &[], None, Settle::Cell, false) } {
        return p;
    }
    let mut resp = torajs_syscall::HttpResponse::default();
    if let Err(err) = torajs_syscall::http_send(&req, &mut resp) {
        return unsafe { native::rejected(err, &url) };
    }
    let response = unsafe { made(&resp) };
    // stamped, so a handler that takes `any` knows how to box it
    unsafe { __torajs_promise_alloc_fulfilled_heap_repr(response as i64, REPR_HEAP as i64) }
}

/// A fresh cell for `resp`, refcount 1, with the slots that read and
/// drop one filled.
///
/// # Safety
/// The string and allocator runtimes must be usable.
pub(crate) unsafe fn made(resp: &torajs_syscall::HttpResponse) -> *mut c_void {
    let response = unsafe { alloc(resp) };
    // an any slot may hold the cell from here on, and a release drop it
    let face = &FACE as *const ResponseFace as *mut ResponseFace;
    unsafe { __torajs_response_face.store(face, Ordering::Relaxed) };
    let drop: unsafe extern "C" fn(*mut c_void) = drop_cell;
    unsafe { __torajs_response_drop_slot.store(drop as *mut c_void, Ordering::Relaxed) };
    response
}

/// `response.text()`: the promise of the body, which marks it used; a
/// promise rejected with a TypeError when it was used already.
///
/// # Safety
///
/// `r` is a live Response cell (borrowed).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_response_text(r: *mut c_void) -> *mut c_void {
    let block = r as *mut u8;
    unsafe {
        let used = block.add(USED_OFF) as *mut u64;
        if *used != 0 {
            __torajs_throw_type_error(c"Body already used".as_ptr());
            let tag = __torajs_throw_take_tag();
            return __torajs_async_rejected(tag, __torajs_throw_take());
        }
        // a null body is never disturbed
        if !null_body(*(block.add(STATUS_OFF) as *const i64)) {
            *used = 1;
        }
        let body = *(block.add(BODY_OFF) as *const *mut c_void);
        // the promise holds its own reference on the body
        __torajs_rc_inc(body);
        __torajs_promise_alloc_fulfilled_heap_repr(body as i64, REPR_STR as i64)
    }
}

/// The own member `key[..len]` of the cell `r` as a borrow-shaped
/// `(tag, value)` pair in `out`: the attributes the class's accessors
/// answer.
///
/// # Safety
///
/// `r` is a live cell, `key[..len]` readable and `out` two writable
/// words.
unsafe extern "C" fn any_member(r: *mut c_void, key: *const u8, len: usize, out: *mut u64) -> bool {
    let block = r as *const u8;
    let key = unsafe { core::slice::from_raw_parts(key, len) };
    let flag = |off: usize| {
        (AnySlotTag::Bool as u64, unsafe {
            *(block.add(off) as *const u64)
        })
    };
    let str_at = |off: usize| {
        let s = unsafe { *(block.add(off) as *const *mut c_void) };
        (AnySlotTag::Heap as u64, s as u64)
    };
    let (tag, value) = match key {
        b"status" => {
            let status = unsafe { *(block.add(STATUS_OFF) as *const i64) };
            (AnySlotTag::F64 as u64, (status as f64).to_bits())
        }
        b"ok" => flag(OK_OFF),
        b"redirected" => flag(REDIRECTED_OFF),
        b"bodyUsed" => flag(USED_OFF),
        b"statusText" => str_at(STATUS_TEXT_OFF),
        b"url" => str_at(URL_OFF),
        b"type" => str_at(TYPE_OFF),
        _ => return false,
    };
    unsafe { out.write(tag) };
    unsafe { out.add(1).write(value) };
    true
}

/// The method `name[..len]` of the cell `r` called with no argument,
/// its boxed result in `out`: `text()`.
///
/// # Safety
///
/// `r` is a live cell, `name[..len]` readable and `out` writable.
unsafe extern "C" fn any_call(
    r: *mut c_void,
    name: *const u8,
    len: usize,
    out: *mut AnyValue,
) -> bool {
    if unsafe { core::slice::from_raw_parts(name, len) } != b"text" {
        return false;
    }
    unsafe { out.write(__torajs_anyv_box_pointer(__torajs_response_text(r))) };
    true
}

/// The drop torajs-value-drop's `__torajs_value_drop_heap` calls for a
/// `TAG_RESPONSE` cell, through the slot [`__torajs_fetch_response`]
/// fills: releases one reference and, on the last, the four Strs
/// (through the generic value drop, so substrings and interned strings
/// drop correctly), then frees the cell.
///
/// # Safety
///
/// `p` is null or a cell [`__torajs_fetch_response`] answered.
unsafe extern "C" fn drop_cell(p: *mut c_void) {
    if p.is_null() || unsafe { __torajs_rc_dec(p) } == 0 {
        return;
    }
    for off in [BODY_OFF, STATUS_TEXT_OFF, URL_OFF, TYPE_OFF] {
        let s = unsafe { *((p as *mut u8).add(off) as *mut *mut c_void) };
        if !s.is_null() {
            unsafe { __torajs_value_drop_heap(s) };
        }
    }
    unsafe { std::alloc::dealloc(p as *mut u8, layout()) };
}

#[cfg(test)]
mod tests {
    use super::null_body;

    #[test]
    fn the_null_body_statuses_are_the_fetch_standards() {
        for s in [101, 103, 204, 205, 304] {
            assert!(null_body(s), "{s}");
        }
        for s in [100, 200, 201, 206, 301, 404, 500] {
            assert!(!null_body(s), "{s}");
        }
    }
}
