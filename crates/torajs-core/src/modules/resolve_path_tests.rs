use super::{DEFAULT_CONDITIONS, find_module_file, resolve_path, resolve_require};
use std::path::PathBuf;

/// A fresh directory holding `files` (relative paths, each created
/// empty), removed again on drop.
struct Disk(PathBuf);

impl Disk {
    fn new(tag: &str, files: &[&str]) -> Disk {
        let dir =
            std::env::temp_dir().join(format!("torajs-resolve-path-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in files {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, "").unwrap();
        }
        Disk(dir.canonicalize().unwrap())
    }

    fn resolve(&self, source: &str) -> Result<String, String> {
        resolve_path(&self.0, source, DEFAULT_CONDITIONS).map(|p| {
            p.strip_prefix(&self.0)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn appends_before_replacing() {
    let disk = Disk::new("append", &["a.ts", "a.b.ts", "q.ts", "q.js.ts", "x.ts"]);
    assert_eq!(disk.resolve("./a.b").unwrap(), "a.b.ts");
    assert_eq!(disk.resolve("./q.js").unwrap(), "q.js.ts");
    assert_eq!(disk.resolve("./x.js").unwrap(), "x.ts");
    assert_eq!(disk.resolve("./x").unwrap(), "x.ts");
}

#[test]
fn directories_and_absolute_paths() {
    let disk = Disk::new(
        "dir",
        &["d/index.ts", "d/inner.mts", "m.mjs", "e.ts", "e/index.ts"],
    );
    assert_eq!(disk.resolve("./d").unwrap(), "d/index.ts");
    assert_eq!(disk.resolve("./d/").unwrap(), "d/index.ts");
    // a specifier that names a directory skips the file probes
    assert_eq!(disk.resolve("./e").unwrap(), "e.ts");
    assert_eq!(disk.resolve("./e/").unwrap(), "e/index.ts");
    assert_eq!(disk.resolve("./e/.").unwrap(), "e/index.ts");
    assert_eq!(disk.resolve("./e/d/..").unwrap(), "e/index.ts");
    assert_eq!(
        resolve_path(&disk.0.join("e"), ".", DEFAULT_CONDITIONS).unwrap(),
        disk.0.join("e/index.ts")
    );
    assert_eq!(disk.resolve("./d/inner").unwrap(), "d/inner.mts");
    assert_eq!(disk.resolve("./m").unwrap(), "m.mjs");
    let abs = disk.0.join("d").to_string_lossy().into_owned();
    assert_eq!(disk.resolve(&abs).unwrap(), "d/index.ts");
    // two spellings of one file meet at one canonical path
    assert_eq!(
        resolve_path(&disk.0.join("d"), "../m.mjs", DEFAULT_CONDITIONS).unwrap(),
        resolve_path(&disk.0, "./m", DEFAULT_CONDITIONS).unwrap()
    );
}

#[test]
fn an_uncompiled_hit_is_an_error_not_a_fall_through() {
    let disk = Disk::new(
        "kind",
        &["v.tsx", "v.ts", "c.cts", "j.json", "t.txt", "x.jsx"],
    );
    // a `.tsx` / `.jsx` hit compiles, under the TSX dialect
    assert_eq!(disk.resolve("./v").unwrap(), "v.tsx");
    assert_eq!(disk.resolve("./x").unwrap(), "x.jsx");
    // a `.json` hit is a JSON module
    assert_eq!(disk.resolve("./j").unwrap(), "j.json");
    for (source, ext) in [("./c", ".cts"), ("./t.txt", ".txt")] {
        let err = disk.resolve(source).unwrap_err();
        assert!(err.contains(&format!("is a {ext} file")), "{source}: {err}");
    }
    assert!(
        disk.resolve("./missing")
            .unwrap_err()
            .starts_with("import path not found")
    );
    assert_eq!(
        find_module_file(&disk.0, "./missing", DEFAULT_CONDITIONS),
        Ok(None)
    );
    assert!(find_module_file(&disk.0, "./c", DEFAULT_CONDITIONS).is_err());
}

#[test]
fn a_require_loads_what_an_import_refuses() {
    let disk = Disk::new(
        "require",
        &[
            "c.cts",
            "j.cjs",
            "t.txt",
            "node_modules/p/package.json",
            "node_modules/p/r.cjs",
            "node_modules/p/i.js",
        ],
    );
    std::fs::write(
        disk.0.join("node_modules/p/package.json"),
        r#"{"exports": {"import": "./i.js", "require": "./r.cjs"}}"#,
    )
    .unwrap();
    let required = |s: &str| {
        resolve_require(&disk.0, s, DEFAULT_CONDITIONS).map(|p| {
            p.map(|p| {
                p.strip_prefix(&disk.0)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
        })
    };
    assert_eq!(required("./c").unwrap().unwrap(), "c.cts");
    assert_eq!(required("./j.cjs").unwrap().unwrap(), "j.cjs");
    assert!(
        disk.resolve("./j.cjs")
            .unwrap_err()
            .contains("is a .cjs file")
    );
    assert!(required("./t.txt").unwrap_err().contains("is a .txt file"));
    // a file or package that is not there throws where the require runs
    assert_eq!(required("./gone").unwrap(), None);
    assert_eq!(required("q").unwrap(), None);
    // a package entry matches `require` where an import matches `import`
    assert_eq!(required("p").unwrap().unwrap(), "node_modules/p/r.cjs");
    assert_eq!(disk.resolve("p").unwrap(), "node_modules/p/i.js");
}

#[test]
fn a_require_of_a_built_in_module_is_refused() {
    let disk = Disk::new("require-builtin", &["fs.cjs", "package.json"]);
    std::fs::write(
        disk.0.join("package.json"),
        r##"{"imports": {"#p": "node:path"}}"##,
    )
    .unwrap();
    // `fs` beside the importer is a built-in name all the same; `#p` maps to
    // one, and `node:nope` is no module tr implements
    for spec in [
        "fs",
        "node:fs",
        "node:path",
        "fs/promises",
        "#p",
        "node:nope",
    ] {
        let err = resolve_require(&disk.0, spec, DEFAULT_CONDITIONS).unwrap_err();
        assert_eq!(
            err,
            format!("require {spec}: require of a built-in module is not supported yet")
        );
    }
    // the import of an implemented one still resolves
    assert!(resolve_path(&disk.0, "node:path", DEFAULT_CONDITIONS).is_ok());
}

#[test]
fn specifiers_that_name_no_file() {
    let disk = Disk::new("spec", &["lib.ts", "fs.ts"]);
    // a bare name is a package, never a file beside the importer
    assert!(disk.resolve("lib").is_err());
    assert!(disk.resolve("#lib").is_err());
    assert!(disk.resolve("node:zlib").unwrap_err().contains("node:zlib"));
    assert_eq!(disk.resolve("./fs").unwrap(), "fs.ts");
    // an implemented builtin loads from its virtual path
    for (s, path) in [
        ("fs", "node:fs"),
        ("node:fs", "node:fs"),
        ("fs/promises", "node:fs/promises"),
        ("node:fs/promises", "node:fs/promises"),
        ("url", "node:url"),
        ("node:url", "node:url"),
        ("path", "node:path"),
        ("node:path", "node:path"),
        ("path/posix", "node:path"),
        ("node:path/posix", "node:path"),
        ("events", "node:events"),
        ("node:events", "node:events"),
        ("os", "node:os"),
        ("node:os", "node:os"),
        ("child_process", "node:child_process"),
        ("node:child_process", "node:child_process"),
        ("assert", "node:assert"),
        ("node:assert", "node:assert"),
        ("assert/strict", "node:assert/strict"),
        ("node:assert/strict", "node:assert/strict"),
        ("util", "node:util"),
        ("node:util", "node:util"),
        ("util/types", "node:util/types"),
        ("node:util/types", "node:util/types"),
        ("node:test", "node:test"),
    ] {
        let found = resolve_path(&disk.0, s, DEFAULT_CONDITIONS);
        assert_eq!(found, Ok(PathBuf::from(path)), "{s}");
    }
    for s in [
        "zlib",
        "node:zlib",
        "path/win32",
        "node:fs/x",
        "node:internal/util/inspect",
        "internal/util/inspect",
        "test",
    ] {
        assert!(resolve_path(&disk.0, s, DEFAULT_CONDITIONS).is_err(), "{s}");
    }
}

#[test]
fn packages_resolve_through_node_modules_by_their_real_path() {
    let disk = Disk::new(
        "pkg",
        &[
            "src/p/package.json",
            "src/p/index.js",
            "app/package.json",
            "app/lib/a.ts",
            "app/m.tsx",
        ],
    );
    let write = |f: &str, text: &str| std::fs::write(disk.0.join(f), text).unwrap();
    write("src/p/package.json", r#"{"exports": "./index.js"}"#);
    write(
        "app/package.json",
        r##"{"imports": {"#a": "./lib/a.js", "#m": "./m.tsx", "#fs": "node:fs"}}"##,
    );
    std::fs::create_dir_all(disk.0.join("app/node_modules")).unwrap();
    std::os::unix::fs::symlink(disk.0.join("src/p"), disk.0.join("app/node_modules/p")).unwrap();
    let lib = disk.0.join("app/lib");
    // the symlink is followed: the module is the file at its real path
    assert_eq!(
        resolve_path(&lib, "p", DEFAULT_CONDITIONS).unwrap(),
        disk.0.join("src/p/index.js")
    );
    assert_eq!(
        resolve_path(&lib, "#a", DEFAULT_CONDITIONS).unwrap(),
        disk.0.join("app/lib/a.ts")
    );
    assert_eq!(
        resolve_path(&lib, "#m", DEFAULT_CONDITIONS).unwrap(),
        disk.0.join("app/m.tsx")
    );
    assert_eq!(
        resolve_path(&lib, "#fs", DEFAULT_CONDITIONS),
        Ok(PathBuf::from("node:fs"))
    );
    assert!(
        resolve_path(&lib, "p/x", DEFAULT_CONDITIONS)
            .unwrap_err()
            .contains("not defined by \"exports\"")
    );
    assert!(
        resolve_path(&lib, "#zz", DEFAULT_CONDITIONS)
            .unwrap_err()
            .contains("not defined")
    );
    assert_eq!(find_module_file(&lib, "nope", DEFAULT_CONDITIONS), Ok(None));
}

// Node's packages documentation, "Conditional exports": `module-sync`
// matches whether the package is loaded through `import`, `import()`
// or `require()`, and the keys of a conditions object are tried in
// the order they are written, earlier entries first
#[test]
fn module_sync_is_matched_in_key_order() {
    let disk = Disk::new(
        "msync",
        &[
            "node_modules/first/package.json",
            "node_modules/first/sync.js",
            "node_modules/first/def.js",
            "node_modules/after/package.json",
            "node_modules/after/imp.js",
            "node_modules/after/sync.js",
            "node_modules/skip/package.json",
            "node_modules/skip/sync.js",
        ],
    );
    let write = |f: &str, text: &str| std::fs::write(disk.0.join(f), text).unwrap();
    write(
        "node_modules/first/package.json",
        r#"{"exports": {"module-sync": "./sync.js", "default": "./def.js"}}"#,
    );
    write(
        "node_modules/after/package.json",
        r#"{"exports": {"import": "./imp.js", "module-sync": "./sync.js"}}"#,
    );
    write(
        "node_modules/skip/package.json",
        r#"{"exports": {"types": "./t.d.ts", "module": "./m.js", "module-sync": "./sync.js"}}"#,
    );
    assert_eq!(disk.resolve("first").unwrap(), "node_modules/first/sync.js");
    assert_eq!(disk.resolve("after").unwrap(), "node_modules/after/imp.js");
    assert_eq!(disk.resolve("skip").unwrap(), "node_modules/skip/sync.js");
}

// `--conditions` adds names to the set a conditions object is matched
// against; the object's own key order still decides, as in Bun and
// Node: an added condition written after `import` loses to it, and
// one written before it wins
#[test]
fn added_conditions_match_in_key_order() {
    let disk = Disk::new(
        "conds",
        &[
            "node_modules/p/package.json",
            "node_modules/p/dev.js",
            "node_modules/p/imp.js",
            "node_modules/p/def.js",
            "package.json",
            "hdev.ts",
            "hdef.ts",
        ],
    );
    let write = |f: &str, text: &str| std::fs::write(disk.0.join(f), text).unwrap();
    write(
        "node_modules/p/package.json",
        r#"{"exports": {
            ".": {"dev": "./dev.js", "import": "./imp.js"},
            "./late": {"import": "./imp.js", "dev": "./dev.js"},
            "./nested": {"dev": {"other": "./imp.js", "default": "./dev.js"}, "default": "./def.js"}
        }}"#,
    );
    write(
        "package.json",
        r##"{"imports": {"#h": {"dev": "./hdev.ts", "default": "./hdef.ts"}}}"##,
    );
    let mut dev = DEFAULT_CONDITIONS.to_vec();
    dev.push("dev");
    let at = |source: &str, conditions: &[&str]| {
        resolve_path(&disk.0, source, conditions)
            .unwrap()
            .strip_prefix(&disk.0)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    assert_eq!(at("p", DEFAULT_CONDITIONS), "node_modules/p/imp.js");
    assert_eq!(at("p", &dev), "node_modules/p/dev.js");
    assert_eq!(at("p/late", &dev), "node_modules/p/imp.js");
    assert_eq!(at("p/nested", DEFAULT_CONDITIONS), "node_modules/p/def.js");
    assert_eq!(at("p/nested", &dev), "node_modules/p/dev.js");
    // `#` imports match under the same set
    assert_eq!(at("#h", DEFAULT_CONDITIONS), "hdef.ts");
    assert_eq!(at("#h", &dev), "hdev.ts");
    // an added name is one condition: `other,dev` is not split
    let mut joined = DEFAULT_CONDITIONS.to_vec();
    joined.push("other,dev");
    assert_eq!(at("p", &joined), "node_modules/p/imp.js");
}
