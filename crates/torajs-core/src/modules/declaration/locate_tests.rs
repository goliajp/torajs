use super::{bare, declaration_for};
use std::path::PathBuf;

/// A fresh directory holding `files` as (relative path, contents),
/// removed again on drop.
pub(super) struct Disk(PathBuf);

impl Disk {
    pub(super) fn new(tag: &str, files: &[(&str, &str)]) -> Disk {
        let dir = std::env::temp_dir().join(format!("torajs-dts-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (f, text) in files {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
        }
        Disk(dir.canonicalize().unwrap())
    }

    /// Link `link` to the directory `target`, both relative to the root.
    pub(super) fn link(&self, link: &str, target: &str) {
        let at = self.0.join(link);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(self.0.join(target), at).unwrap();
    }

    /// The declaration of `js` for the specifiers `asked` written in the
    /// root, when they read one.
    pub(super) fn declaration(&self, js: &str, asked: &[&str]) -> Option<String> {
        self.declaration_from(js, asked, "")
    }

    /// The declaration of `js` for the specifiers `asked` written in the
    /// directory `from`, when they read one.
    pub(super) fn declaration_from(&self, js: &str, asked: &[&str], from: &str) -> Option<String> {
        let asked: Vec<String> = asked.iter().map(|s| s.to_string()).collect();
        let cache = &mut super::Cache::default();
        let read = declaration_for(&self.0.join(js), &self.0.join(from), &asked, cache);
        let found = read.file.filter(|_| read.one)?;
        Some(
            found
                .strip_prefix(&self.0)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
        )
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_path_specifier_reads_beside_the_file() {
    let disk = Disk::new(
        "types",
        &[
            (
                "p/package.json",
                r#"{"main": "lib/i.js", "types": "t/i.d.ts"}"#,
            ),
            ("p/lib/i.js", ""),
            ("p/lib/i.d.ts", ""),
            ("p/t/i.d.ts", ""),
            (
                "q/package.json",
                r#"{"exports": {".": {"types": "./dist/i.d.ts", "default": "./src/i.js"}}}"#,
            ),
            ("q/src/i.js", ""),
            ("q/src/i.d.ts", ""),
            ("q/dist/i.d.ts", ""),
            ("node_modules/r/package.json", r#"{"types": "t.d.ts"}"#),
            ("node_modules/r/index.js", ""),
            ("node_modules/r/t.d.ts", ""),
        ],
    );
    let decl = |js, s| disk.declaration(js, &[s]);
    assert_eq!(
        decl("p/lib/i.js", "./p/lib/i.js").as_deref(),
        Some("p/lib/i.d.ts")
    );
    assert_eq!(
        decl("q/src/i.js", "./q/src/i.js").as_deref(),
        Some("q/src/i.d.ts")
    );
    assert_eq!(
        decl("node_modules/r/index.js", "./node_modules/r/index.js"),
        None
    );
    assert_eq!(
        decl("node_modules/r/index.js", "r").as_deref(),
        Some("node_modules/r/t.d.ts")
    );
}

#[test]
fn a_types_export_condition_names_the_declaration() {
    let disk = Disk::new(
        "cond",
        &[
            (
                "node_modules/p/package.json",
                r#"{"exports": {
                    ".": {"types": "./t/i.d.ts", "import": "./i.js"},
                    "./nested": {"import": {"types": "./t/n.d.mts", "default": "./n.mjs"}},
                    "./feat/*": {"types": "./t/feat/*.d.ts", "default": "./lib/feat/*.js"},
                    "./plain": "./plain.js",
                    "./late": {"import": "./late.js", "types": "./t/late.d.ts"},
                    "./src": {"types": "./src.ts", "default": "./src.js"}
                }}"#,
            ),
            ("node_modules/p/i.js", ""),
            ("node_modules/p/i.d.ts", ""),
            ("node_modules/p/t/i.d.ts", ""),
            ("node_modules/p/n.mjs", ""),
            ("node_modules/p/t/n.d.mts", ""),
            ("node_modules/p/lib/feat/a/b.js", ""),
            ("node_modules/p/t/feat/a/b.d.ts", ""),
            ("node_modules/p/plain.js", ""),
            ("node_modules/p/plain.d.ts", ""),
            ("node_modules/p/late.js", ""),
            ("node_modules/p/late.d.ts", ""),
            ("node_modules/p/t/late.d.ts", ""),
            ("node_modules/p/src.js", ""),
            ("node_modules/p/src.ts", ""),
            ("node_modules/p/src.d.ts", ""),
        ],
    );
    let decl = |js: &str, s| disk.declaration(&format!("node_modules/p/{js}"), &[s]);
    assert_eq!(
        decl("i.js", "p").as_deref(),
        Some("node_modules/p/t/i.d.ts")
    );
    assert_eq!(
        decl("n.mjs", "p/nested").as_deref(),
        Some("node_modules/p/t/n.d.mts")
    );
    assert_eq!(
        decl("lib/feat/a/b.js", "p/feat/a/b").as_deref(),
        Some("node_modules/p/t/feat/a/b.d.ts")
    );
    // a JavaScript target is read for the declaration beside it
    assert_eq!(
        decl("plain.js", "p/plain").as_deref(),
        Some("node_modules/p/plain.d.ts")
    );
    // conditions match in the manifest's key order, `import` first here
    assert_eq!(
        decl("late.js", "p/late").as_deref(),
        Some("node_modules/p/late.d.ts")
    );
    // tsc reads TypeScript source, which declares nothing here
    assert_eq!(decl("src.js", "p/src"), None);
}

#[test]
fn an_exports_target_tsc_does_not_take_is_passed_over() {
    let disk = Disk::new(
        "condbad",
        &[
            (
                "node_modules/p/package.json",
                r#"{"exports": {
                    ".": {"types": ["../bad.d.ts", "./gone.d.ts", "./t.d.ts"], "default": "./i.js"},
                    "./c": {"import": {"types": "/abs/c.d.ts"}, "types": "./c.d.ts", "default": "./c.js"},
                    "./e": {"import": [], "types": "./e.d.ts", "default": "./e.js"},
                    "./n": {"types": null, "default": "./n.js"},
                    "./v": {"types@>=4": "./v.d.ts", "default": "./v.js"}
                }, "typesVersions": {"*": {"*": ["ts/*"]}}}"#,
            ),
            ("node_modules/p/i.js", ""),
            ("node_modules/p/t.d.ts", ""),
            ("node_modules/p/c.js", ""),
            ("node_modules/p/c.d.ts", ""),
            ("node_modules/p/e.js", ""),
            ("node_modules/p/e.d.ts", ""),
            ("node_modules/p/n.js", ""),
            ("node_modules/p/n.d.ts", ""),
            ("node_modules/p/v.js", ""),
            ("node_modules/p/v.d.ts", ""),
        ],
    );
    let decl = |js: &str, s| disk.declaration(&format!("node_modules/p/{js}"), &[s]);
    // an invalid target, a missing file and an empty array pass on to
    // the next one; `typesVersions` is not read beside `"exports"`
    assert_eq!(decl("i.js", "p").as_deref(), Some("node_modules/p/t.d.ts"));
    assert_eq!(
        decl("c.js", "p/c").as_deref(),
        Some("node_modules/p/c.d.ts")
    );
    assert_eq!(
        decl("e.js", "p/e").as_deref(),
        Some("node_modules/p/e.d.ts")
    );
    // `null` ends the walk
    assert_eq!(decl("n.js", "p/n"), None);
    // a condition tsc matches against its own version is not read here
    assert_eq!(decl("v.js", "p/v"), None);
}

