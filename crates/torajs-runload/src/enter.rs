//! Handing the process to the program: undo what tr's Rust runtime
//! set up for itself, then call `_main` the way dyld does and leave
//! through the runtime's exit.

use std::ffi::{CString, c_char, c_int};

use crate::sys;

/// Rust's runtime ignores SIGPIPE and catches SIGSEGV / SIGBUS on an
/// alternate stack to report stack overflow. A compiled program runs
/// with the default dispositions (its std init never runs), so a
/// closed pipe or an overflow must kill it by that signal here too.
fn default_signals() {
    let dfl = sys::SigAction {
        handler: sys::SIG_DFL,
        mask: 0,
        flags: 0,
    };
    for sig in [sys::SIGPIPE, sys::SIGSEGV, sys::SIGBUS] {
        // SAFETY: `dfl` is a complete `struct sigaction`, and a null old action is allowed
        unsafe { sys::sigaction(sig, &dfl, std::ptr::null_mut()) };
    }
    let off = sys::StackT {
        sp: std::ptr::null_mut(),
        size: 0,
        flags: sys::SS_DISABLE,
    };
    // SAFETY: SS_DISABLE with a null old stack only turns the alternate stack off
    unsafe { sys::sigaltstack(&off, std::ptr::null_mut()) };
}

type Main = unsafe extern "C" fn(c_int, *const *const c_char, *const *const c_char) -> c_int;
type Exit = unsafe extern "C" fn(i64) -> !;

/// Call the program's `_main(argc, argv, envp)` at `entry` with this
/// process's environment, then the runtime's `__torajs_process_exit`
/// at `exit` with what it returned.
///
/// # Safety
///
/// `entry` and `exit` are the placed program's entry and the placed
/// image's exit, every import bound.
pub unsafe fn enter(entry: u64, exit: u64, argv: &[CString]) -> ! {
    default_signals();
    let mut ptrs: Vec<*const c_char> = argv.iter().map(|a| a.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    // SAFETY: `_NSGetEnviron` returns the address of the process's `environ`, always
    // valid; `entry` and `exit` are the placed program's `_main` and the placed
    // image's `__torajs_process_exit`, with these C signatures (the caller's
    // contract)
    let envp = unsafe { *sys::_NSGetEnviron() };
    let main: Main = unsafe { std::mem::transmute(entry as usize) };
    let exit: Exit = unsafe { std::mem::transmute(exit as usize) };
    // SAFETY: `ptrs` is NULL-terminated and points into `argv`, which outlives the call
    let ret = unsafe { main(argv.len() as c_int, ptrs.as_ptr(), envp) };
    // SAFETY: the program returned, so the runtime it ran on is still placed
    unsafe { exit(i64::from(ret)) }
}
