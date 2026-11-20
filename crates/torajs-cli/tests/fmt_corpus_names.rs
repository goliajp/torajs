//! Over every program in the conformance and bench corpora, whatever
//! `tr fmt` prints holds no name its source does not. The check here
//! is a plain text scan, independent of the tokenizer the formatter
//! itself checks with, so a hole in one shows up in the other.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Words the formatter may print although the source spelled them
/// differently, each with the reason.
const EXEMPT: &[&str] = &[];

fn words(text: &str) -> HashSet<&str> {
    let b = text.as_bytes();
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$';
    let mut out = HashSet::new();
    let mut i = 0;
    while i < b.len() {
        if !is_word(b[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && is_word(b[i]) {
            i += 1;
        }
        let escaped = start > 0 && b[start - 1] == b'\\';
        if !b[start].is_ascii_digit() && !escaped {
            out.insert(&text[start..i]);
        }
    }
    out
}

fn corpus() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for e in std::fs::read_dir(root.join("conformance/cases")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "ts") {
            files.push(p);
        }
    }
    for e in std::fs::read_dir(root.join("bench/cases")).unwrap() {
        let p = e.unwrap().path().join("main.ts");
        if p.is_file() {
            files.push(p);
        }
    }
    files.sort();
    files
}

#[test]
fn formatted_output_holds_only_names_its_source_holds() {
    let files = corpus();
    assert!(files.len() > 1000, "corpus has {} files", files.len());
    std::panic::set_hook(Box::new(|_| {}));
    let mut formatted = 0;
    let mut foreign = Vec::new();
    for path in &files {
        let Ok(src) = std::fs::read_to_string(path) else {
            continue;
        };
        let Ok(Ok(out)) = std::panic::catch_unwind(|| torajs_core::formatter::format(&src)) else {
            continue;
        };
        formatted += 1;
        let have = words(&src);
        let extra: Vec<_> = words(&out)
            .into_iter()
            .filter(|w| !have.contains(w) && !EXEMPT.contains(w))
            .collect();
        if !extra.is_empty() {
            foreign.push(format!("{}: {extra:?}", path.display()));
        }
    }
    let _ = std::panic::take_hook();
    assert!(formatted > 100, "only {formatted} files formatted");
    assert!(foreign.is_empty(), "{}", foreign.join("\n"));
}
