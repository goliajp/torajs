//! The kernels behind the built-in `http` module: TCP sockets over
//! IPv4 driven by one `poll` loop, with every HTTP/1.1 message parsed
//! and encoded by `torajs-http1`. The module's TypeScript holds the
//! objects (servers, requests, responses); this archive holds the
//! sockets, cut their bytes into messages and writes what it is given.
//!
//! | kernel | does | answers |
//! |---|---|---|
//! | `__torajs_net_listen(host, port, backlog)` | bind and listen | a handle id, or a negative errno |
//! | `__torajs_net_connect(host, port)` | start a connection | a handle id, or a negative errno |
//! | `__torajs_net_local_port(id)` | read the bound port | the port, or a negative errno |
//! | `__torajs_net_head(id, status, a, b, fields, framing)` | encode a response head (`status` ≠ 0, `a` its reason) or a request head (`a` the method, `b` the target) | the bytes not yet written; [`GONE`], or [`REFUSED`] for a head HTTP cannot carry |
//! | `__torajs_net_send(id, data, flags)` | queue body bytes of a string | the bytes not yet written, or [`GONE`] |
//! | `__torajs_net_send_bytes(id, bytes, flags)` | queue the bytes of a `Uint8Array` | the same |
//! | `__torajs_net_close(id)` | close once what is queued is written | 0 |
//! | `__torajs_net_wait()` | | a pending `Promise<number>` |
//! | `__torajs_net_next()` | take the oldest event | its fields as strings, or `[]` |
//! | `__torajs_net_body(bytes)` | copy the body of the event taken last into a `Uint8Array` of its length | the bytes copied |
//! | `__torajs_net_code(errno)` | name a socket errno | `ECONNREFUSED`, `UNKNOWN` for one without a name |
//!
//! A host is an IPv4 literal, `localhost` or empty (every address);
//! any other answers [`NEEDS_LOOKUP`], as there is no resolver yet.
//! `fields` packs names and values, each ended by a NUL; values are
//! Latin-1 strings of their bytes. `framing` is a `Content-Length`, -1
//! for chunked or -2 for none. `flags` of a send: [`LATIN1`] (the data
//! is bytes spelled as a Latin-1 string, else text sent as UTF-8),
//! [`CHUNK`] (send it as one chunk), [`LAST`] (then the last chunk).
//! A write whose answer reaches [`HIGH_WATER`] is followed by a
//! `drained` event once all of it is written.
//!
//! An event is one of
//! `["accepted", conn, listener]`,
//! `["request", conn, listener, method, target, version, keepAlive, bodyLength, name, value, ...]`,
//! `["response", conn, status, reason, version, keepAlive, bodyLength, name, value, ...]`,
//! `["drained", id]`,
//! `["closed", conn]` (the peer ended an accepted connection) and
//! `["failed", id, code, errno]` (`code` `""` and `errno` 0 for a peer
//! that hung up mid-response, `"HPE"` for one that sent no HTTP). A
//! handle that closed or failed is gone; `keepAlive` is `"1"` or `""`.
//! A request is read whole, its body included, before its event; the
//! body itself is copied out with `__torajs_net_body` before the next
//! event is taken.
//!
//! The event loop: `__torajs_net_wait` answers a promise and, the first
//! time, installs [`NET_SOURCE`] in the net slot of torajs-microtask's
//! host wait sources, beside the other kinds (FinalizationRegistry
//! cleanup, child processes). The host loop asks it for a ready job
//! (fulfil the waiting promise once events are queued), whether it is
//! alive (some socket has output to write, or the module waits and
//! holds a socket), then has it arm its descriptors for the loop's one
//! `poll` and dispatch what that wait found: accept, write, read and
//! cut messages into events. Fulfilling a promise only queues its
//! reactions as microtasks (`torajs-promise`'s `drain_callbacks`), so
//! nothing of the program runs inside the source; the module's loop
//! takes the events with `__torajs_net_next` and waits again while it
//! holds a socket.
//!
//! The runtime sends requests of its own (`fetch`) through the same
//! loop with [`request`]: each one's outcome goes to its [`Sink`] from
//! the ready job instead of becoming an event, the loop counts it as
//! alive while it is pending, and [`abort`] cancels it. One sent
//! `head_first` reaches its sink once the head is whole, and its body
//! goes on to the sink [`attach_body`] gives it.
//!
//! Known limits: only IPv4.
//!
//! An archive member of its own: only a program that imports the
//! module links it.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use torajs_anyvalue::nanbox::{AnyValue, as_void_ptr};
use torajs_buffer::typedarray::{Kind, is_typedarray, kind_of, resolve};
use torajs_syscall::Errno;

