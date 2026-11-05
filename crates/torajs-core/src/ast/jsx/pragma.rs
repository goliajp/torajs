//! The `@jsx*` comment pragmas of a `.tsx` / `.jsx` file. The lexer
//! drops comments, so the parser reads them back out of the gaps
//! between token spans (a gap holds only whitespace and comments);
//! only a comment that names `@jsx` is kept.

use crate::lexer::Spanned;

/// How the file's JSX lowers. `/** @jsxRuntime classic */` picks the
/// classic runtime, where `@jsx a.b` names the element factory and
/// `@jsxFrag a.b` the fragment, each a dotted name path. Any other
/// file lowers through the automatic runtime, imported from
/// `@jsxImportSource` (default `react`); there `@jsx` and `@jsxFrag`
/// are ignored, as TypeScript and bun do. A file's pragmas start from
/// a base the command line sets ([`JsxConfig::default`] otherwise).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsxConfig {
    /// `None` when no `@jsxRuntime` pragma names a runtime this reads;
    /// the file then takes the automatic runtime
    pub runtime: Option<JsxRuntime>,
    pub factory: Vec<String>,
    pub fragment: Vec<String>,
    pub import_source: String,
    /// The automatic runtime's production form (`jsx` / `jsxs` from
    /// `<source>/jsx-runtime`) instead of its development form
    pub production: bool,
}

impl Default for JsxConfig {
    fn default() -> JsxConfig {
        JsxConfig {
            runtime: None,
            factory: vec!["React".into(), "createElement".into()],
            fragment: vec!["React".into(), "Fragment".into()],
            import_source: "react".into(),
            production: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsxRuntime {
    Classic,
    Automatic,
}

impl JsxConfig {
    pub fn classic(&self) -> bool {
        self.runtime == Some(JsxRuntime::Classic)
    }

    /// `s` split into the parts of a dotted name (`React.createElement`),
    /// the form a factory takes; `None` when a part is not an identifier.
    pub fn dotted_name(s: &str) -> Option<Vec<String>> {
        dotted_path(s)
    }

    /// `base` with what the comments of one file spell over it, in
    /// source order; a later pragma of a kind replaces an earlier one,
    /// and a factory that is not a dotted name is ignored.
    pub fn from_comments(base: &JsxConfig, comments: &[String]) -> JsxConfig {
        let mut cfg = base.clone();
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
                    "jsxRuntime" => match value {
                        "classic" => cfg.runtime = Some(JsxRuntime::Classic),
                        "automatic" => cfg.runtime = Some(JsxRuntime::Automatic),
                        _ => {}
                    },
                    "jsxImportSource" if !value.is_empty() => cfg.import_source = value.into(),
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

/// The text of every comment in the file that starts at byte `from` of
/// `source` and mentions `@jsx`, read off the gaps between the spans of
/// `tokens`.
pub fn collect_jsx_pragmas(source: &str, tokens: &[Spanned], from: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut prev_end = from;
    for t in tokens {
        let start = t.span.start as usize;
        if start > prev_end {
            scan_gap(&source[prev_end..start], prev_end == from, &mut out);
        }
        prev_end = prev_end.max(t.span.end as usize);
    }
    if prev_end < source.len() {
        scan_gap(&source[prev_end..], prev_end == from, &mut out);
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
        let cs: Vec<String> = cs.iter().map(|s| s.to_string()).collect();
        JsxConfig::from_comments(&JsxConfig::default(), &cs)
    }

    #[test]
    fn reads_runtime_factory_and_fragment() {
        let c = cfg(&["* @jsxRuntime classic ", "* @jsx h ", " @jsxFrag Frag"]);
        assert!(c.classic());
        assert_eq!(c.factory, ["h"]);
        assert_eq!(c.fragment, ["Frag"]);
        let c = cfg(&[" @jsxRuntime classic @jsx o.f "]);
        assert!(c.classic());
        assert_eq!(c.factory, ["o", "f"]);
        assert_eq!(c.fragment, ["React", "Fragment"]);
    }

    #[test]
    fn needs_the_classic_runtime_and_a_dotted_factory() {
        assert!(!cfg(&[" @jsx h "]).classic());
        assert!(!cfg(&[" @jsxRuntime automatic "]).classic());
        assert_eq!(cfg(&["@jsx 1x"]).factory, ["React", "createElement"]);
    }

    #[test]
    fn reads_the_import_source() {
        let c = cfg(&[" @jsx h "]);
        assert_eq!((c.runtime, c.import_source.as_str()), (None, "react"));
        let c = cfg(&["* @jsxImportSource ./rt "]);
        assert_eq!(c.import_source, "./rt");
        let c = cfg(&[" @jsxRuntime automatic @jsx h @jsxImportSource preact"]);
        assert_eq!(c.runtime, Some(JsxRuntime::Automatic));
        assert_eq!(c.import_source, "preact");
        // classic stays classic whatever the import source says
        let c = cfg(&[" @jsxRuntime classic @jsxImportSource preact"]);
        assert!(c.classic());
        // an unknown runtime name leaves the runtime unset
        assert_eq!(cfg(&[" @jsxRuntime bogus "]).runtime, None);
        assert_eq!(cfg(&[" @jsxImportSource "]).import_source, "react");
    }
}
