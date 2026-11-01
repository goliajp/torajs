//! `tsconfig.json` / `jsconfig.json`: which targets a specifier maps
//! to through `compilerOptions.paths`, and the JSX options.

use crate::json::{JsonError, Value, parse_jsonc};
use alloc::string::String;
use alloc::vec::Vec;

/// The parts of a `tsconfig.json` (or `jsconfig.json`) that module
/// resolution and the JSX transform read: `extends`,
/// `compilerOptions.paths`, `compilerOptions.baseUrl` and the four
/// `compilerOptions.jsx*` options.
///
/// [`candidates`](TsconfigPaths::candidates) does not apply `baseUrl`;
/// it is kept as written so a caller can tell when it moves the
/// directory `paths` targets are relative to.
///
/// ```
/// use torajs_resolve::Tsconfig;
/// let cfg = Tsconfig::parse(r#"{
///     // comments and trailing commas are allowed
///     "compilerOptions": { "paths": { "@/*": ["./src/*"], } },
/// }"#).unwrap();
/// let paths = cfg.paths().unwrap();
/// assert_eq!(paths.candidates("@/util").collect::<Vec<_>>(), ["./src/util"]);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tsconfig {
    extends: Option<String>,
    paths: Option<TsconfigPaths>,
    base_url: Option<String>,
    jsx: Option<String>,
    jsx_factory: Option<String>,
    jsx_fragment_factory: Option<String>,
    jsx_import_source: Option<String>,
}

impl Tsconfig {
    /// Read a config file's text, which may hold comments and trailing
    /// commas ([`parse_jsonc`]).
    ///
    /// A field of the wrong type reads as absent: `extends` that is not
    /// a string (an array included), `baseUrl` or a `jsx*` option that
    /// is not a string, `paths` that is not an object. In
    /// `paths`, a key with more than one `*` and a value that is not an
    /// array are left out, and so are array items that are not strings
    /// or hold more than one `*`.
    ///
    /// # Errors
    ///
    /// A [`JsonError`] when the text is not JSON with comments.
    pub fn parse(text: &str) -> Result<Self, JsonError> {
        let root = parse_jsonc(text)?;
        let Some(root) = root.as_object() else {
            return Ok(Tsconfig::default());
        };
        let extends = root
            .get("extends")
            .and_then(Value::as_str)
            .map(String::from);
        let options = root.get("compilerOptions").and_then(Value::as_object);
        // a key holding a lone surrogate cannot match a specifier
        let paths = options
            .and_then(|o| o.get("paths"))
            .and_then(Value::as_object)
            .map(|o| {
                TsconfigPaths::from_entries(o.iter().filter_map(|(k, v)| Some((k.as_str()?, v))))
            });
        let string = |key: &str| {
            options
                .and_then(|o| o.get(key))
                .and_then(Value::as_str)
                .map(String::from)
        };
        Ok(Tsconfig {
            extends,
            paths,
            base_url: string("baseUrl"),
            jsx: string("jsx"),
            jsx_factory: string("jsxFactory"),
            jsx_fragment_factory: string("jsxFragmentFactory"),
            jsx_import_source: string("jsxImportSource"),
        })
    }

    /// The `extends` string, as written.
    pub fn extends(&self) -> Option<&str> {
        self.extends.as_deref()
    }

    /// `compilerOptions.paths`, when the file sets it. An empty object
    /// is still `Some`: it replaces whatever an extended file declared.
    pub fn paths(&self) -> Option<&TsconfigPaths> {
        self.paths.as_ref()
    }

    /// `compilerOptions.baseUrl` as written, relative to the directory
    /// of this file.
    pub fn base_url(&self) -> Option<&str> {
        self.base_url.as_deref()
    }

    /// `compilerOptions.jsx` as written (`"react"`, `"react-jsx"`,
    /// `"preserve"`, ...); what a value means is left to the caller.
    ///
    /// ```
    /// use torajs_resolve::Tsconfig;
    /// let cfg = Tsconfig::parse(r#"{"compilerOptions": {
    ///     "jsx": "react", "jsxFactory": "h", "jsxFragmentFactory": "Fragment",
    ///     "jsxImportSource": "preact"
    /// }}"#).unwrap();
    /// assert_eq!(cfg.jsx(), Some("react"));
    /// assert_eq!(cfg.jsx_factory(), Some("h"));
    /// assert_eq!(cfg.jsx_fragment_factory(), Some("Fragment"));
    /// assert_eq!(cfg.jsx_import_source(), Some("preact"));
    /// ```
    pub fn jsx(&self) -> Option<&str> {
        self.jsx.as_deref()
    }