mod events;
mod inbound;
mod not_capable;
mod registry;
mod text;

pub use events::errno_code;
pub use inbound::{End, Inbound, Message, Side};
pub use not_capable::__torajs_net_not_capable;
pub use registry::HIGH_WATER;
pub use registry::client::{
    Arrival, BodyOutcome, BodySink, Cancelled, Failure, Outcome, Request, Sink,
};
use registry::{HeadError, Registry};
pub use text::{ipv4, latin1_of_wtf8, pairs, usv};

/// What listen and connect answer for a host that needs a name lookup.
pub const NEEDS_LOOKUP: f64 = -1.0e6;
/// What listen and connect answer in a build without the capability
/// (`--deny-net`), whose link put [`__torajs_net_not_capable`] in their
/// place.
pub const NOT_CAPABLE: f64 = -2.0e6;
/// What a write answers for a handle that is gone.
pub const GONE: f64 = -1.0;
/// What a head answers when HTTP cannot carry it.
pub const REFUSED: f64 = -2.0;
/// `flags` of a send: the data is bytes spelled as a Latin-1 string.
pub const LATIN1: u32 = 1;
/// `flags` of a send: the data goes as one chunk.
pub const CHUNK: u32 = 2;
/// `flags` of a send: the last chunk follows.
pub const LAST: u32 = 4;

#[cfg(not(test))]
unsafe extern "C" {
    fn __torajs_promise_alloc_pending() -> *mut c_void;
    fn __torajs_promise_resolve(p: *mut c_void, value: i64);
    fn __torajs_promise_drop(p: *mut c_void);
    fn __torajs_rc_inc(p: *mut c_void);
    /// torajs-microtask — `kind` 2 is the sockets' slot.
    fn __torajs_host_source_install(kind: u32, src: *const HostSource);
    fn __torajs_wait_set_add(set: *mut c_void, fd: i32, events: i16) -> u32;
    fn __torajs_wait_set_revents(set: *const c_void, slot: u32) -> i16;
}

#[cfg(test)]
unsafe extern "C" fn __torajs_promise_alloc_pending() -> *mut c_void {
    panic!("torajs-net-rt test stub: __torajs_promise_alloc_pending");
}
#[cfg(test)]
unsafe extern "C" fn __torajs_promise_resolve(_p: *mut c_void, _value: i64) {
    panic!("torajs-net-rt test stub: __torajs_promise_resolve");
}
#[cfg(test)]
unsafe extern "C" fn __torajs_promise_drop(_p: *mut c_void) {
    panic!("torajs-net-rt test stub: __torajs_promise_drop");
}
#[cfg(test)]
unsafe extern "C" fn __torajs_rc_inc(_p: *mut c_void) {
    panic!("torajs-net-rt test stub: __torajs_rc_inc");
}
#[cfg(test)]
unsafe extern "C" fn __torajs_host_source_install(_kind: u32, _src: *const HostSource) {
    panic!("torajs-net-rt test stub: __torajs_host_source_install");
}
#[cfg(test)]
unsafe extern "C" fn __torajs_wait_set_add(_set: *mut c_void, _fd: i32, _events: i16) -> u32 {
    panic!("torajs-net-rt test stub: __torajs_wait_set_add");
}
#[cfg(test)]
unsafe extern "C" fn __torajs_wait_set_revents(_set: *const c_void, _slot: u32) -> i16 {
    panic!("torajs-net-rt test stub: __torajs_wait_set_revents");
}

/// torajs-microtask's `HostSource` (C layout).
#[repr(C)]
struct HostSource {
    run_ready: unsafe extern "C" fn() -> i32,
    alive: unsafe extern "C" fn() -> i32,
    arm: unsafe extern "C" fn(set: *mut c_void) -> i32,
    dispatch: unsafe extern "C" fn(set: *const c_void),
}

/// The sockets as a host wait source, installed in the net slot.
static NET_SOURCE: HostSource = HostSource {
    run_ready: net_run_ready,
    alive: net_alive,
    arm: net_arm,
    dispatch: net_dispatch,
};

/// The host source kind of the sockets.
const KIND_NET: u32 = 2;

