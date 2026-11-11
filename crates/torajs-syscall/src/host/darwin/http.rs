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

use crate::host::{HttpError, HttpRequest, HttpResponse};

// <curl/curl.h> values, stable across libcurl 7.x and 8.x
const CURLE_OK: i32 = 0;
const CURLE_COULDNT_RESOLVE_HOST: i32 = 6;
const CURLE_COULDNT_CONNECT: i32 = 7;
const CURLOPT_URL: i32 = 10002;
const CURLOPT_WRITEFUNCTION: i32 = 20011;
const CURLOPT_WRITEDATA: i32 = 10001;
const CURLOPT_HEADERFUNCTION: i32 = 20079;
const CURLOPT_HEADERDATA: i32 = 10029;
const CURLOPT_FOLLOWLOCATION: i32 = 52;
const CURLOPT_TIMEOUT: i32 = 13;
const CURLOPT_CONNECTTIMEOUT: i32 = 78;
const CURLOPT_USERAGENT: i32 = 10018;
const CURLOPT_HTTPHEADER: i32 = 10023;
const CURLOPT_CUSTOMREQUEST: i32 = 10036;
const CURLOPT_NOBODY: i32 = 44;
const CURLOPT_POSTFIELDS: i32 = 10015;
const CURLOPT_POSTFIELDSIZE_LARGE: i32 = 30120;
const CURLINFO_RESPONSE_CODE: i32 = 0x200002;
const CURLINFO_EFFECTIVE_URL: i32 = 0x100001;
const CURLINFO_REDIRECT_COUNT: i32 = 0x200014;

const RTLD_LAZY: i32 = 0x1;

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

#[repr(C)]
struct Curl {
    _opaque: [u8; 0],
}

#[repr(C)]
struct Slist {
    _opaque: [u8; 0],
}

type CurlInit = unsafe extern "C" fn() -> *mut Curl;
type CurlCleanup = unsafe extern "C" fn(*mut Curl);
type CurlPerform = unsafe extern "C" fn(*mut Curl) -> i32;
type CurlSetopt = unsafe extern "C" fn(*mut Curl, i32, ...) -> i32;
type CurlGetinfo = unsafe extern "C" fn(*mut Curl, i32, ...) -> i32;
type SlistAppend = unsafe extern "C" fn(*mut Slist, *const c_char) -> *mut Slist;
type SlistFreeAll = unsafe extern "C" fn(*mut Slist);

struct CurlApi {
    init: CurlInit,
    cleanup: CurlCleanup,
    perform: CurlPerform,
    setopt: CurlSetopt,
    getinfo: CurlGetinfo,
    slist_append: SlistAppend,
    slist_free_all: SlistFreeAll,
}

/// The resolved entry points. A racing second resolver builds an
/// identical table and drops it on losing the exchange.
static CURL_API: AtomicPtr<CurlApi> = AtomicPtr::new(core::ptr::null_mut());

/// The libcurl entry points, resolved on first use; `None` when
/// libcurl or one of them is missing.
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
    let names: [&CStr; 7] = [
        c"curl_easy_init",
        c"curl_easy_cleanup",
        c"curl_easy_perform",
        c"curl_easy_setopt",
        c"curl_easy_getinfo",
        c"curl_slist_append",
        c"curl_slist_free_all",
    ];
    let mut syms = [core::ptr::null_mut(); 7];
    for (sym, name) in syms.iter_mut().zip(names) {
        *sym = unsafe { dlsym(handle, name.as_ptr()) };
        if sym.is_null() {
            return None;
        }
    }
    // SAFETY: non-null exports of libcurl's stable ABI, re-typed to
    // their C signatures
    let table = Box::new(unsafe {
        CurlApi {
            init: core::mem::transmute::<*mut c_void, CurlInit>(syms[0]),
            cleanup: core::mem::transmute::<*mut c_void, CurlCleanup>(syms[1]),
            perform: core::mem::transmute::<*mut c_void, CurlPerform>(syms[2]),
            setopt: core::mem::transmute::<*mut c_void, CurlSetopt>(syms[3]),
            getinfo: core::mem::transmute::<*mut c_void, CurlGetinfo>(syms[4]),
            slist_append: core::mem::transmute::<*mut c_void, SlistAppend>(syms[5]),
            slist_free_all: core::mem::transmute::<*mut c_void, SlistFreeAll>(syms[6]),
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

/// libcurl's write callback: appends each chunk to the body of the
/// `HttpResponse` behind `user`.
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
    let resp = unsafe { &mut *(user as *mut HttpResponse) };
    (resp.body).extend_from_slice(unsafe { core::slice::from_raw_parts(src as *const u8, add) });
    add
}

/// libcurl's header callback: one whole header line per call, every
/// response's (redirects and interim ones included) in turn.
#[inline]
unsafe extern "C" fn take_header(
    src: *mut c_void,
    size: usize,
    nmemb: usize,
    user: *mut c_void,
) -> usize {
    let n = size.saturating_mul(nmemb);
    let resp = unsafe { &mut *(user as *mut HttpResponse) };
    resp.header_line(unsafe { core::slice::from_raw_parts(src as *const u8, n) });
    n
}

/// The header list handed to libcurl, freed with the request.
struct Headers<'c> {
    curl: &'c CurlApi,
    list: *mut Slist,
}

impl Drop for Headers<'_> {
    fn drop(&mut self) {
        if !self.list.is_null() {
            unsafe { (self.curl.slist_free_all)(self.list) };
        }
    }
}

