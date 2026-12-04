//! Bug-327 C2.5 — uncaught-throw exit path. Extracted from
//! [`crate`] as the rotation-196 file-size sweep (parent had drifted
//! to 512 prod LOC; rotation 185 audit registered it at 512). The
//! synthesized main's throw-propagate branch calls
//! `__torajs_uncaught_exit`, which reads the pending throw atomics,
//! renders it (Str payload / Error `name: message` / placeholder) to
//! stderr via `__torajs_syscall_write`, and leaves with exit code 1.
//!
//! `#[unsafe(no_mangle)]` on the extern symbol means the linker
//! finds it regardless of Rust module path — no re-export needed
//! for the AOT `ssa_lower_stmt_throw` / `ssa_lower_main_exit`
//! consumers.

use crate::{ANY_TAG_HEAP, STR_HDR_SIZE, STR_LEN_OFF, THROW_ACTIVE, THROW_TAG, THROW_VALUE};
use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicI64, AtomicPtr, Ordering};

unsafe extern "C" {
    /// Raw fd write — syscall shim (torajs-syscall).
    fn __torajs_syscall_write(fd: i32, buf: *const u8, n: usize) -> isize;
    /// torajs-process — flush, then the exit syscall; never returns.
    fn __torajs_process_exit(code: i64) -> !;
    /// torajs-anyvalue — an error instance's `name` resolved through
    /// its own slot and then the class prototype chain (§20.5.3.2 puts
    /// the class name on `<C>.prototype`, so the slot normally holds
    /// the own-absence sentinel). Borrowed Str; never NULL.
    fn __torajs_error_name_get(obj: *const u8) -> *const u8;
    /// torajs-str — own-absence sentinel identity probe. The `message`
    /// slot holds that cell when the ctor got none (§20.5.1.1), and
    /// its payload text is literally "undefined", so a raw length read
    /// reported `Error: undefined` where the omit-empty rule below
    /// wants a bare `Error`.
    fn __torajs_str_is_undef(p: *const u8) -> i64;
}

// The Error-instance rendering seam (RFC 20260824-s2-5 刀 4 A6).
// Its default definition lives in `torajs-dispatch`; the link shadows
// it with a loud-reject stub when `__torajs_register_native_error`'s
// text is dead — no error class was injected, so no cell in the
// artifact can carry FLAG_ERROR (the flag is set only by the
// codegen'd `__new_<C>` factories of Error-derived classes, and the
// runtime raises natives through those same registered factories,
// falling back to a bare Str when none is registered). The name /
// prototype-chain resolver behind the branch is the reporter's only
// edge into the generic value world. Unit-test binaries of this crate
// carry no dispatch member, so they bridge to the impl directly.
#[cfg(not(test))]
unsafe extern "C" {
    fn __torajs_uncaught_error_render_slow(p: *const u8);
}
#[cfg(test)]
unsafe fn __torajs_uncaught_error_render_slow(p: *const u8) {
    unsafe { __torajs_uncaught_error_render_impl(p) }
}

/// Heap type_tag discriminant for Str blocks (`torajs_rc::Tag::Str`).
/// torajs-throw has no upstream crate deps, so the value is
/// mirrored, not imported — same convention as [`ANY_TAG_HEAP`].
const HEAP_TAG_STR: u16 = torajs_abi::Tag::Str as u16;
/// Heap type_tag discriminant for class instances (`torajs_rc::Tag::Obj`).
const HEAP_TAG_OBJ: u16 = torajs_abi::Tag::Obj as u16;
/// Header flags field offset (`torajs_rc::HeapHeader::flags`, u16 @+6).
const HDR_FLAGS_OFF: usize = torajs_abi::HEADER_FLAGS_OFF;
/// `torajs_rc::FLAG_ERROR` — set on Error-derived class instances by
/// ssa_lower's `__new_<C>` factory codegen.
const FLAG_ERROR: u16 = torajs_abi::FLAG_ERROR;
/// Only `message` is read at its offset: `name` goes through the
/// resolver, since its slot normally carries the own-absence sentinel.
const OBJ_MESSAGE_OFF: usize = torajs_abi::error::MESSAGE_OFF;

/// Write a Str block's payload bytes to stderr. `str_ptr` points at a
/// Str heap object (`[header:8][len:8][bytes:N]`). Null / empty → no-op.
///
/// # Safety
///
/// `str_ptr` must be null or a live Str block. The uncaught reporter is
/// the last line of defense at crash time, so a partially-constructed
/// throw value (null field) is tolerated rather than dereferenced.
unsafe fn write_str_to_stderr(str_ptr: *const u8) {
    if str_ptr.is_null() {
        return;
    }
    let len = unsafe { (str_ptr.add(STR_LEN_OFF) as *const u32).read() } as usize;
    if len > 0 {
        unsafe { __torajs_syscall_write(2, str_ptr.add(STR_HDR_SIZE), len) };
    }
}

