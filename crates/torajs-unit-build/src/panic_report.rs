//! How tr reports a panic: one classified first line on stderr, then
//! an exit code callers can key on.
//!
//! | payload | first line | exit |
//! |---|---|---:|
//! | [`Unsupported`] | `not yet supported: <feature>` | 3 |
//! | anything else | `internal error: <message> [<file>:<line>]` | 70 |
//!
//! The hook exits itself: release builds abort on panic, so nothing
//! past the hook would see the payload, and an abort carries no code.
//! A caller has to see both the exit code and the `internal error:`
//! line to call it one, since a program `tr run` executes may exit 70
//! on its own.

use torajs_core::unsupported::Unsupported;

/// Exit code of an internal error (`EX_SOFTWARE`).
pub const INTERNAL_ERROR_EXIT: i32 = 70;

/// Exit code of a named feature tr does not implement yet.
pub const UNSUPPORTED_EXIT: i32 = 3;

/// Replace the panic hook with tr's report-and-exit hook.
pub fn install() {
    std::panic::set_hook(Box::new(|info| {
        let payload = info.payload();
        if let Some(Unsupported(feature)) = payload.downcast_ref::<Unsupported>() {
            eprintln!("not yet supported: {feature}");
            std::process::exit(UNSUPPORTED_EXIT);
        }
        let msg = if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "panic with a non-string payload".to_string()
        };
        let at = info
            .location()
            .map(|l| format!(" [{}:{}]", l.file(), l.line()))
            .unwrap_or_default();
        // the location stays on the first line, which is the one
        // callers read; a multi-line message continues below it
        let (first, rest) = msg.split_once('\n').unwrap_or((&msg, ""));
        eprintln!("internal error: {first}{at}");
        if !rest.is_empty() {
            eprintln!("{rest}");
        }
        std::process::exit(INTERNAL_ERROR_EXIT);
    }));
}
