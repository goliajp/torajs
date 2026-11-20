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
    marker_words(ann).next().is_some()
}

fn is_word_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c == b'%'
}

/// Every word of `text` that starts with `__` where an identifier can
/// start (`a__b` and `$__x` hold none). A word runs over identifier
/// characters and `%`, which the parser uses inside the names it makes.
fn marker_words(text: &str) -> impl Iterator<Item = &str> {
    let b = text.as_bytes();
    let mut i = 0;
    std::iter::from_fn(move || {
        while i + 1 < b.len() {
            let start = i;
            let at_start = start == 0 || !is_word_byte(b[start - 1]);
            if at_start && b[start] == b'_' && b[start + 1] == b'_' {
                i += 2;
                while i < b.len() && is_word_byte(b[i]) {
                    i += 1;
                }
                return Some(&text[start..i]);
            }
            i += 1;
        }
        None
    })
}

/// 1-based line and column (in bytes) of `pos` in `src`.
pub(super) fn line_col(src: &str, pos: u32) -> (u32, u32) {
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
    fn marker_words_start_where_an_identifier_can() {
        let ws: Vec<_> = marker_words("x = __a + b__c + $__d + '__e%1' + (__f)").collect();
        assert_eq!(ws, ["__a", "__e%1", "__f"]);
        assert_eq!(marker_words("__").collect::<Vec<_>>(), ["__"]);
        assert_eq!(marker_words("_").count(), 0);
    }

    #[test]
    fn line_col_is_one_based() {
        assert_eq!(line_col("ab\ncd", 0), (1, 1));
        assert_eq!(line_col("ab\ncd", 4), (2, 2));
    }
}