/// Report the pending throw to stderr and yield exit code 1. Called
/// by the synthesized main's throw-propagate branch (a throw that
/// escaped every user frame — `emit_throw_check_inner` with `is_main_fn`
/// and an empty try stack). Pre-fix that branch ret'd the I32
/// sentinel 0: a crashing program exited clean and the silent-wrong
/// poisoned every exit-code consumer (test262 runner included).
///
/// Rendering: a thrown Str prints its payload; an Error-derived class
/// instance (FLAG_ERROR set by ssa_lower's factory codegen) prints
/// `name: message` from the Error layout prefix; every other shape
/// (plain objects, numbers, ...) prints a placeholder. Number rendering
/// parity with bun's report is tracked in RFC
/// 20260613-test262-bug327-root-causes.
///
/// # Safety
///
/// `extern "C"` ABI. When the pending tag says Heap the value slot
/// must hold a live heap pointer (the throw machinery's invariant).
/// The Error-instance branch of the report: `name: message` from the
/// Error layout prefix (message=field0, name=field1, both Str
/// pointers). The `: message` suffix is omitted when the message is
/// empty — matching the Error.prototype.stack / bun first-line shape
/// ("Error", not "Error: "). §20.5.3.2 — the instance's `name` slot
/// normally holds the own-absence sentinel (the class name lives on
/// `<C>.prototype`), so a raw read printed the sentinel's own text,
/// "undefined"; the resolver answers an assigned own name or the
/// prototype's.
///
/// # Safety
/// `p` is a live `Tag::Obj` cell carrying FLAG_ERROR.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_uncaught_error_render_impl(p: *const u8) {
    let name_ptr = unsafe { __torajs_error_name_get(p) };
    let msg_ptr = unsafe { (p.add(OBJ_MESSAGE_OFF) as *const usize).read() } as *const u8;
    unsafe { write_str_to_stderr(name_ptr) };
    let msg_len = if msg_ptr.is_null() || unsafe { __torajs_str_is_undef(msg_ptr) } != 0 {
        0usize
    } else {
        unsafe { (msg_ptr.add(STR_LEN_OFF) as *const u32).read() as usize }
    };
    if msg_len > 0 {
        unsafe { __torajs_syscall_write(2, b": ".as_ptr(), 2) };
        unsafe { write_str_to_stderr(msg_ptr) };
    }
}

/// The throw that escaped `main`: write the uncaught banner to stderr
/// and leave through `__torajs_process_exit` with 1 (0 when no throw
/// is pending). One call per escape site, where a code to return and
/// a second call to exit with it would be two. When the throw was held
/// out of the slot while the queue ran ([`__torajs_uncaught_run_jobs`]),
/// only one error is reported, as node does: a throw a job left
/// pending surfaced before the held one would be reported, so it is
/// reported alone; otherwise the held one is. Neither is released, as
/// the process ends. A queueMicrotask callback that throws calls this
/// from its job, so the queue stops there.
///
/// # Safety
///
/// No preconditions: the entry reads the throw slots and writes the
/// uncaught banner to stderr. Unsafe for the uniform extern signature
/// of the runtime surface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_uncaught_exit() -> ! {
    if THROW_ACTIVE.load(Ordering::Relaxed) == 0 {
        if HELD.load(Ordering::Relaxed) == 0 {
            unsafe { __torajs_process_exit(0) }
        }
        let tag = HELD_TAG.load(Ordering::Relaxed);
        let value = HELD_VALUE.load(Ordering::Relaxed);
        unsafe { crate::__torajs_throw_set(tag, value) };
    }
    unsafe { render_pending() };
    unsafe { __torajs_process_exit(1) }
}

/// The throw [`__torajs_uncaught_run_jobs`] took out of the slot, and
/// whether it did.
static HELD: AtomicI64 = AtomicI64::new(0);
static HELD_TAG: AtomicI64 = AtomicI64::new(0);
static HELD_VALUE: AtomicI64 = AtomicI64::new(0);

/// The program's job checkpoint (torajs-microtask's
/// `__torajs_host_jobs_run_ready`, which never waits), installed by the queue's first
/// job and by the first host job kind: a program that never queues a
/// job links none of the queue, and its uncaught end runs nothing.
static JOBS_RUN: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

/// Install the job checkpoint [`__torajs_uncaught_run_jobs`] runs
/// (idempotent).
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_uncaught_jobs_install(run: unsafe extern "C" fn()) {
    JOBS_RUN.store(run as *mut c_void, Ordering::Relaxed);
}