#[test]
fn specifiers_that_read_apart_declare_nothing() {
    let disk = Disk::new(
        "apart",
        &[
            (
                "node_modules/p/package.json",
                r#"{"exports": {
                    ".": {"types": "./a.d.ts", "default": "./i.js"},
                    "./again": {"types": "./a.d.ts", "default": "./i.js"},
                    "./other": {"types": "./b.d.ts", "default": "./i.js"}
                }}"#,
            ),
            ("node_modules/p/i.js", ""),
            ("node_modules/p/a.d.ts", ""),
            ("node_modules/p/b.d.ts", ""),
            (
                "node_modules/q/package.json",
                r#"{"main": "lib/i.js", "types": "t/q.d.ts"}"#,
            ),
            ("node_modules/q/lib/i.js", ""),
            ("node_modules/q/t/q.d.ts", ""),
        ],
    );
    let p = "node_modules/p/i.js";
    assert_eq!(
        disk.declaration(p, &["p", "p/again"]).as_deref(),
        Some("node_modules/p/a.d.ts")
    );
    assert_eq!(disk.declaration(p, &["p", "p/other"]), None);
    let q = "node_modules/q/lib/i.js";
    assert_eq!(
        disk.declaration(q, &["q"]).as_deref(),
        Some("node_modules/q/t/q.d.ts")
    );
    // the main entry by its path reads none, leaving the module to "q"
    assert_eq!(disk.declaration(q, &["q/lib/i.js"]), None);
    let both = disk.declaration(q, &["q", "q/lib/i.js"]);
    assert_eq!(both.as_deref(), Some("node_modules/q/t/q.d.ts"));
    // a module reached without a specifier seen here
    assert_eq!(disk.declaration(q, &[]), None);
}

#[test]
fn each_javascript_extension_has_its_own_sibling() {
    let disk = Disk::new(
        "ext",
        &[
            ("a.mjs", ""),
            ("a.d.mts", ""),
            ("a.d.ts", ""),
            ("b.ts", ""),
            ("b.d.ts", ""),
            ("c.js", ""),
        ],
    );
    assert_eq!(
        disk.declaration("a.mjs", &["./a.mjs"]).as_deref(),
        Some("a.d.mts")
    );
    // a TypeScript module carries its own types
    assert_eq!(disk.declaration("b.ts", &["./b"]), None);
    assert_eq!(disk.declaration("c.js", &["./c.js"]), None);
}

#[test]
fn types_versions_leave_the_package_undeclared() {
    let disk = Disk::new(
        "versions",
        &[
            (
                "node_modules/p/package.json",
                r#"{"main": "index.js", "types": "index.d.ts", "typesVersions": {"*": {"*": ["ts5/*"]}}}"#,
            ),
            ("node_modules/p/index.js", ""),
            ("node_modules/p/index.d.ts", ""),
            ("node_modules/p/ts5/index.d.ts", ""),
            ("node_modules/p/other.js", ""),
            ("node_modules/p/other.d.ts", ""),
        ],
    );
    assert_eq!(disk.declaration("node_modules/p/index.js", &["p"]), None);
    assert_eq!(
        disk.declaration("node_modules/p/other.js", &["p/other"]),
        None
    );
}

#[test]
fn a_bare_specifier_names_a_package_and_a_subpath() {
    let split = |s| bare(s).map(|(n, p)| format!("{n} {p}"));
    assert_eq!(split("pkg").as_deref(), Some("pkg ."));
    assert_eq!(split("pkg/a/b.js").as_deref(), Some("pkg ./a/b.js"));
    assert_eq!(split("@s/q").as_deref(), Some("@s/q ."));
    assert_eq!(split("@s/q/x").as_deref(), Some("@s/q ./x"));
    assert_eq!(split("@s"), None);
}