/// The sockets, made on first use. The JS runtime is single-threaded:
/// a kernel or a [`NET_SOURCE`] entry runs alone, and none keeps the reference past
/// its return.
static REGISTRY: AtomicPtr<Registry> = AtomicPtr::new(core::ptr::null_mut());
/// The promise the module's loop waits on, one reference ours.
static WAITER: AtomicPtr<c_void> = AtomicPtr::new(core::ptr::null_mut());
static SOURCE_INSTALLED: AtomicBool = AtomicBool::new(false);

fn registry() -> &'static mut Registry {
    let mut p = REGISTRY.load(Ordering::Relaxed);
    if p.is_null() {
        p = Box::into_raw(Box::default());
        REGISTRY.store(p, Ordering::Relaxed);
    }
    // SAFETY: made above and never freed; see REGISTRY
    unsafe { &mut *p }
}

fn errno_answer(e: Errno) -> f64 {
    -f64::from(e.0)
}

/// The bytes a `Uint8Array` views right now; anything else, or a
/// detached view, holds none.
///
/// # Safety
/// `v` is a live AnyValue; the slice lives until user code runs.
unsafe fn uint8_bytes<'a>(v: AnyValue) -> &'a mut [u8] {
    if !is_typedarray(v) {
        return &mut [];
    }
    let p = as_void_ptr(v);
    match unsafe { (kind_of(p), resolve(p)) } {
        (Kind::Uint8, Some((base, len))) if len > 0 => unsafe {
            core::slice::from_raw_parts_mut(base, len as usize)
        },
        _ => &mut [],
    }
}

/// # Safety
/// `host` is a live string cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_listen(host: *const u8, port: f64, backlog: f64) -> f64 {
    let Some(addr) = ipv4(&unsafe { text::utf8(host) }) else {
        return NEEDS_LOOKUP;
    };
    match registry().listen(addr, port as u16, backlog as i32) {
        Ok(id) => f64::from(id),
        Err(e) => errno_answer(e),
    }
}

/// # Safety
/// `host` is a live string cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_connect(host: *const u8, port: f64) -> f64 {
    let Some(addr) = ipv4(&unsafe { text::utf8(host) }) else {
        return NEEDS_LOOKUP;
    };
    match registry().connect(addr, port as u16) {
        Ok(id) => f64::from(id),
        Err(e) => errno_answer(e),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __torajs_net_local_port(id: f64) -> f64 {
    match registry().local_port(id as u32) {
        Ok(port) => f64::from(port),
        Err(e) => errno_answer(e),
    }
}

/// # Safety
/// `a`, `b` and `fields` are live string cells.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_head(
    id: f64,
    status: f64,
    a: *const u8,
    b: *const u8,
    fields: *const u8,
    framing: f64,
) -> f64 {
    let (a, b) = unsafe { (text::utf8(a), text::utf8(b)) };
    let packed = unsafe { text::latin1(fields) };
    let fields = pairs(&packed);
    let (Ok(a), Ok(b)) = (core::str::from_utf8(&a), core::str::from_utf8(&b)) else {
        return REFUSED;
    };
    let status = if (0.0..=999.0).contains(&status) {
        status as u16
    } else {
        1
    };
    match registry().head(id as u32, status, a, b, &fields, framing) {
        Ok(left) => left as f64,
        Err(HeadError::Gone) => GONE,
        Err(HeadError::Refused) => REFUSED,
    }
}

fn sent(id: f64, bytes: &[u8], flags: u32) -> f64 {
    let left = registry().send(id as u32, bytes, flags & CHUNK != 0, flags & LAST != 0);
    left.map_or(GONE, |n| n as f64)
}

/// # Safety
/// `data` is a live string cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_send(id: f64, data: *const u8, flags: f64) -> f64 {
    let flags = flags as u32;
    let bytes = if flags & LATIN1 != 0 {
        unsafe { text::latin1(data) }
    } else {
        unsafe { text::utf8(data) }
    };
    sent(id, &bytes, flags)
}

/// # Safety
/// `data` is a live AnyValue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_send_bytes(id: f64, data: AnyValue, flags: f64) -> f64 {
    sent(id, unsafe { uint8_bytes(data) }, flags as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn __torajs_net_close(id: f64) -> f64 {
    registry().close(id as u32);
    0.0
}

/// The promise [`NET_SOURCE`] fulfils with the number of events ready.
///
/// # Safety
/// The promise and microtask runtimes must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_wait() -> *mut c_void {
    unsafe { install() };
    let mut p = WAITER.load(Ordering::Relaxed);
    if p.is_null() {
        p = unsafe { __torajs_promise_alloc_pending() };
        WAITER.store(p, Ordering::Relaxed);
    }
    // the caller's reference; the first stays ours
    unsafe { __torajs_rc_inc(p) };
    p
}

