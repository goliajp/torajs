//! A bench file written for vitest imports `bench` and `describe` from
//! `"vitest"`. In `tr bench`'s build that specifier, and only the whole
//! of it, reads as `tr:bench`, ahead of `paths` and `node_modules`:
//! vitest's own sources are not what such a file runs on under tr.
//! Anywhere else, and for `vitest/config` and the like, it resolves as
//! any package does. A name `tr:bench` does not export, imported
//! through the alias, fails the build naming vitest and the name, as
//! the alias is the reason it is missing.

use std::path::PathBuf;

use super::NamedImport;

/// The specifier read as `tr:bench`.
const VITEST: &str = "vitest";

/// What `tr:bench` exports, in a bench build and out of one.
pub(super) const BENCH_EXPORTS: [&str; 2] = ["bench", "describe"];

/// `tr:bench`'s virtual path, when `source` is `vitest` and the build is
/// `tr bench`'s.
pub(super) fn bench_alias_path(source: &str) -> Option<PathBuf> {
    // the comparison first: every specifier of every build comes here
    if source != VITEST || !super::test_patterns::bench_build() {
        return None;
    }
    super::load_builtin::tr_module_path("tr:bench")
}

/// `Err` naming vitest and the names when a request through the alias
/// asks for names (`named`'s originals, and `default` when `default`)
/// that `tr:bench` does not export.
pub(super) fn bench_alias_names(
    source: &str,
    named: &[NamedImport],
    default: bool,
) -> Result<(), String> {
    if source != VITEST || !super::test_patterns::bench_build() {
        return Ok(());
    }
    let mut missing: Vec<&str> = Vec::new();
    if default {
        missing.push("default");
    }
    for (orig, _) in named {
        if !BENCH_EXPORTS.contains(&orig.as_str()) && !missing.contains(&orig.as_str()) {
            missing.push(orig);
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "import {{ {} }} from \"{VITEST}\": tr bench reads \"{VITEST}\" as tr:bench, \
         which exports {} and {}",
        missing.join(", "),
        BENCH_EXPORTS[0],
        BENCH_EXPORTS[1]
    ))
}

#[cfg(test)]
mod tests {
    use super::super::load_builtin::builtin_source;
    use super::super::test_patterns::{TestPatterns, with_test_patterns};
    use super::*;
    use std::path::Path;

    fn bench() -> TestPatterns {
        let mut p = TestPatterns::default();
        p.set_bench();
        p
    }

    fn named(names: &[&str]) -> Vec<NamedImport> {
        names.iter().map(|n| (n.to_string(), None)).collect()
    }

    #[test]
    fn only_vitest_in_a_bench_build_is_the_alias() {
        let tr_bench = Some(PathBuf::from("node:tr/bench"));
        assert_eq!(
            with_test_patterns(&bench(), || bench_alias_path("vitest")),
            tr_bench
        );
        let sub = with_test_patterns(&bench(), || bench_alias_path("vitest/config"));
        assert_eq!(sub, None);
        let not_bench = TestPatterns::default();
        assert_eq!(
            with_test_patterns(&not_bench, || bench_alias_path("vitest")),
            None
        );
        // cleared once the bench build is done
        assert_eq!(bench_alias_path("vitest"), None);
    }

    #[test]
    fn a_name_tr_bench_lacks_names_vitest_and_the_name() {
        let ok = with_test_patterns(&bench(), || {
            bench_alias_names("vitest", &named(&["bench", "describe"]), false)
        });
        assert_eq!(ok, Ok(()));
        let err = with_test_patterns(&bench(), || {
            bench_alias_names("vitest", &named(&["bench", "expect", "it", "expect"]), true)
        });
        assert_eq!(
            err.unwrap_err(),
            "import { default, expect, it } from \"vitest\": tr bench reads \"vitest\" as \
             tr:bench, which exports bench and describe"
        );
        // only through the alias
        let other = with_test_patterns(&bench(), || {
            bench_alias_names("tr:bench", &named(&["expect"]), false)
        });
        assert_eq!(other, Ok(()));
        assert_eq!(
            bench_alias_names("vitest", &named(&["expect"]), true),
            Ok(())
        );
    }

    // the list the error names is the module's exports, in both forms
    #[test]
    fn the_names_are_tr_bench_s_exports() {
        let exports = |src: String| -> Vec<String> {
            let mut names: Vec<String> = (src.split("export function ").skip(1))
                .map(|rest| rest.split('(').next().unwrap().to_string())
                .collect();
            names.sort();
            names
        };
        let path = Path::new("node:tr/bench");
        let plain = exports(builtin_source(path).unwrap());
        let in_bench = exports(with_test_patterns(&bench(), || {
            builtin_source(path).unwrap()
        }));
        assert_eq!(plain, BENCH_EXPORTS);
        assert_eq!(in_bench, BENCH_EXPORTS);
    }
}
