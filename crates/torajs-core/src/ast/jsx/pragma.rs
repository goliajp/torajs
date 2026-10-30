//! The `@jsx*` comment pragmas of a `.tsx` / `.jsx` file. The lexer
//! drops comments, so the parser reads them back out of the gaps
//! between token spans (a gap holds only whitespace and comments);
//! only a comment that names `@jsx` is kept.

use crate::lexer::Spanned;

/// How the file's JSX lowers. Only the classic runtime is read:
/// `/** @jsxRuntime classic */` turns it on, `@jsx a.b` names the
/// element factory and `@jsxFrag a.b` the fragment, each a dotted
/// name path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsxConfig {
    pub classic: bool,
    pub factory: Vec<String>,
    pub fragment: Vec<String>,
}

impl JsxConfig {
    /// The configuration the comments of one file spell, in source
    /// order; a later pragma of a kind replaces an earlier one, and a
    /// factory that is not a dotted name is ignored.
    pub fn from_comments(comments: &[String]) -> JsxConfig {
        let mut cfg = JsxConfig {
            classic: false,
            factory: vec!["React".into(), "createElement".into()],
            fragment: vec!["React".into(), "Fragment".into()],
        };
        for c in comments {
            let mut rest = c.as_str();
            while let Some(at) = rest.find('@') {
                rest = &rest[at + 1..];
                let word_len = rest
                    .find(|ch: char| !ch.is_ascii_alphanumeric())
                    .unwrap_or(rest.len());
                let (word, after) = rest.split_at(word_len);
                let after = after.trim_start_matches([' ', '\t', '\r', '\n', '*']);
                let value = &after[..after.find(char::is_whitespace).unwrap_or(after.len())];
                match word {
                    "jsxRuntime" => cfg.classic = value == "classic",
                    "jsx" => {
                        if let Some(p) = dotted_path(value) {
                            cfg.factory = p;
                        }
                    }
                    "jsxFrag" => {
                        if let Some(p) = dotted_path(value) {
                            cfg.fragment = p;
                        }
                    }
                    _ => {}
                }
            }
        }
        cfg
    }
}

fn dotted_path(s: &str) -> Option<Vec<String>> {
    let parts: Vec<String> = s.split('.').map(String::from).collect();
    let ident = |p: &String| {
        let mut cs = p.chars();
        cs.next()
            .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
            && cs.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
    };
    parts.iter().all(ident).then_some(parts)
}

/// The text of every comment in `source` that mentions `@jsx`, read
/// off the gaps between the spans of `tokens`.
pub fn collect_jsx_pragmas(source: &str, tokens: &[Spanned]) -> Vec<String> {
    let mut out = Vec::new();
    let mut prev_end = 0usize;
    for t in tokens {
        let start = t.span.start as usize;
        if start > prev_end {
            scan_gap(&source[prev_end..start], prev_end == 0, &mut out);
        }
        prev_end = prev_end.max(t.span.end as usize);
    }
    if prev_end < source.len() {
        scan_gap(&source[prev_end..], prev_end == 0, &mut out);
    }
    out
}

/// Comments in a stretch of whitespace and comments; anything else
/// (a hashbang line at the very start) ends the stretch's reading.
fn scan_gap(gap: &str, file_start: bool, out: &mut Vec<String>) {
    let mut rest = gap;
    if file_start && rest.starts_with("#!") {
        rest = &rest[rest.find(['\n', '\r']).unwrap_or(rest.len())..];
    }
    loop {
        rest = rest.trim_start();
        let (body, next) = if let Some(r) = rest.strip_prefix("//") {
            let end = r
                .find(['\n', '\r', '\u{2028}', '\u{2029}'])
                .unwrap_or(r.len());
            (&r[..end], &r[end..])
        } else if let Some(r) = rest.strip_prefix("/*") {
            match r.find("*/") {
                Some(end) => (&r[..end], &r[end + 2..]),
                None => return,
            }
        } else {
            return;
        };
        if body.contains("@jsx") {
            out.push(body.to_string());
        }
        rest = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(cs: &[&str]) -> JsxConfig {
        JsxConfig::from_comments(&cs.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn reads_runtime_factory_and_fragment() {
        let c = cfg(&["* @jsxRuntime classic ", "* @jsx h ", " @jsxFrag Frag"]);
        assert!(c.classic);
        assert_eq!(c.factory, ["h"]);
        assert_eq!(c.fragment, ["Frag"]);
        let c = cfg(&[" @jsxRuntime classic @jsx o.f "]);
        assert!(c.classic);
        assert_eq!(c.factory, ["o", "f"]);
        assert_eq!(c.fragment, ["React", "Fragment"]);
    }

    #[test]
    fn needs_the_classic_runtime_and_a_dotted_factory() {
        assert!(!cfg(&[" @jsx h "]).classic);
        assert!(!cfg(&[" @jsxRuntime automatic "]).classic);
        assert_eq!(cfg(&["@jsx 1x"]).factory, ["React", "createElement"]);
    }
}
