//! The files `tr test` runs, Node's default test patterns, and the
//! files `tr bench` runs, vitest's bench pattern, searched under each
//! directory given (the current one when none is).

use std::path::{Path, PathBuf};

const EXTENSIONS: &[&str] = &["js", "cjs", "mjs", "ts", "cts", "mts"];

/// Whether `rel` (a path under the searched directory, `/`-separated)
/// matches one of `**/*.test.EXT`, `**/*-test.EXT`, `**/*_test.EXT`,
/// `**/test-*.EXT`, `**/test.EXT` or `**/test/**/*.EXT`.
fn is_test_file(rel: &str) -> bool {
    let Some((stem, ext)) = rel.rsplit_once('.') else {
        return false;
    };
    if !EXTENSIONS.contains(&ext) {
        return false;
    }
    let (dirs, base) = match stem.rsplit_once('/') {
        Some((d, b)) => (d, b),
        None => ("", stem),
    };
    base.ends_with(".test")
        || base.ends_with("-test")
        || base.ends_with("_test")
        || base.starts_with("test-")
        || base == "test"
        || dirs.split('/').any(|d| d == "test")
}

/// Whether `rel` matches `**/*.bench.EXT` or `**/*.benchmark.EXT`.
fn is_bench_file(rel: &str) -> bool {
    let Some((stem, ext)) = rel.rsplit_once('.') else {
        return false;
    };
    EXTENSIONS.contains(&ext) && (stem.ends_with(".bench") || stem.ends_with(".benchmark"))
}

pub(crate) fn test_files(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    files(paths, is_test_file)
}

pub(crate) fn bench_files(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    files(paths, is_bench_file)
}

/// The files under each of `paths` that `pick` takes, a file named directly being
/// one itself, as paths relative to the current directory when they
/// were given that way; each directory's files sort by their bytes, as
/// Node's do. Directories starting with `.` and `node_modules` are not
/// searched.
fn files(paths: &[String], pick: fn(&str) -> bool) -> Result<Vec<PathBuf>, String> {
    let roots: Vec<PathBuf> = if paths.is_empty() {
        vec![PathBuf::new()]
    } else {
        paths.iter().map(PathBuf::from).collect()
    };
    let mut out = Vec::new();
    for root in roots {
        let dir = if root.as_os_str().is_empty() {
            Path::new(".")
        } else {
            root.as_path()
        };
        if dir.is_file() {
            out.push(root);
            continue;
        }
        let mut found = Vec::new();
        walk(dir, "", &mut found, pick).map_err(|e| format!("{}: {e}", dir.display()))?;
        found.sort();
        out.extend(found.into_iter().map(|rel| root.join(rel)));
    }
    Ok(out)
}

fn walk(
    dir: &Path,
    rel: &str,
    found: &mut Vec<String>,
    pick: fn(&str) -> bool,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let sub = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let kind = entry.file_type()?;
        let is_dir = kind.is_dir() || (kind.is_symlink() && entry.path().is_dir());
        if is_dir {
            if !name.starts_with('.') && name != "node_modules" {
                walk(&entry.path(), &sub, found, pick)?;
            }
        } else if pick(&sub) {
            found.push(sub);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{is_bench_file, is_test_file};

    #[test]
    fn vitest_s_bench_pattern() {
        for yes in ["a.bench.ts", "src/a.benchmark.mjs", "b.bench.cts"] {
            assert!(is_bench_file(yes), "{yes}");
        }
        for no in ["a.ts", "a.bench.tsx", "bench.ts", "a.bench", "abench.ts"] {
            assert!(!is_bench_file(no), "{no}");
        }
    }

    #[test]
    fn node_s_default_patterns() {
        for yes in [
            "a.test.ts",
            "src/a.test.mjs",
            "b-test.js",
            "c_test.cts",
            "test-d.mts",
            "test.js",
            "test/x/plain.ts",
            "pkg/test/plain.cjs",
        ] {
            assert!(is_test_file(yes), "{yes}");
        }
        for no in [
            "a.ts",
            "a.test.tsx",
            "a.test.json",
            "tests/a.ts",
            "attest.js",
            "test",
            "contest/a.ts",
        ] {
            assert!(!is_test_file(no), "{no}");
        }
    }
}
