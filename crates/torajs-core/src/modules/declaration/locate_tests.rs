use super::declaration_for;
use std::path::PathBuf;

/// A fresh directory holding `files` as (relative path, contents),
/// removed again on drop.
struct Disk(PathBuf);

impl Disk {
    fn new(tag: &str, files: &[(&str, &str)]) -> Disk {
        let dir = std::env::temp_dir().join(format!("torajs-dts-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (f, text) in files {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
        }
        Disk(dir.canonicalize().unwrap())
    }

    fn declaration(&self, js: &str) -> Option<String> {
        let found = declaration_for(&self.0.join(js))?;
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
fn package_types_come_before_a_sibling() {
    let disk = Disk::new(
        "types",
        &[
            (
                "p/package.json",
                r#"{"main": "lib/i.js", "types": "t/i.d.ts"}"#,
            ),
            ("p/lib/i.js", ""),
            ("p/lib/i.d.ts", ""),
            ("p/lib/other.js", ""),
            ("p/lib/other.d.ts", ""),
            ("p/t/i.d.ts", ""),
        ],
    );
    assert_eq!(
        disk.declaration("p/lib/i.js").as_deref(),
        Some("p/t/i.d.ts")
    );
    // `types` declares the main entry only
    assert_eq!(
        disk.declaration("p/lib/other.js").as_deref(),
        Some("p/lib/other.d.ts")
    );
}

#[test]
fn a_package_with_exports_falls_back_to_the_sibling() {
    let disk = Disk::new(
        "exports",
        &[
            (
                "p/package.json",
                r#"{"main": "i.js", "types": "t.d.ts", "exports": "./i.js"}"#,
            ),
            ("p/i.js", ""),
            ("p/t.d.ts", ""),
            ("p/i.d.ts", ""),
        ],
    );
    assert_eq!(disk.declaration("p/i.js").as_deref(), Some("p/i.d.ts"));
}

#[test]
fn a_missing_types_file_falls_back_to_the_sibling() {
    let disk = Disk::new(
        "gone",
        &[
            ("p/package.json", r#"{"main": "i.js", "types": "t.d.ts"}"#),
            ("p/i.js", ""),
            ("p/i.d.ts", ""),
        ],
    );
    assert_eq!(disk.declaration("p/i.js").as_deref(), Some("p/i.d.ts"));
}

#[test]
fn a_types_export_condition_leaves_the_module_undeclared() {
    let disk = Disk::new(
        "cond",
        &[
            (
                "p/package.json",
                r#"{"exports": {".": {"types": "./t.d.ts", "import": "./i.js"}}}"#,
            ),
            ("p/i.js", ""),
            ("p/i.d.ts", ""),
            ("p/t.d.ts", ""),
        ],
    );
    assert_eq!(disk.declaration("p/i.js"), None);
}

#[test]
fn the_package_a_bare_specifier_names_types_its_main_entry() {
    let disk = Disk::new(
        "root",
        &[
            (
                "node_modules/p/package.json",
                r#"{"main": "lib/i.js", "types": "t/i.d.ts"}"#,
            ),
            ("node_modules/p/lib/package.json", r#"{"type": "module"}"#),
            ("node_modules/p/lib/i.js", ""),
            ("node_modules/p/lib/i.d.ts", ""),
            ("node_modules/p/t/i.d.ts", ""),
            (
                "node_modules/@s/q/package.json",
                r#"{"main": "i.js", "types": "q.d.ts"}"#,
            ),
            ("node_modules/@s/q/i.js", ""),
            ("node_modules/@s/q/q.d.ts", ""),
        ],
    );
    assert_eq!(
        disk.declaration("node_modules/p/lib/i.js").as_deref(),
        Some("node_modules/p/t/i.d.ts")
    );
    assert_eq!(
        disk.declaration("node_modules/@s/q/i.js").as_deref(),
        Some("node_modules/@s/q/q.d.ts")
    );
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
    assert_eq!(disk.declaration("a.mjs").as_deref(), Some("a.d.mts"));
    // a TypeScript module carries its own types
    assert_eq!(disk.declaration("b.ts"), None);
    assert_eq!(disk.declaration("c.js"), None);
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
    assert_eq!(disk.declaration("node_modules/p/index.js"), None);
    assert_eq!(disk.declaration("node_modules/p/other.js"), None);
}
