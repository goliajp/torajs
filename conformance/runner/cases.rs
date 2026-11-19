//! Discovering conformance cases and what each one expects.

use crate::die;
use crate::normalize::{NORMALIZE_MARKER, Normalize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub(crate) struct Case {
    pub(crate) name: String,
    pub(crate) src: PathBuf,
    pub(crate) expected_override: Option<PathBuf>,
    /// the exit status bun, `tr run` and the AOT binary must all end
    /// with; a case declares a non-zero one in its leading comment
    pub(crate) expected_exit: i32,
    /// the spec clause a case cites for ending with a status bun does
    /// not; without one, bun ending otherwise than declared is a failure
    pub(crate) bun_differs: Option<String>,
    /// the run-to-run varying output the case asks to rewrite before
    /// its outputs are compared
    pub(crate) normalize: Option<Normalize>,
    /// the flags `tr run` and `tr build` take for this case; bun has
    /// none of them, so such a case declares its expected output
    pub(crate) build_flags: Vec<String>,
}

/// The marker a case writes in its leading `//` comment block to
/// declare a non-zero exit status, e.g. `// exit-code: 1`.
const EXIT_MARKER: &str = "exit-code:";

/// The status tr exits with when the compiler panics.
const INTERNAL_ERROR_EXIT: i32 = 70;

/// The marker a case writes in the same block when it ends on purpose
/// with a status bun does not, followed by the spec clause it rests on,
/// e.g. `// bun-differs: ECMA-262 §16.1.7 early errors`.
const BUN_DIFFERS_MARKER: &str = "bun-differs:";

/// The marker for the tr flags a case is built with, e.g.
/// `// build-flags: --deny-net`.
const BUILD_FLAGS_MARKER: &str = "build-flags:";

/// The flags a case may be built with.
const BUILD_FLAGS: [&str; 1] = ["--deny-net"];

/// The target's name as `process.platform` reports it. The runner
/// builds and runs for the host, so the host is the target.
const TARGET_PLATFORM: &str = if cfg!(target_os = "macos") {
    "darwin"
} else if cfg!(target_os = "linux") {
    "linux"
} else if cfg!(target_os = "windows") {
    "win32"
} else {
    "unknown"
};

/// The output a case declares instead of bun's: `<stem>.<platform>.expected`
/// for a case whose output depends on the platform it runs on, else
/// `<stem>.expected`. A case without the file for the target keeps the
/// next oracle in line, so one written only for linux leaves the
/// darwin run on live bun.
fn expected_override(src: &Path, platform: &str) -> Option<PathBuf> {
    [format!("{platform}.expected"), "expected".to_string()]
        .into_iter()
        .map(|ext| src.with_extension(ext))
        .find(|p| p.is_file())
}

pub(crate) fn collect_cases(dir: &Path) -> Vec<Case> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => die(&format!("read_dir {}: {e}", dir.display())),
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    paths.sort();
    let mut out = Vec::new();
    // a name is a case's identity in reports and filters, and
    // `foo.ts` beside `foo.tsx` would also share `foo.expected`
    let mut named: std::collections::HashMap<String, PathBuf> = std::collections::HashMap::new();
    for p in paths {
        // A directory is one multi-file case named after it: bun and
        // tr both run `<dir>/main.ts`, which imports its siblings, and
        // its override lives at `<dir>/main.expected`.
        let (name, src) = if p.is_dir() {
            let main_ts = p.join("main.ts");
            if !main_ts.is_file() {
                continue;
            }
            (file_name(&p, |p| p.file_name()), main_ts)
        } else if p
            .extension()
            .is_some_and(|e| e == "ts" || e == "cts" || e == "tsx" || e == "jsx")
        {
            // `.cts` rides the sloppy script goal on both sides, `.tsx` /
            // `.jsx` the TSX dialect
            (file_name(&p, |p| p.file_stem()), p)
        } else {
            continue;
        };
        if let Some(prev) = named.insert(name.clone(), src.clone()) {
            die(&format!(
                "case name {name} is taken by both {} and {}",
                prev.display(),
                src.display()
            ));
        }
        let text = match std::fs::read_to_string(&src) {
            Ok(text) => text,
            Err(e) => die(&format!("read {}: {e}", src.display())),
        };
        let (expected_exit, bun_differs) = match (declared_exit(&text), declared_bun_differs(&text))
        {
            (Ok(code), Ok(clause)) => (code, clause),
            (Err(e), _) | (_, Err(e)) => die(&format!("{}: {e}", src.display())),
        };
        let normalize = leading_marker(&text, NORMALIZE_MARKER)
            .map(crate::normalize::parse)
            .transpose()
            .unwrap_or_else(|e| die(&format!("{}: {e}", src.display())));
        let build_flags =
            declared_build_flags(&text).unwrap_or_else(|e| die(&format!("{}: {e}", src.display())));
        let expected_override = expected_override(&src, TARGET_PLATFORM);
        if !build_flags.is_empty() && expected_override.is_none() {
            die(&format!(
                "{}: a case with `{BUILD_FLAGS_MARKER}` declares its expected output",
                src.display()
            ));
        }
        out.push(Case {
            name,
            expected_override,
            src,
            expected_exit,
            bun_differs,
            normalize,
            build_flags,
        });
    }
    out
}

fn file_name(p: &Path, part: fn(&Path) -> Option<&std::ffi::OsStr>) -> String {
    part(p).and_then(|s| s.to_str()).unwrap_or("?").to_string()
}

