//! The two kernels behind the `process` members that ask the host
//! something: one answers text (`execPath`), the other a number (`pid`,
//! the outcome of `kill`). The injected `process` object names each
//! question by its index below. Beside them, the kernels behind the
//! paths of `import.meta`.
//!
//! An archive member of its own: every program links the
//! torajs-process member for its argv entry, so code living there
//! costs every build, and these kernels are reached only from a
//! program that reads one of those members.

mod import_meta;

use torajs_process::os_str::alloc_str;

/// The text fact `which` as a fresh Str: 0 is the running executable's
/// canonical absolute path. Empty when the host does not answer.
///
/// # Safety
/// The torajs-str pool must be usable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_procx_text(which: f64) -> *mut u8 {
    let mut buf = [0u8; 4096];
    let n = match which as i64 {
        0 => torajs_syscall::self_exe_realpath(&mut buf).unwrap_or(0),
        _ => 0,
    };
    unsafe { alloc_str(&buf[..n]) }
}

/// The number `which` asks for: 0 is this process's id; 1 sends signal
/// `b` to process `a` and answers 0, or the errno the kernel refused
/// with. Anything else answers 0.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_procx_number(which: f64, a: f64, b: f64) -> f64 {
    number(which as i64, a, b)
}

fn number(which: i64, a: f64, b: f64) -> f64 {
    match which {
        0 => f64::from(torajs_syscall::getpid()),
        1 => match torajs_syscall::kill(a as i32, b as i32) {
            Ok(()) => 0.0,
            Err(e) => f64::from(e.0),
        },
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn the_pid_is_this_process() {
        assert_eq!(number(0, 0.0, 0.0), f64::from(std::process::id()));
    }

    #[test]
    fn kill_answers_zero_or_the_errno() {
        let me = f64::from(std::process::id());
        assert_eq!(number(1, me, 0.0), 0.0);
        // ESRCH
        assert_eq!(number(1, 99_999_999.0, 0.0), 3.0);
        // EINVAL: no signal has this number
        assert_eq!(number(1, me, 999.0), 22.0);
    }
}
