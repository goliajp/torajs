//! Per-case verdict files: writing one (`--dump-verdicts`) and diffing
//! two (`--diff-verdicts <old> <new> [--sites <bugs ndjson>]`).
//!
//! A verdict file has one `<case>\t<bucket>[:<kind>]` line per case,
//! sorted by case. The diff prints, first, how many cases moved between
//! each pair of buckets (`<old>\t<new>\t<count>`, most first), then a
//! blank line, then one `<case>\t<old>\t<new>\t<site>` line per moved
//! case. `<site>` is the `[<file>:<line>]` an internal error ends its
//! message with, read from the new run's bugs ndjson, or `-`; the lines
//! are sorted by site, so the cases one panic point moves sit together.
//! A case missing from one side is in bucket `-`.
//!
//! The diff exits 1 when a case left one of the three pass buckets or
//! entered an internal-error bucket, 0 otherwise, 2 when an input cannot
//! be read.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::verdict_internal::is_internal_error_kind;

const PASS_BUCKETS: [&str; 3] = ["pass", "pass-no-oracle", "pass-negative"];
const ABSENT: &str = "-";

/// Write `verdicts` (`(case, label)`) to `path`, cases relative to `root`.
pub fn write(path: &str, root: &Path, verdicts: &[(PathBuf, String)]) {
    let mut lines: Vec<String> = (verdicts.iter())
        .map(|(p, label)| format!("{}\t{label}", p.strip_prefix(root).unwrap_or(p).display()))
        .collect();
    lines.sort();
    match std::fs::write(path, lines.join("\n") + "\n") {
        Ok(()) => println!("\nverdicts: {path} ({} cases)", lines.len()),
        Err(e) => eprintln!("error writing verdicts to {path}: {e}"),
    }
}

/// Run the diff on files and print it; answers the exit status.
pub fn run(old: &str, new: &str, sites: Option<&str>) -> i32 {
    match read_inputs(old, new, sites) {
        Ok((old, new, sites)) => {
            let (text, flagged) = diff(&old, &new, &sites);
            print!("{text}");
            i32::from(flagged)
        }
        Err(e) => {
            eprintln!("error: --diff-verdicts: {e}");
            2
        }
    }
}

fn read_inputs(
    old: &str,
    new: &str,
    sites: Option<&str>,
) -> Result<(String, String, String), String> {
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("read {p}: {e}"));
    let sites = sites.map(read).transpose()?.unwrap_or_default();
    Ok((read(old)?, read(new)?, sites))
}

fn parse_verdicts(text: &str) -> BTreeMap<&str, &str> {
    (text.lines()).filter_map(|l| l.split_once('\t')).collect()
}

/// The diff's text and whether it moved a case out of a pass bucket or
/// into an internal-error one.
pub fn diff(old: &str, new: &str, sites: &str) -> (String, bool) {
    let (old, new) = (parse_verdicts(old), parse_verdicts(new));
    let sites = parse_sites(sites);
    let cases: BTreeSet<&str> = old.keys().chain(new.keys()).copied().collect();
    let mut moves: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut rows: Vec<(&str, &str, &str, &str)> = Vec::new();
    let mut flagged = false;
    for case in cases {
        let from = old.get(case).copied().unwrap_or(ABSENT);
        let to = new.get(case).copied().unwrap_or(ABSENT);
        if from == to {
            continue;
        }
        flagged |= PASS_BUCKETS.contains(&from) || is_internal_error_kind(to);
        *moves.entry((from, to)).or_default() += 1;
        let site = sites.get(case).map(String::as_str).unwrap_or(ABSENT);
        rows.push((case, from, to, site));
    }
    let mut table: Vec<((&str, &str), usize)> = moves.into_iter().collect();
    table.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    // the cases with no site go last, after every cluster
    rows.sort_by_key(|&(case, _, _, site)| (site == ABSENT, site, case));
    let mut text = String::new();
    for ((from, to), n) in table {
        text.push_str(&format!("{from}\t{to}\t{n}\n"));
    }
    text.push('\n');
    for (case, from, to, site) in rows {
        text.push_str(&format!("{case}\t{from}\t{to}\t{site}\n"));
    }
    (text, flagged)
}

/// Case → `<file>:<line>` from a bugs ndjson, for the rows whose message
/// ends in a bracketed site.
fn parse_sites(ndjson: &str) -> BTreeMap<String, String> {
    (ndjson.lines())
        .filter_map(|l| {
            let path = json_field(l, "path")?;
            let msg = json_field(l, "msg")?;
            let inner = msg.strip_suffix(']')?;
            let site = &inner[inner.rfind('[')? + 1..];
            Some((path, site.to_string()))
        })
        .collect()
}

/// The string value of `key` in one ndjson line as `bugdump` writes it.
fn json_field(line: &str, key: &str) -> Option<String> {
    let start = line.find(&format!("\"{key}\":\""))? + key.len() + 4;
    let mut out = String::new();
    let mut chars = line[start..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::diff;

    const OLD: &str = "\
test/a.js\tincompatible:not yet supported
test/b.js\tincompatible:not yet supported
test/c.js\tincompatible:negative-unsupported
test/d.js\tpass
test/e.js\tbug:exit 1
test/f.js\tincompatible:not yet supported
";

    const NEW: &str = "\
test/a.js\tbug:internal-error
test/b.js\tbug:internal-error
test/c.js\tbug:negative-internal-error
test/d.js\tpass
test/e.js\tbug:exit 1
test/f.js\tincompatible:not yet supported
";

    const SITES: &str = concat!(
        r#"{"path":"test/b.js","kind":"internal-error","msg":"internal error: x [crates/a.rs:9]"}"#,
        "\n",
        r#"{"path":"test/a.js","kind":"internal-error","msg":"internal error: \"y\" [crates/b.rs:3]"}"#,
        "\n",
        r#"{"path":"test/c.js","kind":"negative-internal-error","msg":"internal error: z [crates/a.rs:9]"}"#,
        "\n",
        r#"{"path":"test/e.js","kind":"exit 1","msg":"error: uncaught TypeError"}"#,
        "\n",
    );

    #[test]
    fn moves_are_counted_then_listed_by_site() {
        let (text, flagged) = diff(OLD, NEW, SITES);
        assert_eq!(
            text,
            "\
incompatible:not yet supported\tbug:internal-error\t2
incompatible:negative-unsupported\tbug:negative-internal-error\t1

test/b.js\tincompatible:not yet supported\tbug:internal-error\tcrates/a.rs:9
test/c.js\tincompatible:negative-unsupported\tbug:negative-internal-error\tcrates/a.rs:9
test/a.js\tincompatible:not yet supported\tbug:internal-error\tcrates/b.rs:3
"
        );
        assert!(flagged);
    }

    #[test]
    fn identical_runs_move_nothing() {
        let (text, flagged) = diff(OLD, OLD, "");
        assert_eq!(text, "\n");
        assert!(!flagged);
    }

    #[test]
    fn leaving_a_pass_bucket_is_flagged_and_a_missing_case_is_absent() {
        let new = "test/d.js\tbug:exit 1\ntest/g.js\tpass\n";
        let (text, flagged) = diff("test/d.js\tpass\n", new, "");
        assert_eq!(
            text,
            "\
-\tpass\t1
pass\tbug:exit 1\t1

test/d.js\tpass\tbug:exit 1\t-
test/g.js\t-\tpass\t-
"
        );
        assert!(flagged);
        let (_, flagged) = diff("test/e.js\tbug:exit 1\n", "test/e.js\tpass\n", "");
        assert!(!flagged);
    }
}
