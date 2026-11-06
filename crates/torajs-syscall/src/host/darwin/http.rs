//! The Darwin HTTP client: libcurl's easy interface, opened with
//! `dlopen` on the first request.
//!
//! Linking libcurl would put an `LC_LOAD_DYLIB` for it into every
//! binary and make each one pay its load at startup; opened lazily,
//! nothing names libcurl at link time and only a program that sends a
//! request pays one `dlopen`, folded into its first network round
//! trip. `dlopen` / `dlsym` are libSystem exports.
//!
//! `curl_easy_setopt` keeps its C-variadic type through the fn
//! pointer: on aarch64-darwin variadic arguments travel on the stack,
//! so a fixed-arity cast would misplace every argument.

use core::ffi::{CStr, c_char, c_long, c_void};
use core::sync::atomic::{AtomicPtr, Ordering};

use crate::host::HttpError;

// <curl/curl.h> values, stable across libcurl 7.x and 8.x
const CURLE_OK: i32 = 0;
const CURLE_COULDNT_RESOLVE_HOST: i32 = 6;
const CURLE_COULDNT_CONNECT: i32 = 7;
const CURLOPT_URL: i32 = 10002;
const CURLOPT_WRITEFUNCTION: i32 = 20011;
const CURLOPT_WRITEDATA: i32 = 10001;
const CURLOPT_FOLLOWLOCATION: i32 = 52;
const CURLOPT_TIMEOUT: i32 = 13;
const CURLOPT_CONNECTTIMEOUT: i32 = 78;
const CURLOPT_USERAGENT: i32 = 10018;
const CURLINFO_RESPONSE_CODE: i32 = 0x200002;

const RTLD_LAZY: i32 = 0x1;

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

#[repr(C)]
struct Curl {
    _opaque: [u8; 0],
}

type CurlInit = unsafe extern "C" fn() -> *mut Curl;
type CurlCleanup = unsafe extern "C" fn(*mut Curl);
type CurlPerform = unsafe extern "C" fn(*mut Curl) -> i32;
type CurlSetopt = unsafe extern "C" fn(*mut Curl, i32, ...) -> i32;
type CurlGetinfo = unsafe extern "C" fn(*mut Curl, i32, ...) -> i32;

struct CurlApi {
    init: CurlInit,
    cleanup: CurlCleanup,
    perform: CurlPerform,
    setopt: CurlSetopt,
    getinfo: CurlGetinfo,
}

/// The resolved entry points. A racing second resolver builds an
/// identical table and drops it on losing the exchange.
static CURL_API: AtomicPtr<CurlApi> = AtomicPtr::new(core::ptr::null_mut());

/// The five `curl_easy_*` entry points, resolved on first use; `None`
/// when libcurl or one of them is missing.
#[inline]
fn curl_api() -> Option<&'static CurlApi> {
    let cached = CURL_API.load(Ordering::Acquire);
    if !cached.is_null() {
        return Some(unsafe { &*cached });
    }
    let handle = unsafe { dlopen(c"/usr/lib/libcurl.4.dylib".as_ptr(), RTLD_LAZY) };
    if handle.is_null() {
        return None;
    }
    let init = unsafe { dlsym(handle, c"curl_easy_init".as_ptr()) };
    let cleanup = unsafe { dlsym(handle, c"curl_easy_cleanup".as_ptr()) };
    let perform = unsafe { dlsym(handle, c"curl_easy_perform".as_ptr()) };
    let setopt = unsafe { dlsym(handle, c"curl_easy_setopt".as_ptr()) };
    let getinfo = unsafe { dlsym(handle, c"curl_easy_getinfo".as_ptr()) };
    if init.is_null()
        || cleanup.is_null()
        || perform.is_null()
        || setopt.is_null()
        || getinfo.is_null()
    {
        return None;
    }
    // SAFETY: non-null exports of libcurl's stable ABI, re-typed to
    // their C signatures
    let table = Box::new(unsafe {
        CurlApi {
            init: core::mem::transmute::<*mut c_void, CurlInit>(init),
            cleanup: core::mem::transmute::<*mut c_void, CurlCleanup>(cleanup),
            perform: core::mem::transmute::<*mut c_void, CurlPerform>(perform),
            setopt: core::mem::transmute::<*mut c_void, CurlSetopt>(setopt),
            getinfo: core::mem::transmute::<*mut c_void, CurlGetinfo>(getinfo),
        }
    });
    let raw = Box::into_raw(table);
    match CURL_API.compare_exchange(
        core::ptr::null_mut(),
        raw,
        Ordering::AcqRel,
        Ordering::Acquire,
    ) {
        Ok(_) => Some(unsafe { &*raw }),
        Err(winner) => {
            drop(unsafe { Box::from_raw(raw) });
            Some(unsafe { &*winner })
        }
    }
}

/// libcurl's write callback: appends each chunk to the `Vec<u8>`
/// behind `user`.
#[inline]
unsafe extern "C" fn append_body(
    src: *mut c_void,
    size: usize,
    nmemb: usize,
    user: *mut c_void,
) -> usize {
    let add = size.saturating_mul(nmemb);
    if add == 0 {
        return 0;
    }
    let body = unsafe { &mut *(user as *mut Vec<u8>) };
    body.extend_from_slice(unsafe { core::slice::from_raw_parts(src as *const u8, add) });
    add
}

/// One GET through libcurl. A missing libcurl is a host with no HTTP
/// client.
#[inline]
pub(in crate::host) fn http_get(url: &CStr, body: &mut Vec<u8>) -> Result<i64, HttpError> {
    let Some(curl) = curl_api() else {
        return Err(HttpError::NoClient);
    };
    let handle = unsafe { (curl.init)() };
    if handle.is_null() {
        return Err(HttpError::Transport);
    }
    let cb: unsafe extern "C" fn(*mut c_void, usize, usize, *mut c_void) -> usize = append_body;
    unsafe {
        (curl.setopt)(handle, CURLOPT_URL, url.as_ptr());
        (curl.setopt)(handle, CURLOPT_WRITEFUNCTION, cb);
        (curl.setopt)(
            handle,
            CURLOPT_WRITEDATA,
            body as *mut Vec<u8> as *mut c_void,
        );
        (curl.setopt)(handle, CURLOPT_FOLLOWLOCATION, 1 as c_long);
        // bun's timeouts: 30 s in all, 10 s to connect
        (curl.setopt)(handle, CURLOPT_TIMEOUT, 30 as c_long);
        (curl.setopt)(handle, CURLOPT_CONNECTTIMEOUT, 10 as c_long);
        (curl.setopt)(handle, CURLOPT_USERAGENT, c"torajs/0.6 (libcurl)".as_ptr());
    }
    let rc = unsafe { (curl.perform)(handle) };
    let mut status: c_long = 0;
    if rc == CURLE_OK {
        unsafe { (curl.getinfo)(handle, CURLINFO_RESPONSE_CODE, &mut status as *mut c_long) };
    }
    unsafe { (curl.cleanup)(handle) };
    match rc {
        CURLE_OK => Ok(status as i64),
        CURLE_COULDNT_CONNECT => Err(HttpError::ConnectFailed),
        CURLE_COULDNT_RESOLVE_HOST => Err(HttpError::HostNotFound),
        _ => Err(HttpError::Transport),
    }
}