/// One request through libcurl. A missing libcurl is a host with no
/// HTTP client.
#[inline]
pub(in crate::host) fn http_send(
    req: &HttpRequest<'_>,
    resp: &mut HttpResponse,
) -> Result<(), HttpError> {
    let Some(curl) = curl_api() else {
        return Err(HttpError::NoClient);
    };
    let mut headers = Headers {
        curl,
        list: core::ptr::null_mut(),
    };
    let method = req.method.to_bytes();
    // a POST with no body still sends one, empty, as fetch does
    let body = req.body.or((method == b"POST").then_some(&[][..]));
    let mut extra: [Option<&CStr>; 2] = [None, None];
    if body.is_some() {
        // no `Expect: 100-continue` round trip before a large body
        extra[0] = Some(c"Expect:");
        // and no form content type libcurl would add of its own
        let typed = (req.headers.iter()).any(|h| {
            let h = h.to_bytes();
            h.len() > 13 && h[..13].eq_ignore_ascii_case(b"content-type:")
        });
        extra[1] = (!typed).then_some(c"Content-Type:");
    }
    for h in req
        .headers
        .iter()
        .copied()
        .chain(extra.into_iter().flatten())
    {
        headers.list = unsafe { (curl.slist_append)(headers.list, h.as_ptr()) };
    }
    let handle = unsafe { (curl.init)() };
    if handle.is_null() {
        return Err(HttpError::Transport);
    }
    let write: unsafe extern "C" fn(*mut c_void, usize, usize, *mut c_void) -> usize = append_body;
    let header: unsafe extern "C" fn(*mut c_void, usize, usize, *mut c_void) -> usize = take_header;
    let user = resp as *mut HttpResponse as *mut c_void;
    unsafe {
        (curl.setopt)(handle, CURLOPT_URL, req.url.as_ptr());
        (curl.setopt)(handle, CURLOPT_WRITEFUNCTION, write);
        (curl.setopt)(handle, CURLOPT_WRITEDATA, user);
        (curl.setopt)(handle, CURLOPT_HEADERFUNCTION, header);
        (curl.setopt)(handle, CURLOPT_HEADERDATA, user);
        (curl.setopt)(handle, CURLOPT_FOLLOWLOCATION, 1 as c_long);
        // bun's timeouts: 30 s in all, 10 s to connect
        (curl.setopt)(handle, CURLOPT_TIMEOUT, 30 as c_long);
        (curl.setopt)(handle, CURLOPT_CONNECTTIMEOUT, 10 as c_long);
        (curl.setopt)(handle, CURLOPT_USERAGENT, c"torajs/0.6 (libcurl)".as_ptr());
        if !headers.list.is_null() {
            (curl.setopt)(handle, CURLOPT_HTTPHEADER, headers.list);
        }
        if let Some(body) = body {
            (curl.setopt)(handle, CURLOPT_POSTFIELDSIZE_LARGE, body.len() as i64);
            (curl.setopt)(handle, CURLOPT_POSTFIELDS, body.as_ptr());
        }
        // a body makes the request a POST, which a 301, 302 or 303
        // turns into a GET as fetch does; any other method is named
        if method == b"HEAD" {
            (curl.setopt)(handle, CURLOPT_NOBODY, 1 as c_long);
        } else if method != b"GET" && method != b"POST" {
            (curl.setopt)(handle, CURLOPT_CUSTOMREQUEST, req.method.as_ptr());
        }
    }
    let rc = unsafe { (curl.perform)(handle) };
    if rc == CURLE_OK {
        let mut status: c_long = 0;
        let mut redirects: c_long = 0;
        let mut url: *const c_char = core::ptr::null();
        unsafe {
            (curl.getinfo)(handle, CURLINFO_RESPONSE_CODE, &mut status as *mut c_long);
            (curl.getinfo)(
                handle,
                CURLINFO_REDIRECT_COUNT,
                &mut redirects as *mut c_long,
            );
            (curl.getinfo)(
                handle,
                CURLINFO_EFFECTIVE_URL,
                &mut url as *mut *const c_char,
            );
        }
        resp.status = status as i64;
        resp.redirects = redirects as u32;
        resp.url = if url.is_null() {
            req.url.to_bytes().to_vec()
        } else {
            unsafe { CStr::from_ptr(url) }.to_bytes().to_vec()
        };
    }
    unsafe { (curl.cleanup)(handle) };
    match rc {
        CURLE_OK => Ok(()),
        CURLE_COULDNT_CONNECT => Err(HttpError::ConnectFailed),
        CURLE_COULDNT_RESOLVE_HOST => Err(HttpError::HostNotFound),
        _ => Err(HttpError::Transport),
    }
}
