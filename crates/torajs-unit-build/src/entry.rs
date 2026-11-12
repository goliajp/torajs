//! What the entry file's name decides: its goal, its grammar and the
//! directory its imports resolve against; and how a diagnostic about
//! it prints.

use std::path::{Path, PathBuf};
use torajs_core::parser::Dialect;

/// RFC 20260810-sloppy-goal-arguments S1 — bun's file-extension goal
/// mapping: a `.cts` input compiles under the CommonJS sloppy-script
/// goal. Stdin (`-`) and every other extension stay on the default
/// always-strict module goal.
pub fn sloppy_goal_for(file_arg: &str) -> bool {
    file_arg.ends_with(".cts")
}

/// The grammar the entry file's extension picks: `.tsx` / `.jsx` parse
/// under the TSX dialect, stdin and every other extension as TypeScript.
pub fn dialect_of(entry: Option<&Path>) -> Dialect {
    entry.map_or(Dialect::Ts, Dialect::of_path)
}

/// Print the checker's rejection of the file `path` (`-`: stdin). A
/// diagnostic with its own `error[code]` head prints as it is, its
/// `  --> line:col` place prefixed with the file; any other one after
/// `type error:`.
pub fn print_type_error(e: &str, path: &str) {
    print_diagnostic(e, path, "error[", "type error");
}

/// Print a non-fatal diagnostic of the file `path`: one with its own
/// `warning[code]` head as [`print_type_error`] prints an `error[code]`
/// one, any other after `warning:`.
pub fn print_warning(w: &str, path: &str) {
    print_diagnostic(w, path, "warning[", "warning");
}

fn print_diagnostic(d: &str, path: &str, coded: &str, plain: &str) {
    if !d.starts_with(coded) {
        eprintln!("{plain}: {d}");
        return;
    }
    let file = if path == "-" { "<stdin>" } else { path };
    eprintln!("{}", d.replacen("\n  --> ", &format!("\n  --> {file}:"), 1));
}

/// Directory that relative `import` paths resolve against. For a file
/// argument, that's the file's parent directory (canonicalized so
/// `import "./x"` and `import "x"` from `./bench/foo.ts` both land at
/// the same absolute path). For stdin, fall back to the current
/// working directory — `import "./x"` from stdin means `./x` from
/// `cwd`.
pub fn base_dir_for(file_arg: &str) -> PathBuf {
    if file_arg == "-" {
        return std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    }
    let p = PathBuf::from(file_arg);
    let parent = p.parent().filter(|p| !p.as_os_str().is_empty());
    let dir = match parent {
        Some(d) => d.to_path_buf(),
        None => PathBuf::from("."),
    };
    dir.canonicalize().unwrap_or(dir)
}
