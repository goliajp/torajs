//! Classifying an import specifier (Node `ESM_RESOLVE`, `PACKAGE_RESOLVE`
//! steps 1–7) and the Node builtin module list.

use crate::ResolveError;
use alloc::string::String;

/// What an import specifier names, before any file system lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Specifier<'a> {
    /// `./x`, `../x`, `.` or `..`: resolved against the importing module.
    Relative(&'a str),
    /// `/x`: an absolute path.
    Absolute(&'a str),
    /// `#x`: a key of the enclosing package's `imports` field.
    Hash(&'a str),
    /// A Node builtin, with the `node:` prefix removed (`fs`, `test`).
    Builtin(&'a str),
    /// Any other absolute URL (`file:///x`, `data:...`), whole.
    Url(&'a str),
    /// A package: `name` is `pkg` or `@scope/pkg`, `subpath` is `.` or
    /// `./rest` (the form the `exports` keys use).
    Bare {
        /// The package name.
        name: &'a str,
        /// `.` plus whatever follows the name.
        subpath: Subpath<'a>,
    },
}

/// A package subpath: `.` or `./rest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subpath<'a> {
    rest: &'a str,
}

impl Subpath<'_> {
    /// The subpath as the `exports` keys spell it.
    pub fn to_key(&self) -> String {
        let mut s = String::from(".");
        s.push_str(self.rest);
        s
    }

    /// Whether this is the package root (`.`).
    pub fn is_root(&self) -> bool {
        self.rest.is_empty()
    }
}

impl<'a> Specifier<'a> {
    /// Classify `specifier` the way Node's `moduleResolve` does: relative
    /// and absolute paths first, then `#` imports, then absolute URLs,
    /// then packages (builtins that may be named without `node:` included).
    ///
    /// ```
    /// use torajs_resolve::Specifier;
    /// let Specifier::Bare { name, subpath } = Specifier::parse("@s/p/x").unwrap() else { panic!() };
    /// assert_eq!((name, subpath.to_key().as_str()), ("@s/p", "./x"));
    /// assert_eq!(Specifier::parse("fs").unwrap(), Specifier::Builtin("fs"));
    /// ```
    ///
    /// # Errors
    ///
    /// [`ResolveError::UnknownBuiltinModule`] for a `node:` name no builtin
    /// has, and [`ResolveError::InvalidModuleSpecifier`] for an empty
    /// specifier or a package name Node rejects.
    pub fn parse(specifier: &'a str) -> Result<Self, ResolveError> {
        if specifier.starts_with('/') {
            return Ok(Specifier::Absolute(specifier));
        }
        if is_relative(specifier) {
            return Ok(Specifier::Relative(specifier));
        }
        if specifier.starts_with('#') {
            return Ok(Specifier::Hash(specifier));
        }
        if let Some(name) = specifier.strip_prefix("node:") {
            return builtin(name).map(Specifier::Builtin);
        }
        if is_url(specifier) {
            return Ok(Specifier::Url(specifier));
        }
        if is_builtin_without_scheme(specifier) {
            return Ok(Specifier::Builtin(specifier));
        }
        let (name, rest) = parse_package_name(specifier)?;
        Ok(Specifier::Bare {
            name,
            subpath: Subpath { rest },
        })
    }
}

fn is_relative(s: &str) -> bool {
    matches!(s, "." | "..") || s.starts_with("./") || s.starts_with("../")
}

/// `PACKAGE_RESOLVE` steps 2 and 4–7: split a bare specifier into the
/// package name and the rest (`""` or `/...`).
fn parse_package_name(spec: &str) -> Result<(&str, &str), ResolveError> {
    let invalid = |reason| {
        Err(ResolveError::InvalidModuleSpecifier {
            specifier: String::from(spec),
            reason,
        })
    };
    if spec.is_empty() {
        return invalid("empty specifier");
    }
    let end = if spec.starts_with('@') {
        let Some(first) = spec.find('/') else {
            return invalid("a scoped package name needs a '/'");
        };
        spec[first + 1..]
            .find('/')
            .map_or(spec.len(), |i| first + 1 + i)
    } else {
        spec.find('/').unwrap_or(spec.len())
    };
    let name = &spec[..end];
    if name.starts_with('.') || name.contains('\\') || name.contains('%') {
        return invalid("not a valid package name");
    }
    Ok((name, &spec[end..]))
}

/// Whether `s` parses as an absolute URL under the WHATWG URL parser: a
/// scheme (`ALPHA *( ALPHA / DIGIT / "+" / "-" / "." )`) and `:`. The
/// special schemes other than `file` also need a non-empty host.
pub(crate) fn is_url(s: &str) -> bool {
    let Some(colon) = s.find(':') else {
        return false;
    };
    let scheme = &s[..colon];
    let mut bytes = scheme.bytes();
    if !bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        || !bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return false;
    }
    let special = ["http", "https", "ws", "wss", "ftp"];
    if !special.iter().any(|k| scheme.eq_ignore_ascii_case(k)) {
        return true;
    }
    let host = s[colon + 1..].trim_start_matches(['/', '\\']);
    !host.is_empty() && !host.starts_with(['/', '\\', '?', '#'])
}

/// Node builtins that may be imported without the `node:` prefix
/// (`module.builtinModules` of Node 26.12.1, minus the prefixed entries).
pub const BUILTINS: &[&str] = &[
    "_http_agent",
    "_http_client",
    "_http_common",
    "_http_incoming",
    "_http_outgoing",
    "_http_server",
    "_tls_common",
    "_tls_wrap",
    "assert",
    "assert/strict",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "dns/promises",
    "domain",
    "events",
    "fs",
    "fs/promises",
    "http",
    "http2",
    "https",
    "inspector",
    "inspector/promises",
    "module",
    "net",
    "os",
    "path",
    "path/posix",
    "path/win32",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "readline/promises",
    "repl",
    "stream",
    "stream/consumers",
    "stream/promises",
    "stream/web",
    "string_decoder",
    "sys",
    "timers",
    "timers/promises",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "util/types",
    "v8",
    "vm",
    "wasi",
    "worker_threads",
    "zlib",
];

/// Node builtins that exist only with the `node:` prefix (Node 26.12.1).
pub const SCHEME_ONLY_BUILTINS: &[&str] = &["ffi", "sea", "sqlite", "test", "test/reporters"];

/// Whether `name` may be imported as a builtin without `node:`.
pub fn is_builtin_without_scheme(name: &str) -> bool {
    BUILTINS.contains(&name)
}

/// `name` when it is a builtin, `ERR_UNKNOWN_BUILTIN_MODULE` otherwise:
/// a `node:` specifier names a builtin or nothing.
pub(crate) fn builtin(name: &str) -> Result<&str, ResolveError> {
    if is_builtin(name) {
        Ok(name)
    } else {
        Err(ResolveError::UnknownBuiltinModule {
            name: String::from(name),
        })
    }
}

/// Whether `node:<name>` names a Node builtin.
pub fn is_builtin(name: &str) -> bool {
    is_builtin_without_scheme(name) || SCHEME_ONLY_BUILTINS.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare(s: &str) -> (&str, String) {
        match Specifier::parse(s).unwrap() {
            Specifier::Bare { name, subpath } => (name, subpath.to_key()),
            other => panic!("{s}: {other:?}"),
        }
    }

    #[test]
    fn paths_first() {
        // node `shouldBeTreatedAsRelativeOrAbsolutePath`: "." and ".." alone are relative
        assert_eq!(Specifier::parse(".").unwrap(), Specifier::Relative("."));
        assert_eq!(Specifier::parse("..").unwrap(), Specifier::Relative(".."));
        assert_eq!(
            Specifier::parse("../a").unwrap(),
            Specifier::Relative("../a")
        );
        assert_eq!(Specifier::parse("/a").unwrap(), Specifier::Absolute("/a"));
        assert_eq!(Specifier::parse("#a:b").unwrap(), Specifier::Hash("#a:b"));
        assert_eq!(Specifier::parse("#/x").unwrap(), Specifier::Hash("#/x"));
    }

    #[test]
    fn urls_and_builtins() {
        assert_eq!(
            Specifier::parse("node:test").unwrap(),
            Specifier::Builtin("test")
        );
        assert_eq!(
            Specifier::parse("fs/promises").unwrap(),
            Specifier::Builtin("fs/promises")
        );
        assert_eq!(
            Specifier::parse("file:///a.js").unwrap(),
            Specifier::Url("file:///a.js")
        );
        assert_eq!(
            Specifier::parse("data:text/javascript,1").unwrap(),
            Specifier::Url("data:text/javascript,1")
        );
        assert_eq!(
            Specifier::parse("https://x.y/z").unwrap(),
            Specifier::Url("https://x.y/z")
        );
        // `new URL("http:")` throws, so this is a package name
        assert_eq!(bare("http:").0, "http:");
        // "test" requires the scheme: as a bare name it is a package
        assert_eq!(bare("test"), ("test", String::from(".")));
        assert!(is_builtin("test") && !is_builtin_without_scheme("test"));
        // live: bun 1.4.4 and node both reject a `node:` name with no builtin
        for name in ["node:nope", "node:"] {
            assert_eq!(
                Specifier::parse(name).unwrap_err().code(),
                "ERR_UNKNOWN_BUILTIN_MODULE"
            );
        }
    }

    #[test]
    fn package_names() {
        assert_eq!(bare("pkg"), ("pkg", String::from(".")));
        assert_eq!(bare("pkg/a/b.js"), ("pkg", String::from("./a/b.js")));
        assert_eq!(bare("@s/p"), ("@s/p", String::from(".")));
        assert_eq!(bare("@s/p/x"), ("@s/p", String::from("./x")));
        assert_eq!(bare("pkg/"), ("pkg", String::from("./")));
    }

    #[test]
    fn invalid_package_names() {
        // PACKAGE_RESOLVE step 2 (empty), 5 (scope without '/'), 6 (leading '.', '\', '%')
        for s in ["", "@scope", ".pkg", "a\\b", "a%20b/x", "@s%2f/p"] {
            let e = Specifier::parse(s).unwrap_err();
            assert_eq!(e.code(), "ERR_INVALID_MODULE_SPECIFIER", "{s}");
        }
    }
}
