use super::{find_module_file, resolve_path};
use crate::modules::is_builtin_module_source;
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
        resolve_path(&self.0, source).map(|p| {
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
        resolve_path(&disk.0.join("e"), ".").unwrap(),
        disk.0.join("e/index.ts")
    );
    assert_eq!(disk.resolve("./d/inner").unwrap(), "d/inner.mts");
    assert_eq!(disk.resolve("./m").unwrap(), "m.mjs");
    let abs = disk.0.join("d").to_string_lossy().into_owned();
    assert_eq!(disk.resolve(&abs).unwrap(), "d/index.ts");
    // two spellings of one file meet at one canonical path
    assert_eq!(
        resolve_path(&disk.0.join("d"), "../m.mjs").unwrap(),
        resolve_path(&disk.0, "./m").unwrap()
    );
}

#[test]
fn an_uncompiled_hit_is_an_error_not_a_fall_through() {
    let disk = Disk::new("kind", &["v.tsx", "v.ts", "c.cts", "j.json", "t.txt"]);
    for (source, ext) in [
        ("./v", ".tsx"),
        ("./c", ".cts"),
        ("./j", ".json"),
        ("./t.txt", ".txt"),
    ] {
        let err = disk.resolve(source).unwrap_err();
        assert!(err.contains(&format!("is a {ext} file")), "{source}: {err}");
    }
    assert!(
        disk.resolve("./missing")
            .unwrap_err()
            .starts_with("import path not found")
    );
    assert_eq!(find_module_file(&disk.0, "./missing"), Ok(None));
    assert!(find_module_file(&disk.0, "./c").is_err());
}

#[test]
fn specifiers_that_name_no_file() {
    let disk = Disk::new("spec", &["lib.ts", "fs.ts"]);
    // a bare name is a package, never a file beside the importer
    assert!(disk.resolve("lib").is_err());
    assert!(disk.resolve("#lib").is_err());
    assert!(disk.resolve("node:path").unwrap_err().contains("node:path"));
    assert_eq!(disk.resolve("./fs").unwrap(), "fs.ts");
    for s in ["fs", "node:fs", "fs/promises", "node:fs/promises"] {
        assert!(is_builtin_module_source(s), "{s}");
    }
    for s in ["./fs", "path", "node:path", "node:fs/x"] {
        assert!(!is_builtin_module_source(s), "{s}");
    }
}