/// Install [`NET_SOURCE`] in the host loop, once.
///
/// # Safety
/// The microtask runtime must be usable.
unsafe fn install() {
    if !SOURCE_INSTALLED.swap(true, Ordering::Relaxed) {
        unsafe { __torajs_host_source_install(KIND_NET, &NET_SOURCE) };
    }
}

/// Send a request of the runtime's own (`fetch`) through the sockets'
/// loop. Its outcome goes to `sink` from the source's
/// ready job, while the loop counts the request as alive.
///
/// # Safety
/// The microtask runtime must be usable.
pub unsafe fn request(req: Request<'_>, sink: Sink) -> u32 {
    unsafe { install() };
    registry().request(req, sink)
}

/// Cancel the request [`request`] answered `id` for: its socket closes
/// at once and its sinks come back uncalled. `None` once they ran.
pub fn abort(id: u32) -> Option<Cancelled> {
    registry().abort(id)
}

/// Send the body of the request on `id`, whose head reached its sink
/// as [`Arrival::Head`], to `sink`, from a later ready job; `sink`
/// comes back when `id` names no such request.
pub fn attach_body(id: u32, sink: BodySink) -> Option<BodySink> {
    registry().attach_body(id, sink)
}

/// The oldest event, or `[]`. A message's body waits for
/// [`__torajs_net_body`].
///
/// # Safety
/// The string and array runtimes must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_next() -> *mut u8 {
    let reg = registry();
    let Some(event) = reg.ready.pop_front() else {
        return unsafe { text::str_array(&[]) };
    };
    let (fields, body) = events::fields(event);
    reg.body = body;
    unsafe { text::str_array(&fields) }
}

/// Copy the body of the event taken last into `dst`, a `Uint8Array`
/// the module made of its length.
///
/// # Safety
/// `dst` is a live AnyValue.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_body(dst: AnyValue) -> f64 {
    let body = core::mem::take(&mut registry().body);
    let out = unsafe { uint8_bytes(dst) };
    let n = out.len().min(body.len());
    out[..n].copy_from_slice(&body[..n]);
    n as f64
}

/// Whether the module waits on the kernels' promise.
fn waiting() -> bool {
    !WAITER.load(Ordering::Relaxed).is_null()
}

/// The ready job: hand a request's outcome to its sink, or fulfil the
/// waiting promise once events are queued (1), else none (0). It queues the promise's reactions and runs
/// nothing of the program, so it never throws.
unsafe extern "C" fn net_run_ready() -> i32 {
    let reg = registry();
    let waiter = WAITER.load(Ordering::Relaxed);
    if waiter.is_null() || reg.ready.is_empty() {
        // a request's sink settles a promise and may send the next
        // request; the registry is not borrowed while it runs
        let Some(job) = reg.completed() else {
            return 0;
        };
        job.run();
        return 1;
    }
    WAITER.store(core::ptr::null_mut(), Ordering::Relaxed);
    let n = reg.ready.len() as f64;
    unsafe {
        __torajs_promise_resolve(waiter, n.to_bits() as i64);
        __torajs_promise_drop(waiter);
    }
    1
}

/// Alive exactly while [`net_arm`] adds a descriptor or a limit: a
/// socket with output to write, or any open socket while the module
/// waits.
unsafe extern "C" fn net_alive() -> i32 {
    i32::from(registry().has_wants(waiting()))
}

/// Add the sockets' descriptors to the wait; a limit only while a
/// listener rests.
unsafe extern "C" fn net_arm(set: *mut c_void) -> i32 {
    registry().arm(waiting(), |fd, events| unsafe {
        __torajs_wait_set_add(set, fd, events)
    })
}

/// Act on what the wait found; whole messages become events, which
/// the next [`net_run_ready`] hands to the module.
unsafe extern "C" fn net_dispatch(set: *const c_void) {
    registry().dispatch(|slot| unsafe { __torajs_wait_set_revents(set, slot) });
}

/// The name Node gives socket errno `errno` (`ECONNREFUSED`).
///
/// # Safety
/// The string runtime must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_net_code(errno: f64) -> *mut u8 {
    unsafe { text::latin1_str(errno_code(errno as i32).as_bytes()) }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_client;