    /// `compilerOptions.jsxFactory` as written.
    pub fn jsx_factory(&self) -> Option<&str> {
        self.jsx_factory.as_deref()
    }

    /// `compilerOptions.jsxFragmentFactory` as written.
    pub fn jsx_fragment_factory(&self) -> Option<&str> {
        self.jsx_fragment_factory.as_deref()
    }

    /// `compilerOptions.jsxImportSource` as written.
    pub fn jsx_import_source(&self) -> Option<&str> {
        self.jsx_import_source.as_deref()
    }
}

/// A `paths` table: exact keys and `*` patterns with their targets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsconfigPaths {
    exact: Vec<(String, Vec<String>)>,
    patterns: Vec<Pattern>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Pattern {
    prefix: String,
    suffix: String,
    targets: Vec<String>,
}

impl TsconfigPaths {
    fn from_entries<'a>(entries: impl Iterator<Item = (&'a str, &'a Value)>) -> Self {
        let mut out = TsconfigPaths::default();
        for (key, value) in entries {
            let Value::Array(items) = value else {
                continue;
            };
            let targets: Vec<String> = items
                .iter()
                .filter_map(Value::as_str)
                .filter(|t| t.matches('*').count() <= 1)
                .map(String::from)
                .collect();
            match key.split_once('*') {
                None => out.exact.push((String::from(key), targets)),
                Some((_, suffix)) if suffix.contains('*') => {}
                Some((prefix, suffix)) => out.patterns.push(Pattern {
                    prefix: String::from(prefix),
                    suffix: String::from(suffix),
                    targets,
                }),
            }
        }
        out
    }

    /// The targets `specifier` maps to, in the order to try them, with
    /// the text a `*` key matched put in place of the target's `*`; an
    /// exact key's targets are used as written. Empty when no key
    /// matches.
    ///
    /// A key without `*` that equals the specifier wins. Otherwise,
    /// among the `*` keys whose prefix and suffix the specifier starts
    /// and ends with (without the two overlapping), the longest prefix
    /// wins, then the longest suffix (two keys cannot tie on both).
    ///
    /// ```
    /// use torajs_resolve::Tsconfig;
    /// let cfg = Tsconfig::parse(r#"{"compilerOptions": {"paths": {
    ///     "*": ["./vendor/*"],
    ///     "lib/*": ["./a/*", "./b/*"],
    ///     "lib/x": ["./x.ts"]
    /// }}}"#).unwrap();
    /// let p = cfg.paths().unwrap();
    /// assert_eq!(p.candidates("lib/x").collect::<Vec<_>>(), ["./x.ts"]);
    /// assert_eq!(p.candidates("lib/y").collect::<Vec<_>>(), ["./a/y", "./b/y"]);
    /// assert_eq!(p.candidates("z").collect::<Vec<_>>(), ["./vendor/z"]);
    /// ```
    pub fn candidates<'a>(&'a self, specifier: &str) -> impl Iterator<Item = String> + 'a {
        let (targets, star) = self.best_match(specifier).unwrap_or((&[], None));
        let star = star.map(String::from);
        targets
            .iter()
            .map(move |t| match (t.split_once('*'), &star) {
                (Some((before, after)), Some(star)) => {
                    let mut s = String::with_capacity(t.len() + star.len());
                    s.push_str(before);
                    s.push_str(star);
                    s.push_str(after);
                    s
                }
                _ => t.clone(),
            })
    }

    /// The matching key's targets, and what its `*` matched (`None` for
    /// an exact key).
    fn best_match<'s, 'a>(&'a self, specifier: &'s str) -> Option<(&'a [String], Option<&'s str>)> {
        if let Some((_, targets)) = self.exact.iter().find(|(k, _)| k == specifier) {
            return Some((targets, None));
        }
        let mut best: Option<&Pattern> = None;
        for p in &self.patterns {
            let fits = specifier.len() >= p.prefix.len() + p.suffix.len()
                && specifier.starts_with(p.prefix.as_str())
                && specifier.ends_with(p.suffix.as_str());
            let better = best.is_none_or(|b| {
                (p.prefix.len(), p.suffix.len()) > (b.prefix.len(), b.suffix.len())
            });
            if fits && better {
                best = Some(p);
            }
        }
        best.map(|p| {
            let star = &specifier[p.prefix.len()..specifier.len() - p.suffix.len()];
            (p.targets.as_slice(), Some(star))
        })
    }
}

#[cfg(test)]
#[path = "tsconfig_paths_tests.rs"]
mod tests;
