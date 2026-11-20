//! Per-case lines kept until the sweep ends: each case's verdict (for
//! `--dump-verdicts`) and its wall time from the start of the case to
//! its verdict. With `--json PATH` the times go to `<stem>-times.tsv`
//! beside PATH, one `<case>\t<ms>` line per case, sorted by case like
//! the verdict file, so the two files have the same number of lines.
//! The times are a separate file because the verdict file is compared
//! line by line across runs and shard merges, and must not change shape.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use crate::verdict::Outcome;

struct Entry {
    case: PathBuf,
    label: String,
    ms: u128,
}

static LOG: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// Note a judged case; `started` is taken before the case is read.
pub fn push(case: &Path, outcome: &Outcome, started: Instant) {
    let ms = started.elapsed().as_millis();
    let label = outcome.label();
    let entry = Entry {
        case: case.to_path_buf(),
        label,
        ms,
    };
    LOG.lock().unwrap().push(entry);
}

/// `<dir>/<stem>-times.tsv` for the summary json `<dir>/<stem>.json`.
pub fn times_path(json: &str) -> Option<PathBuf> {
    let json = Path::new(json);
    let stem = json.file_stem()?.to_string_lossy();
    Some(json.with_file_name(format!("{stem}-times.tsv")))
}

fn times_text(root: &Path, times: &[(PathBuf, u128)]) -> String {
    let mut lines: Vec<String> = (times.iter())
        .map(|(p, ms)| format!("{}\t{ms}", p.strip_prefix(root).unwrap_or(p).display()))
        .collect();
    lines.sort();
    lines.join("\n") + "\n"
}

/// Write the verdict file and the times file that were asked for.
pub fn write(root: &Path, verdicts: Option<&str>, json: Option<&str>) {
    let log = std::mem::take(&mut *LOG.lock().unwrap());
    if let Some(path) = verdicts {
        let v: Vec<(PathBuf, String)> = (log.iter())
            .map(|e| (e.case.clone(), e.label.clone()))
            .collect();
        crate::verdict_diff::write(path, root, &v);
    }
    let Some(path) = json.and_then(times_path) else {
        return;
    };
    let t: Vec<(PathBuf, u128)> = log.into_iter().map(|e| (e.case, e.ms)).collect();
    match std::fs::write(&path, times_text(root, &t)) {
        Ok(()) => println!("times: {} ({} cases)", path.display(), t.len()),
        Err(e) => eprintln!("error writing case times to {}: {e}", path.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_times_file_sits_beside_the_summary_with_its_stem() {
        let p = |s: &str| times_path(s).map(|p| p.display().to_string());
        assert_eq!(p("/w/out/3.json").as_deref(), Some("/w/out/3-times.tsv"));
        assert_eq!(
            p("/tmp/t262-abc123.json").as_deref(),
            Some("/tmp/t262-abc123-times.tsv")
        );
        assert_eq!(p("sweep.json").as_deref(), Some("sweep-times.tsv"));
    }

    #[test]
    fn times_are_one_sorted_line_per_case_relative_to_the_root() {
        let root = Path::new("vendor/test262");
        let t = vec![
            (PathBuf::from("vendor/test262/test/b.js"), 31_004),
            (PathBuf::from("vendor/test262/test/a.js"), 7),
        ];
        assert_eq!(times_text(root, &t), "test/a.js\t7\ntest/b.js\t31004\n");
    }
}
