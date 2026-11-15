//! The kernels behind byte streams (the built-in `net` module): TCP
//! connections whose bytes are handed on as they arrive, with their
//! own events queue and waiter beside the `http` module's, on the same
//! host source and the same `poll`.
//!
//! | kernel | does | answers |
//! |---|---|---|
//! | `__torajs_net_stream_listen(host, port, backlog)` | bind and listen; what it accepts are streams | a handle id, or a negative errno |
//! | `__torajs_net_stream_connect(host, port)` | start a connection | a handle id, or a negative errno |
//! | `__torajs_net_stream_end(id)` | send a FIN once what is queued is written | 0, or [`GONE`] |
//! | `__torajs_net_stream_destroy(id)` | close now, dropping what is queued | 0 |
//! | `__torajs_net_stream_address(id, peer)` | read the socket's own address (`peer` 0) or its peer's | `"a.b.c.d:port"`, or `""` for none |
//! | `__torajs_net_stream_wait()` | | a pending `Promise<number>` |
//! | `__torajs_net_stream_next()` | take the oldest stream event | its fields as strings, or `[]` |
//!
//! Writes, the bound port, a data event's bytes and errno names go
//! through the kernels the `http` module uses (`__torajs_net_send`,
//! `__torajs_net_send_bytes`, `__torajs_net_local_port`,
//! `__torajs_net_body`, `__torajs_net_code`).
//!
//! An event is one of `["accepted", conn, listener]`,
//! `["connect", id]`, `["data", id, length]` (its bytes copied out with
//! `__torajs_net_body` before the next event is taken), `["end", id]`
//! (the peer ended its side), `["drained", id]` (all written so far is
//! with the kernel; a write the socket did not take at once is followed
//! by one), `["finish", id]` (the FIN asked for went, after all that was
//! written), `["closed", id]` (both sides ended; the handle is gone)
//! and `["failed", id, code, errno]` (with a fifth field `"write"` when a
//! write failed, which may come while nothing reads the socket).

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};

use torajs_syscall::net::Name;

use crate::host_source::{
    __torajs_promise_alloc_pending, __torajs_promise_drop, __torajs_promise_resolve,
    __torajs_rc_inc,
};
use crate::registry::Registry;
use crate::{GONE, NEEDS_LOOKUP, errno_answer, install, ipv4, registry, text};

/// The promise the stream loop waits on, one reference ours; set
/// exactly while the registry's `stream_waiting` is.
static STREAM_WAITER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());

/// # Safety
/// `host` is a live string cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_stream_listen(
    host: *const u8,
    port: f64,
    backlog: f64,
) -> f64 {
    let Some(addr) = ipv4(&unsafe { text::utf8(host) }) else {
        return NEEDS_LOOKUP;
    };
    match registry().stream_listen(addr, port as u16, backlog as i32) {
        Ok(id) => f64::from(id),
        Err(e) => errno_answer(e),
    }
}

/// # Safety
/// `host` is a live string cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_stream_connect(host: *const u8, port: f64) -> f64 {
    let Some(addr) = ipv4(&unsafe { text::utf8(host) }) else {
        return NEEDS_LOOKUP;
    };
    match registry().stream_connect(addr, port as u16) {
        Ok(id) => f64::from(id),
        Err(e) => errno_answer(e),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __torajs_net_stream_end(id: f64) -> f64 {
    if registry().stream_end(id as u32) {
        0.0
    } else {
        GONE
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __torajs_net_stream_destroy(id: f64) -> f64 {
    registry().stream_destroy(id as u32);
    0.0
}

/// One end's address as `"a.b.c.d:port"`; `""` when the socket has
/// none (not connected, reset, gone).
///
/// # Safety
/// The string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_stream_address(id: f64, peer: f64) -> *mut u8 {
    let end = if peer != 0.0 { Name::Peer } else { Name::Local };
    let spelled = match registry().address(id as u32, end) {
        Ok(([a, b, c, d], port)) => format!("{a}.{b}.{c}.{d}:{port}"),
        Err(_) => String::new(),
    };
    unsafe { text::latin1_str(spelled.as_bytes()) }
}

/// The promise the host source fulfils with the number of stream
/// events ready.
///
/// # Safety
/// The promise and microtask runtimes must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_stream_wait() -> *mut c_void {
    unsafe { install() };
    let mut p = STREAM_WAITER.load(Ordering::Relaxed);
    if p.is_null() {
        p = unsafe { __torajs_promise_alloc_pending() };
        STREAM_WAITER.store(p, Ordering::Relaxed);
        registry().stream_waiting = true;
    }
    // the caller's reference; the first stays ours
    unsafe { __torajs_rc_inc(p) };
    p
}

/// The oldest stream event, or `[]`. A data event's bytes wait for
/// `__torajs_net_body`.
///
/// # Safety
/// The string and array runtimes must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_stream_next() -> *mut u8 {
    let reg = registry();
    let Some(event) = reg.stream_ready.pop_front() else {
        return unsafe { text::str_array(&[]) };
    };
    let (fields, body) = crate::events::fields(event);
    reg.body = body;
    unsafe { text::str_array(&fields) }
}

/// The stream half of the ready job: fulfil the stream waiter once
/// stream events are queued. True when it did.
///
/// # Safety
/// The promise runtime must be usable.
pub(crate) unsafe fn fulfil(reg: &mut Registry) -> bool {
    if !reg.stream_waiting || reg.stream_ready.is_empty() {
        return false;
    }
    let waiter = STREAM_WAITER.swap(core::ptr::null_mut(), Ordering::Relaxed);
    reg.stream_waiting = false;
    let n = reg.stream_ready.len() as f64;
    unsafe {
        __torajs_promise_resolve(waiter, n.to_bits() as i64);
        __torajs_promise_drop(waiter);
    }
    true
}
