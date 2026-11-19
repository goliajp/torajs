//! The one exit every type annotation leaves the formatter through.
//!
//! The AST keeps an annotation as the parser's own spelling. Most of
//! those spellings are TypeScript as written (`i64`, `T[]`,
//! `Map<K, V>`), but unions, function types, object shapes, optional
//! members and the like are encoded with markers that start with `__`
//! and are not TypeScript. Such an annotation cannot be written back
//! yet, so the whole file is refused: printing the marker would hand
//! back a program that means something else, or does not parse.

use super::{FormatError, Formatter};

impl<'a> Formatter<'a> {
    /// Write `ann`, or record that it cannot be written back. `what`
    /// names the annotation's carrier for the error and is only built
    /// for the first refusal.
    pub(super) fn write_ann(&mut self, ann: &str, what: impl FnOnce() -> String) {
        if self.refused.is_none() && has_marker(ann) {
            self.refused = Some((self.pos, what()));
        }
        self.write(ann);
    }

    /// The error for the first annotation that could not be written,
    /// located at the statement or function that holds it.
    pub(super) fn refusal(&self) -> Option<FormatError> {
        let (pos, what) = self.refused.as_ref()?;
        let (line, col) = line_col(self.source, *pos);
        Some(FormatError::Unrenderable {
            line,
            col,
            what: what.clone(),
        })
    }
}

/// Does `ann` contain `__` at the start of an identifier? That is where
/// every parser marker begins, nested ones included (`Array<__fn(…)>`);
/// a name merely containing `__` (`a__b`) is not a marker.
fn has_marker(ann: &str) -> bool {
    let b = ann.as_bytes();
    (0..b.len().saturating_sub(1)).any(|i| {
        b[i] == b'_'
            && b[i + 1] == b'_'
            && (i == 0
                || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b'$'))
    })
}

/// 1-based line and column (in bytes) of `pos` in `src`.
fn line_col(src: &str, pos: u32) -> (u32, u32) {
    let before = &src.as_bytes()[..(pos as usize).min(src.len())];
    let line = before.iter().filter(|&&c| c == b'\n').count() as u32 + 1;
    let line_start = before
        .iter()
        .rposition(|&c| c == b'\n')
        .map_or(0, |k| k + 1);
    (line, (before.len() - line_start) as u32 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_are_found_at_identifier_starts_only() {
        assert!(has_marker("__union(i64,string)"));
        assert!(has_marker("Array<__fn(i64)>"));
        assert!(has_marker("__inlobj(a:i64)[]"));
        assert!(!has_marker("i64"));
        assert!(!has_marker("Map<string,a__b>"));
        assert!(!has_marker("$__x"));
    }

    #[test]
    fn line_col_is_one_based() {
        assert_eq!(line_col("ab\ncd", 0), (1, 1));
        assert_eq!(line_col("ab\ncd", 4), (2, 2));
    }
}