/// The exit status declared in the case's leading comment block, 0
/// when it declares none. Only the block of `//` lines the file starts
/// with is read, so a program that merely prints the marker does not
/// declare anything; a marker that does not parse is an error rather
/// than a silent 0. 70 is the status tr ends with on an internal
/// error, so a case declaring it would pass on a compiler panic.
fn declared_exit(text: &str) -> Result<i32, String> {
    if let Some(rest) = leading_marker(text, EXIT_MARKER) {
        return match rest.trim().parse::<i32>() {
            Ok(INTERNAL_ERROR_EXIT) => Err(format!(
                "`{EXIT_MARKER}` {INTERNAL_ERROR_EXIT} is tr's internal error exit; a case cannot expect it"
            )),
            Ok(code) if (0..=255).contains(&code) => Ok(code),
            _ => Err(format!(
                "`{EXIT_MARKER}` expects 0..=255, got `{}`",
                rest.trim()
            )),
        };
    }
    Ok(0)
}

/// The spec clause after `bun-differs:` in the leading comment block.
/// The clause must name the spec (`§`, `sec-` or `ECMA-262`): the
/// marker turns a disagreement with bun into a skip, and one that
/// cites nothing would hide a wrong declaration the same way a skip
/// on every mismatch did.
fn declared_bun_differs(text: &str) -> Result<Option<String>, String> {
    let Some(rest) = leading_marker(text, BUN_DIFFERS_MARKER) else {
        return Ok(None);
    };
    let clause = rest.trim();
    if ["§", "sec-", "ECMA-262"].iter().any(|k| clause.contains(k)) {
        Ok(Some(clause.to_string()))
    } else {
        Err(format!(
            "`{BUN_DIFFERS_MARKER}` must cite a spec clause (§, sec- or ECMA-262), got `{clause}`"
        ))
    }
}

/// The flags after `build-flags:` in the leading comment block, each
/// one of [`BUILD_FLAGS`].
fn declared_build_flags(text: &str) -> Result<Vec<String>, String> {
    let Some(rest) = leading_marker(text, BUILD_FLAGS_MARKER) else {
        return Ok(Vec::new());
    };
    let flags: Vec<String> = rest.split_whitespace().map(str::to_string).collect();
    match flags.iter().find(|f| !BUILD_FLAGS.contains(&f.as_str())) {
        Some(f) => Err(format!(
            "`{BUILD_FLAGS_MARKER}` takes {}, got `{f}`",
            BUILD_FLAGS.join(", ")
        )),
        None if flags.is_empty() => Err(format!("`{BUILD_FLAGS_MARKER}` names no flag")),
        None => Ok(flags),
    }
}

/// The text after `marker` on a line of the `//` block the file starts
/// with, so a program that merely prints a marker declares nothing.
fn leading_marker<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let comment = line.strip_prefix("//")?;
        if let Some(rest) = comment.trim().strip_prefix(marker) {
            return Some(rest);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{declared_build_flags, declared_bun_differs, declared_exit, expected_override};

    #[test]
    fn the_target_platform_file_comes_before_the_shared_one() {
        let dir = std::env::temp_dir().join(format!("torajs-conf-exp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("case.ts");
        let linux = dir.join("case.linux.expected");
        let shared = dir.join("case.expected");
        assert_eq!(expected_override(&src, "linux"), None);
        std::fs::write(&linux, "linux\n").unwrap();
        assert_eq!(expected_override(&src, "linux"), Some(linux.clone()));
        assert_eq!(expected_override(&src, "darwin"), None);
        std::fs::write(&shared, "any\n").unwrap();
        assert_eq!(expected_override(&src, "linux"), Some(linux));
        assert_eq!(expected_override(&src, "darwin"), Some(shared));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reads_the_marker_from_the_leading_comment_block() {
        let src =
            "// the reporter prints and the process ends with 1\n//\n// exit-code: 1\nthrow 1;\n";
        assert_eq!(declared_exit(src), Ok(1));
    }

    #[test]
    fn defaults_to_zero_and_ignores_markers_after_code() {
        assert_eq!(declared_exit("// a case\nconsole.log(1);\n"), Ok(0));
        assert_eq!(declared_exit("console.log(1);\n// exit-code: 3\n"), Ok(0));
        assert_eq!(declared_exit(""), Ok(0));
    }

    #[test]
    fn rejects_a_marker_that_does_not_parse() {
        assert!(declared_exit("// exit-code: one\n").is_err());
        assert!(declared_exit("// exit-code: 256\n").is_err());
    }

    #[test]
    fn refuses_a_case_that_expects_the_internal_error_exit() {
        let err = declared_exit("// a case\n// exit-code: 70\nthrow 1;\n").unwrap_err();
        assert!(err.contains("internal error"), "{err}");
        assert_eq!(declared_exit("// exit-code: 71\n"), Ok(71));
    }

    #[test]
    fn a_bun_differs_marker_must_cite_the_spec() {
        let src = "// exit-code: 1\n// bun-differs: ECMA-262 §16.1.7\nthrow 1;\n";
        assert_eq!(
            declared_bun_differs(src),
            Ok(Some("ECMA-262 §16.1.7".to_string()))
        );
        assert_eq!(declared_bun_differs("// a case\n"), Ok(None));
        assert!(declared_bun_differs("// bun-differs: bun is wrong\n").is_err());
    }

    #[test]
    fn build_flags_are_read_and_checked() {
        let src = "// a case\n// build-flags: --deny-net\nfetch(\"x\");\n";
        assert_eq!(
            declared_build_flags(src),
            Ok(vec!["--deny-net".to_string()])
        );
        assert_eq!(declared_build_flags("// a case\n"), Ok(Vec::new()));
        assert!(declared_build_flags("// build-flags: --no-strip\n").is_err());
        assert!(declared_build_flags("// build-flags:\n").is_err());
    }
}
