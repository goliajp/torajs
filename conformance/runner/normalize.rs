//! Output a case declares as varying from run to run, rewritten to one
//! fixed spelling before it is compared.

/// What a case may ask to normalize: `// normalize: test-durations`
/// drops every ` (<number>ms)` and spells the number on an
/// `ℹ duration_ms` line as `*`: the times a test reporter prints, which
/// it leaves out when one measures zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Normalize {
    TestDurations,
}

pub(crate) const NORMALIZE_MARKER: &str = "normalize:";

pub(crate) fn parse(clause: &str) -> Result<Normalize, String> {
    match clause.trim() {
        "test-durations" => Ok(Normalize::TestDurations),
        other => Err(format!(
            "`{NORMALIZE_MARKER}` expects `test-durations`, got `{other}`"
        )),
    }
}

pub(crate) fn apply(n: Option<Normalize>, out: String) -> String {
    match n {
        None => out,
        Some(Normalize::TestDurations) => test_durations(&out),
    }
}

const DURATION_LINE: &str = "\u{2139} duration_ms ";

fn test_durations(out: &str) -> String {
    let mut s = String::with_capacity(out.len());
    for line in out.split_inclusive('\n') {
        if line.starts_with(DURATION_LINE) {
            s.push_str(DURATION_LINE);
            s.push('*');
            if line.ends_with('\n') {
                s.push('\n');
            }
            continue;
        }
        let mut rest = line;
        while let Some(at) = rest.find(" (") {
            let after = &rest[at + 2..];
            let len = number_len(after);
            if len > 0 && after[len..].starts_with("ms)") {
                s.push_str(&rest[..at]);
                rest = &after[len + 3..];
            } else {
                s.push_str(&rest[..at + 2]);
                rest = after;
            }
        }
        s.push_str(rest);
    }
    s
}

/// The length of the decimal number `s` starts with, exponent included.
fn number_len(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    let digits = |i: &mut usize| {
        let from = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i > from
    };
    if !digits(&mut i) {
        return 0;
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        digits(&mut i);
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        if digits(&mut j) {
            i = j;
        }
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_take_one_spelling() {
        let out = "\u{2714} a (0.25ms)\n  \u{2716} b (12ms) # x\n\u{2139} duration_ms 31.5\n\
                   c (1.5e-7ms) (x) (2s)\n";
        assert_eq!(
            apply(Some(Normalize::TestDurations), out.to_string()),
            "\u{2714} a\n  \u{2716} b # x\n\u{2139} duration_ms *\n\
             c (x) (2s)\n"
        );
        assert_eq!(apply(None, out.to_string()), out);
    }

    #[test]
    fn an_unknown_clause_is_an_error() {
        assert_eq!(parse(" test-durations "), Ok(Normalize::TestDurations));
        assert!(parse("everything").is_err());
    }
}
