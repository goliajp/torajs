//! `tr test --test-name-pattern` / `--test-skip-pattern`: the patterns a
//! build of a test file bakes into its `test` module. With none given
//! the module's source is left as it is; with some, each becomes a
//! regex literal in the source and `__left_out` also leaves out what
//! they filter, as under `node --test` with the same flags: a test is
//! left out, unreported, when a skip pattern matches it, or when name
//! patterns are given and none matches it, unless it is a suite holding
//! a test that is not left out. A pattern matches a test when it
//! matches its name, an ancestor's (the root's is `<root>`), or its
//! ancestors' names and its own joined by spaces. The tests are not
//! cut at build time: a left-out test is still declared, and its
//! `test()` call still returns its promise.
//! `tr test --test-reporter` names the reporter a build links in place
//! of `spec` ([`Reporter`]).

use std::cell::RefCell;

/// Which filter a pattern is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternKind {
    /// `--test-name-pattern`: what runs
    Name,
    /// `--test-skip-pattern`: what does not
    Skip,
}

/// Which of Node's reporters a build's `test` module prints with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reporter {
    #[default]
    Spec,
    Tap,
    Dot,
}

impl Reporter {
    /// The reporter `--test-reporter` names, among those tr provides.
    pub fn named(name: &str) -> Option<Reporter> {
        match name {
            "spec" => Some(Reporter::Spec),
            "tap" => Some(Reporter::Tap),
            "dot" => Some(Reporter::Dot),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Reporter::Spec => "spec",
            Reporter::Tap => "tap",
            Reporter::Dot => "dot",
        }
    }
}

/// The patterns of one build, each kept as the regex literal its
/// argument reads as, and its reporter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestPatterns {
    name: Vec<String>,
    skip: Vec<String>,
    pub reporter: Reporter,
}

impl TestPatterns {
    pub fn is_empty(&self) -> bool {
        self.name.is_empty() && self.skip.is_empty()
    }

    /// Adds `arg`, read as Node reads the flag's value: `/pattern/flags`
    /// when it has that form, else the whole of it as a pattern. `Err`
    /// when the pattern or its flags are not a regular expression's.
    pub fn add(&mut self, kind: PatternKind, arg: &str) -> Result<(), InvalidPattern> {
        let lit = literal(arg).ok_or(InvalidPattern)?;
        match kind {
            PatternKind::Name => self.name.push(lit),
            PatternKind::Skip => self.skip.push(lit),
        }
        Ok(())
    }
}

/// A pattern argument that is not a regular expression.
#[derive(Debug, PartialEq, Eq)]
pub struct InvalidPattern;

thread_local! {
    /// The patterns of the build resolving now on this thread.
    static CURRENT: RefCell<TestPatterns> = RefCell::new(TestPatterns::default());
}

/// Runs `f`, a build's resolution of its imports, with `patterns` as
/// what the `test` module it reads bakes in.
pub fn with_test_patterns<R>(patterns: &TestPatterns, f: impl FnOnce() -> R) -> R {
    // cleared however `f` leaves
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            CURRENT.with(|c| *c.borrow_mut() = TestPatterns::default());
        }
    }
    CURRENT.with(|c| *c.borrow_mut() = patterns.clone());
    let _clear = Clear;
    f()
}

/// The reporter of the build resolving now on this thread.
pub(super) fn reporter() -> Reporter {
    CURRENT.with(|c| c.borrow().reporter)
}

/// The header of `__left_out` in the `test` module's source.
const LEFT_OUT: &str = "function __left_out(parent: __TestNode, t: __TestNode): boolean {";

/// The source `src` of the built-in module `name`, with the current
/// patterns baked in when it is `test` and there are some.
pub(super) fn with_patterns(name: &str, src: String) -> String {
    CURRENT.with(|c| {
        let p = c.borrow();
        if name != "test" || p.is_empty() {
            return src;
        }
        let mut filter = format!(
            "const __name_patterns: RegExp[] = [{}];\nconst __skip_patterns: RegExp[] = [{}];\n",
            p.name.join(", "),
            p.skip.join(", ")
        );
        filter.push_str(FILTER_SRC);
        src.replacen(LEFT_OUT, &filter, 1)
    })
}

// after the patterns' arrays: `__left_out` becomes `__only_left_out`,
// and the new `__left_out` leaves out what either it or the patterns do
const FILTER_SRC: &str = r#"
// whether one of `patterns` matches `t`'s name, an ancestor's, or its
// path: its ancestors' names and its own, joined by spaces
function __matches(t: __TestNode, patterns: RegExp[]): boolean {
  for (const re of patterns) if (re.test(t.name)) return true;
  if (t.parent !== null && __matches(t.parent, patterns)) return true;
  const path = __path(t).trim();
  for (const re of patterns) if (re.test(path)) return true;
  return false;
}

function __path(t: __TestNode): string {
  return t.parent === null ? "" : __path(t.parent) + " " + t.name;
}

function __pattern_out(t: __TestNode): boolean {
  if (__matches(t, __skip_patterns)) return true;
  if (__name_patterns.length === 0 || __matches(t, __name_patterns)) return false;
  if (!t.suite) return true;
  for (const c of t.children) if (!__pattern_out(c)) return false;
  return true;
}

