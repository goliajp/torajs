//! Listing the test262 cases under a directory.

use std::path::{Path, PathBuf};

pub fn collect(root: &Path, filter: Option<&str>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if p.extension().is_none_or(|x| x != "js") {
                continue;
            }
            // A file whose name contains `_FIXTURE` is a module fixture
            // imported by a case, never a standalone test.
            let stem = p.file_name().and_then(|s| s.to_str()).unwrap_or_default();
            if stem.contains("_FIXTURE") {
                continue;
            }
            if let Some(f) = filter
                && !p.to_string_lossy().contains(f)
            {
                continue;
            }
            out.push(p);
        }
    }
    out.sort();
    out
}
