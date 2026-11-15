//! The event loop census's hook (`--cfg torajs_census`, see
//! torajs-microtask's `host::stats`): a call on a socket that answered
//! `EAGAIN` reports itself; the calls themselves are counted by system
//! call number. Without the cfg the hook is empty and inlined away.

use torajs_syscall::Errno;

#[cfg(all(torajs_census, not(test)))]
unsafe extern "C" {
    /// torajs-microtask — counts one `EAGAIN`.
    fn __torajs_loop_census_eagain();
}

/// One call on a socket made, answering `got`.
#[inline(always)]
pub(crate) fn io<T>(got: &Result<T, Errno>) {
    #[cfg(all(torajs_census, not(test)))]
    if matches!(got, Err(Errno(torajs_syscall::spawn::EAGAIN))) {
        unsafe { __torajs_loop_census_eagain() };
    }
    #[cfg(not(all(torajs_census, not(test))))]
    let _ = got;
}

/// One accept made, answering `got` (`Ok(None)`: none pending, which
/// is `EAGAIN`).
#[inline(always)]
pub(crate) fn accept(got: &Result<Option<i32>, Errno>) {
    #[cfg(all(torajs_census, not(test)))]
    if matches!(got, Ok(None) | Err(Errno(torajs_syscall::spawn::EAGAIN))) {
        unsafe { __torajs_loop_census_eagain() };
    }
    #[cfg(not(all(torajs_census, not(test))))]
    let _ = got;
}