function __left_out(parent: __TestNode, t: __TestNode): boolean {
  return __only_left_out(parent, t) || __pattern_out(t);
}

function __only_left_out(parent: __TestNode, t: __TestNode): boolean {"#;

/// The regex literal `arg` reads as, `None` when it is not a valid one:
/// `/pattern/flags` when it is `/`, a pattern without line terminators,
/// `/` and lowercase letters, else the whole of it as a pattern without
/// flags.
fn literal(arg: &str) -> Option<String> {
    let (pattern, flags) = split(arg).unwrap_or((arg, ""));
    crate::ssa_lower_regex_bake::parse_literal(pattern, flags)?;
    let mut body = String::new();
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        let escaped = c == '\\';
        let c = if escaped {
            body.push('\\');
            match chars.next() {
                Some(c) => c,
                None => break,
            }
        } else {
            c
        };
        // a line terminator is written as its escape, and after a
        // backslash as the escape's letter; a `/` is escaped
        match (c, escaped) {
            ('\n', _) | ('\r', _) | ('\u{2028}', _) | ('\u{2029}', _) => {
                if !escaped {
                    body.push('\\');
                }
                body.push_str(match c {
                    '\n' => "n",
                    '\r' => "r",
                    '\u{2028}' => "u2028",
                    _ => "u2029",
                });
            }
            ('/', false) => body.push_str("\\/"),
            _ => body.push(c),
        }
    }
    // `//` would start a comment
    if body.is_empty() {
        body.push_str("(?:)");
    }
    Some(format!("/{body}/{flags}"))
}

/// `arg`'s pattern and flags when it is written `/pattern/flags`.
fn split(arg: &str) -> Option<(&str, &str)> {
    let rest = arg.strip_prefix('/')?;
    let close = rest.rfind('/')?;
    let (pattern, flags) = (&rest[..close], &rest[close + 1..]);
    let terminator = |c: char| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    (!pattern.contains(terminator) && flags.bytes().all(|b| b.is_ascii_lowercase()))
        .then_some((pattern, flags))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_argument_reads_as_node_reads_it() {
        assert_eq!(literal("adds").as_deref(), Some("/adds/"));
        assert_eq!(literal("/adds/i").as_deref(), Some("/adds/i"));
        assert_eq!(literal("a/b").as_deref(), Some("/a\\/b/"));
        assert_eq!(literal("/a/b/").as_deref(), Some("/a\\/b/"));
        assert_eq!(literal("a\\/b").as_deref(), Some("/a\\/b/"));
        assert_eq!(literal("/a/B").as_deref(), Some("/\\/a\\/B/"));
        assert_eq!(literal("a\nb").as_deref(), Some("/a\\nb/"));
        assert_eq!(literal("a\\\nb").as_deref(), Some("/a\\nb/"));
        assert_eq!(literal("").as_deref(), Some("/(?:)/"));
        assert_eq!(literal("//").as_deref(), Some("/(?:)/"));
        assert_eq!(literal("/"), Some("/\\//".to_string()));
    }

    #[test]
    fn what_is_not_a_regular_expression_is_refused() {
        assert_eq!(literal("("), None);
        assert_eq!(literal("/a/q"), None);
        assert_eq!(literal("/a/gg"), None);
        assert_eq!(literal("a\\"), None);
    }

    fn test_module() -> String {
        super::super::load_builtin::builtin_source(std::path::Path::new("node:test")).unwrap()
    }

    #[test]
    fn the_source_is_spliced_only_with_patterns() {
        let src = test_module();
        assert!(src.contains(LEFT_OUT));
        assert!(!src.contains("__only_left_out"));
        let mut p = TestPatterns::default();
        p.add(PatternKind::Name, "/x/i").unwrap();
        p.add(PatternKind::Name, "y").unwrap();
        let out = with_test_patterns(&p, test_module);
        assert!(out.contains("const __name_patterns: RegExp[] = [/x/i, /y/];"));
        assert!(out.contains("const __skip_patterns: RegExp[] = [];"));
        assert!(out.contains("function __only_left_out(parent: __TestNode, t: __TestNode): boolean {\n  return __only_run"));
        // another module, and the next build, read their source as it is
        let path = with_test_patterns(&p, || with_patterns("path", "x".to_string()));
        assert_eq!(path, "x");
        assert_eq!(test_module(), src);
    }

    #[test]
    fn a_pattern_is_baked_in_as_written() {
        let mut p = TestPatterns::default();
        p.add(PatternKind::Name, "__SKIP__").unwrap();
        p.add(PatternKind::Skip, "__NAME__").unwrap();
        let out = with_test_patterns(&p, test_module);
        assert!(out.contains("const __name_patterns: RegExp[] = [/__SKIP__/];"));
        assert!(out.contains("const __skip_patterns: RegExp[] = [/__NAME__/];"));
    }

    #[test]
    fn the_patterns_are_cleared_when_the_build_panics() {
        let mut p = TestPatterns::default();
        p.add(PatternKind::Skip, "x").unwrap();
        let src = test_module();
        let r = std::panic::catch_unwind(|| with_test_patterns(&p, || panic!("resolution failed")));
        assert!(r.is_err());
        assert_eq!(test_module(), src);
    }
}
