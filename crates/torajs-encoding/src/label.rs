//! §4.2 "get an encoding": a label to its encoding.

use crate::encoding::{Encoding, LABEL_ENCODINGS, LABELS};

/// No label is longer.
const LONGEST: usize = 20;

impl Encoding {
    /// The encoding `label` names: leading and trailing ASCII whitespace
    /// removed, then matched ASCII case-insensitively against the
    /// standard's labels. `None` is the standard's failure.
    pub fn for_label(label: &[u8]) -> Option<Encoding> {
        let ws = |b: &u8| matches!(b, b'\t' | b'\n' | b'\x0C' | b'\r' | b' ');
        let start = label.iter().position(|b| !ws(b)).unwrap_or(label.len());
        let end = label.iter().rposition(|b| !ws(b)).map_or(start, |i| i + 1);
        let label = &label[start..end];
        // a space would read as an entry separator
        if label.len() > LONGEST || label.contains(&b' ') {
            return None;
        }
        let mut buf = [0u8; LONGEST];
        let key = &mut buf[..label.len()];
        key.copy_from_slice(label);
        key.make_ascii_lowercase();
        position(LABELS.as_bytes(), key).map(|i| LABEL_ENCODINGS[i])
    }
}

/// The ordinal of `key` among the entries of the sorted,
/// space-separated `table`.
fn position(table: &[u8], key: &[u8]) -> Option<usize> {
    // `lo` and `hi` are entry starts (or the end)
    let (mut lo, mut hi) = (0, table.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let start = (table[lo..mid].iter().rposition(|&c| c == b' ')).map_or(lo, |i| lo + i + 1);
        let end =
            (table[start..].iter().position(|&c| c == b' ')).map_or(table.len(), |i| start + i);
        match table[start..end].cmp(key) {
            core::cmp::Ordering::Equal => {
                return Some(table[..start].iter().filter(|&&c| c == b' ').count());
            }
            core::cmp::Ordering::Less => lo = end + 1,
            core::cmp::Ordering::Greater => hi = start,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    #[test]
    fn every_label_finds_its_encoding() {
        let labels: Vec<&str> = LABELS.split(' ').collect();
        assert_eq!(labels.len(), LABEL_ENCODINGS.len());
        assert!(labels.windows(2).all(|w| w[0] < w[1]), "sorted");
        assert!(labels.iter().all(|l| l.len() <= LONGEST));
        for (l, e) in labels.iter().zip(LABEL_ENCODINGS) {
            assert_eq!(Encoding::for_label(l.as_bytes()), Some(e), "{l}");
        }
    }

    #[test]
    fn labels_trim_ascii_whitespace_and_fold_ascii_case() {
        let cases = [
            ("latin1", Encoding::Windows1252),
            (" \t\n\x0C\rISO-8859-1\r", Encoding::Windows1252),
            ("UTF-16", Encoding::Utf16le),
            ("unicodefffe", Encoding::Utf16be),
            ("csiso2022kr", Encoding::Replacement),
            ("x-sjis", Encoding::ShiftJis),
            ("Utf8", Encoding::Utf8),
        ];
        for (l, e) in cases {
            assert_eq!(Encoding::for_label(l.as_bytes()), Some(e), "{l:?}");
        }
        let fails = [
            "",
            " ",
            "foo",
            "utf 8",
            "\u{a0}utf-8",
            "utf-8\0",
            "\u{212a}oi8-r",
            "\x0Butf-8",
        ];
        for l in fails {
            assert_eq!(Encoding::for_label(l.as_bytes()), None, "{l:?}");
        }
    }

    #[test]
    fn names_and_discriminants_follow_the_table() {
        for (i, e) in Encoding::ALL.iter().enumerate() {
            assert_eq!(*e as usize, i);
        }
        assert_eq!(Encoding::Utf8.name(), "UTF-8");
        assert_eq!(Encoding::Iso8859_8I.name(), "ISO-8859-8-I");
        assert_eq!(Encoding::XUserDefined.name(), "x-user-defined");
    }
}
