//! The specifiers each module was found by, per importing directory.
//!
//! tsc reads a declaration per specifier, not per file: `pkg` and
//! `pkg/dist/index.js` name one file and can read two declarations.
//! Every resolution a TypeScript module's imports make records here what
//! it was asked, so the module's declaration is read for the specifiers
//! that actually name it; tsc reads none for a JavaScript module's.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

thread_local! {
    /// Per (importing directory, file found), the specifiers that found it.
    static ASKED: RefCell<HashMap<(PathBuf, PathBuf), Vec<String>>> =
        RefCell::new(HashMap::new());
    /// Whether the module whose imports resolve now is JavaScript.
    static JAVASCRIPT: Cell<bool> = const { Cell::new(false) };
}

/// Forget every resolution so far, as a build starts resolving.
pub(in crate::modules) fn forget() {
    ASKED.with(|m| m.borrow_mut().clear());
    JAVASCRIPT.set(false);
}

/// The resolutions from here on are a JavaScript module's imports when
/// `javascript` holds, until the next call.
pub(in crate::modules) fn walking(javascript: bool) {
    JAVASCRIPT.set(javascript);
}

/// Record that `specifier`, asked in the directory `dir`, found `file`.
pub(in crate::modules) fn note(dir: &Path, specifier: &str, file: &Path) {
    if JAVASCRIPT.get() {
        return;
    }
    ASKED.with(|m| {
        let mut m = m.borrow_mut();
        let slot = m
            .entry((dir.to_path_buf(), file.to_path_buf()))
            .or_default();
        if !slot.iter().any(|s| s == specifier) {
            slot.push(specifier.to_string());
        }
    });
}

/// The specifiers asked in the directory `dir` that found `file`.
pub(super) fn of(file: &Path, dir: &Path) -> Vec<String> {
    let key = (dir.to_path_buf(), file.to_path_buf());
    ASKED.with(|m| m.borrow().get(&key).cloned().unwrap_or_default())
}