/// A throw escaped the top level of the module: its evaluation rejects
/// (§16.2.1.5.3), the jobs already queued still run (§9.5
/// HostEnqueuePromiseJob), and the host reports the error after them.
/// The throw is held out of the slot while they run, so no job's throw
/// check takes it as its own; [`__torajs_uncaught_exit`] reports it
/// after. As in node, the report ends the process before any rejection
/// left unhandled is reported.
///
/// # Safety
/// A throw is pending; runs the queued jobs' code.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_uncaught_run_jobs() {
    HELD_TAG.store(THROW_TAG.load(Ordering::Relaxed), Ordering::Relaxed);
    HELD_VALUE.store(THROW_VALUE.load(Ordering::Relaxed), Ordering::Relaxed);
    HELD.store(1, Ordering::Relaxed);
    THROW_ACTIVE.store(0, Ordering::Relaxed);
    let hook = JOBS_RUN.load(Ordering::Relaxed);
    if !hook.is_null() {
        // SAFETY: only `__torajs_uncaught_jobs_install` stores here.
        let run = unsafe { core::mem::transmute::<*mut c_void, unsafe extern "C" fn()>(hook) };
        unsafe { run() };
    }
}

/// A host job (a timer, an immediate) threw at the program's exit
/// checkpoint: as in bun, the jobs ready without waiting still run, with
/// the throw held out of the slot, and it is put back after them for the
/// end to report, unless one of them left a throw of its own.
///
/// # Safety
/// As [`__torajs_uncaught_run_jobs`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_uncaught_job_threw() {
    unsafe { __torajs_uncaught_run_jobs() };
    HELD.store(0, Ordering::Relaxed);
    if THROW_ACTIVE.load(Ordering::Relaxed) == 0 {
        let tag = HELD_TAG.load(Ordering::Relaxed);
        let value = HELD_VALUE.load(Ordering::Relaxed);
        unsafe { crate::__torajs_throw_set(tag, value) };
    }
}

/// The end of a throw that escaped the top level, after its site
/// dropped what it owns: [`__torajs_uncaught_run_jobs`], then
/// [`__torajs_uncaught_exit`]. The site makes one call that does not
/// return, as it did when it left before the jobs ran.
///
/// # Safety
/// As [`__torajs_uncaught_run_jobs`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_uncaught_end() -> ! {
    unsafe {
        __torajs_uncaught_run_jobs();
        __torajs_uncaught_exit()
    }
}

/// The report of a throw that escaped the top level of a program whose
/// injected `process` object runs `exit` listeners after it: the queued
/// jobs run first, as under [`__torajs_uncaught_end`], then the banner.
/// A job that threw leaves its own throw pending, and that one is
/// reported instead, as [`__torajs_uncaught_exit`] does. The slot is
/// left clear, so the listeners run with no throw pending; the value
/// lives until the process ends right after them.
///
/// # Safety
/// A throw is pending; runs the queued jobs' code.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_uncaught_report() {
    unsafe { __torajs_uncaught_run_jobs() };
    if THROW_ACTIVE.load(Ordering::Relaxed) == 0 {
        THROW_TAG.store(HELD_TAG.load(Ordering::Relaxed), Ordering::Relaxed);
        THROW_VALUE.store(HELD_VALUE.load(Ordering::Relaxed), Ordering::Relaxed);
    }
    HELD.store(0, Ordering::Relaxed);
    unsafe { render_pending() };
    THROW_ACTIVE.store(0, Ordering::Relaxed);
}

/// The uncaught banner of the pending throw, on stderr.
///
/// # Safety
/// A throw is pending.
unsafe fn render_pending() {
    const PREFIX: &[u8] = b"error: uncaught ";
    unsafe { __torajs_syscall_write(2, PREFIX.as_ptr(), PREFIX.len()) };
    let tag = THROW_TAG.load(Ordering::Relaxed);
    let value = THROW_VALUE.load(Ordering::Relaxed);
    let mut printed = false;
    if tag == ANY_TAG_HEAP && value != 0 {
        let p = value as *const u8;
        // type_tag lives at offset +4 in the universal heap header.
        let heap_tag = unsafe { (p.add(4) as *const u16).read() };
        if heap_tag == HEAP_TAG_STR {
            unsafe { write_str_to_stderr(p) };
            printed = true;
        } else if heap_tag == HEAP_TAG_OBJ {
            // Error-derived instances carry FLAG_ERROR (set at the
            // `__new_<C>` factory). Render `name: message` from the
            // Error layout prefix (message=field0, name=field1, both
            // Str pointers). The `: message` suffix is omitted when the
            // message is empty — matching the Error.prototype.stack /
            // bun first-line shape ("Error", not "Error: ").
            let flags = unsafe { (p.add(HDR_FLAGS_OFF) as *const u16).read() };
            if flags & FLAG_ERROR != 0 {
                unsafe { __torajs_uncaught_error_render_slow(p) };
                printed = true;
            }
        }
    }
    if !printed {
        const PLACEHOLDER: &[u8] = b"exception";
        unsafe { __torajs_syscall_write(2, PLACEHOLDER.as_ptr(), PLACEHOLDER.len()) };
    }
    unsafe { __torajs_syscall_write(2, b"\n".as_ptr(), 1) };
}
