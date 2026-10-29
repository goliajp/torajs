// Behaviour marked "bun 1.4.4" was checked by building the same tree on
// disk and running `bun main.ts` that imports the specifier; behaviour
// marked with a Node step follows Node's ESM resolution algorithm
// (`doc/api/esm.md`, "Resolution Algorithm Specification").

use super::{FileSystem, Module, Resolver, join};
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// Files by absolute path; a directory is any proper prefix ending at a
/// `/`.
struct Disk(Vec<(&'static str, &'static str)>);

impl FileSystem for Disk {
    fn is_file(&self, path: &str) -> bool {
        self.0.iter().any(|(p, _)| *p == path)
    }
    fn is_dir(&self, path: &str) -> bool {
        self.0.iter().any(|(p, _)| {
            p.len() > path.len() && p.starts_with(path) && p[path.len()..].starts_with('/')
        })
    }
    fn read_file(&self, path: &str) -> Option<String> {
        self.0
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, t)| t.to_string())
    }
}

const BUN: &[&str] = &["bun", "node", "import"];

fn pkg(
    disk: &[(&'static str, &'static str)],
    spec: &str,
    from: &str,
) -> Result<String, &'static str> {
    let disk = Disk(disk.to_vec());
    match Resolver::new(&disk, BUN).resolve_package(spec, from) {
        Ok(Module::File(f)) => Ok(f),
        Ok(Module::Builtin(_)) => Err("builtin"),
        Err(e) => Err(e.code()),
    }
}

fn hash(
    disk: &[(&'static str, &'static str)],
    spec: &str,
    from: &str,
) -> Result<Module, &'static str> {
    let disk = Disk(disk.to_vec());
    Resolver::new(&disk, BUN)
        .resolve_hash(spec, from)
        .map_err(|e| e.code())
}

const E: &str = "";

#[test]
fn joins_lexically() {
    assert_eq!(join("/a/b", "./c"), "/a/b/c");
    assert_eq!(join("/a/b", "../c/./d"), "/a/c/d");
    assert_eq!(join("/a/b/", "c/"), "/a/b/c/");
    assert_eq!(join("/a", "/x/y"), "/x/y");
    assert_eq!(join("", "node_modules"), "/node_modules");
    assert_eq!(join("/a", "."), "/a/");
}

// PACKAGE_RESOLVE step 11: the node_modules of the importing directory,
// then of each directory above it; the nearest one wins (bun 1.4.4)
#[test]
fn walks_node_modules_upward() {
    let disk = [
        ("/r/node_modules/p/package.json", "{}"),
        ("/r/node_modules/p/index.js", E),
        ("/r/a/node_modules/p/package.json", "{}"),
        ("/r/a/node_modules/p/index.js", E),
    ];
    assert_eq!(
        pkg(&disk, "p", "/r/a/b").unwrap(),
        "/r/a/node_modules/p/index.js"
    );
    assert_eq!(
        pkg(&disk, "p", "/r/c").unwrap(),
        "/r/node_modules/p/index.js"
    );
    assert_eq!(pkg(&disk, "q", "/r/a"), Err("ERR_MODULE_NOT_FOUND"));
    // no `node_modules/node_modules`: a node_modules directory is skipped
    assert_eq!(
        pkg(&disk, "p", "/r/node_modules").unwrap(),
        "/r/node_modules/p/index.js"
    );
}

// bun 1.4.4: a package directory without "exports" that holds nothing
// for the request does not stop the search (Node would stop there)
#[test]
fn an_empty_package_directory_falls_through() {
    let disk = [
        ("/r/node_modules/p/package.json", "{}"),
        ("/r/node_modules/p/index.js", E),
        ("/r/node_modules/p/x.js", E),
        (
            "/r/a/node_modules/p/package.json",
            r#"{"main": "./gone.js"}"#,
        ),
        ("/r/a/node_modules/p/y.js", E),
    ];
    assert_eq!(
        pkg(&disk, "p", "/r/a").unwrap(),
        "/r/node_modules/p/index.js"
    );
    assert_eq!(pkg(&disk, "p/x", "/r/a").unwrap(), "/r/node_modules/p/x.js");
}

// bun 1.4.4: once a package has "exports", its answer is final
#[test]
fn exports_are_final() {
    let disk = [
        ("/r/node_modules/p/package.json", "{}"),
        ("/r/node_modules/p/index.js", E),
        ("/r/node_modules/p/x.js", E),
        (
            "/r/a/node_modules/p/package.json",
            r#"{"exports": {".": "./i.js"}}"#,
        ),
        ("/r/a/node_modules/p/i.js", E),
        ("/r/a/node_modules/p/x.js", E),
    ];
    assert_eq!(pkg(&disk, "p", "/r/a").unwrap(), "/r/a/node_modules/p/i.js");
    assert_eq!(
        pkg(&disk, "p/x", "/r/a"),
        Err("ERR_PACKAGE_PATH_NOT_EXPORTED")
    );
    let gone = [
        ("/r/node_modules/p/package.json", "{}"),
        ("/r/node_modules/p/index.js", E),
        (
            "/r/a/node_modules/p/package.json",
            r#"{"exports": "./gone.js"}"#,
        ),
    ];
    assert_eq!(pkg(&gone, "p", "/r/a"), Err("ERR_MODULE_NOT_FOUND"));
}

// bun 1.4.4: an exports target is taken as written or with its
// JavaScript extension swapped (`./e.js` finds e.ts, e.tsx, e.mts in
// that order); `./e` finds no e.ts
#[test]
fn exports_targets_only_swap_extensions() {
    let p = |files: &[&'static str], exports: &'static str| {
        let mut disk: Vec<(&'static str, &'static str)> =
            alloc::vec![("/r/node_modules/p/package.json", exports)];
        disk.extend(files.iter().map(|f| (*f, E)));
        pkg(&disk, "p", "/r")
    };
    let swap = r#"{"exports": "./e.js"}"#;
    assert_eq!(
        p(&["/r/node_modules/p/e.js", "/r/node_modules/p/e.ts"], swap).unwrap(),
        "/r/node_modules/p/e.js"
    );
    assert_eq!(
        p(&["/r/node_modules/p/e.tsx", "/r/node_modules/p/e.ts"], swap).unwrap(),
        "/r/node_modules/p/e.ts"
    );
    assert_eq!(
        p(&["/r/node_modules/p/e.mts"], swap).unwrap(),
        "/r/node_modules/p/e.mts"
    );
    assert_eq!(
        p(&["/r/node_modules/p/e.ts"], r#"{"exports": "./e"}"#),
        Err("ERR_MODULE_NOT_FOUND")
    );
}

// bun 1.4.4 matches `bun`, `node`, `import` (and `default`) in key
// order; `module`, `module-sync`, `require`, `browser`, `types` do not
// match
#[test]
fn conditions_subpaths_and_patterns() {
    let disk = [
        (
            "/r/node_modules/@s/p/package.json",
            r#"{"exports": {
                ".": {"types": "./t.d.ts", "module-sync": "./ms.js", "node": "./n.js", "default": "./d.js"},
                "./sub": {"require": "./r.cjs", "import": "./i.mjs"},
                "./f/*": "./lib/*.js",
                "./f/x/*": "./x/*.js",
                "./hidden/*": null
            }}"#,
        ),
        ("/r/node_modules/@s/p/n.js", E),
        ("/r/node_modules/@s/p/i.mjs", E),
        ("/r/node_modules/@s/p/lib/a/b.js", E),
        ("/r/node_modules/@s/p/x/y.ts", E),
        ("/r/node_modules/@s/p/hidden/z.js", E),
    ];
    assert_eq!(
        pkg(&disk, "@s/p", "/r").unwrap(),
        "/r/node_modules/@s/p/n.js"
    );
    assert_eq!(
        pkg(&disk, "@s/p/sub", "/r").unwrap(),
        "/r/node_modules/@s/p/i.mjs"
    );
    assert_eq!(
        pkg(&disk, "@s/p/f/a/b", "/r").unwrap(),
        "/r/node_modules/@s/p/lib/a/b.js"
    );
    // PATTERN_KEY_COMPARE: the longer prefix wins
    assert_eq!(
        pkg(&disk, "@s/p/f/x/y", "/r").unwrap(),
        "/r/node_modules/@s/p/x/y.ts"
    );
    assert_eq!(
        pkg(&disk, "@s/p/hidden/z", "/r"),
        Err("ERR_PACKAGE_PATH_NOT_EXPORTED")
    );
}

// PACKAGE_RESOLVE step 9 / bun 1.4.4: without "exports", "." is
// "main" probed with MAIN_FIELD_EXTENSIONS, then its index, then the
// package's index in NODE_MODULES_EXTENSIONS order; "module" is not read
#[test]
fn main_and_index() {
    let p = |pj: &'static str, files: &[&'static str]| {
        let mut disk: Vec<(&'static str, &'static str)> =
            alloc::vec![("/r/node_modules/p/package.json", pj)];
        disk.extend(files.iter().map(|f| (*f, E)));
        pkg(&disk, "p", "/r").map(|f| f.trim_start_matches("/r/node_modules/p/").to_string())
    };
    let both = r#"{"main": "./m.js", "module": "./mod.js"}"#;
    assert_eq!(
        p(
            both,
            &["/r/node_modules/p/m.js", "/r/node_modules/p/mod.js"]
        )
        .unwrap(),
        "m.js"
    );
    let lib = r#"{"main": "./lib"}"#;
    assert_eq!(
        p(
            lib,
            &["/r/node_modules/p/lib.ts", "/r/node_modules/p/lib/index.js"]
        )
        .unwrap(),
        "lib.ts"
    );
    assert_eq!(
        p(lib, &["/r/node_modules/p/lib/index.js"]).unwrap(),
        "lib/index.js"
    );
    // `.mjs` is not a "main" extension; the package index is tried next
    assert_eq!(
        p(
            r#"{"main": "./m"}"#,
            &["/r/node_modules/p/m.mjs", "/r/node_modules/p/index.mjs"]
        )
        .unwrap(),
        "index.mjs"
    );
    assert_eq!(
        p(
            r#"{"main": "./m"}"#,
            &["/r/node_modules/p/m.ts", "/r/node_modules/p/m.cjs"]
        )
        .unwrap(),
        "m.cjs"
    );
    assert_eq!(
        p(r#"{"main": "./m.js"}"#, &["/r/node_modules/p/m.ts"]).unwrap(),
        "m.ts"
    );
    assert_eq!(
        p(
            "{}",
            &["/r/node_modules/p/index.ts", "/r/node_modules/p/index.js"]
        )
        .unwrap(),
        "index.js"
    );
    // a package.json that is not JSON reads as absent
    assert_eq!(
        p("not json", &["/r/node_modules/p/index.js"]).unwrap(),
        "index.js"
    );
    assert_eq!(p(r#"{"main": "./gone"}"#, &[]), Err("ERR_MODULE_NOT_FOUND"));
}

// bun 1.4.4: inside node_modules the probe order puts JavaScript first
#[test]
fn node_modules_extension_order() {
    let disk = Disk(alloc::vec![
        ("/r/node_modules/p/lib.ts", E),
        ("/r/node_modules/p/lib.js", E),
        ("/r/node_modules/p/d/index.ts", E),
        ("/r/node_modules/p/d/index.mjs", E),
        ("/r/lib.ts", E),
        ("/r/lib.js", E),
        ("/r/d/package.json", r#"{"main": "./z.js"}"#),
        ("/r/d/z.js", E),
        ("/r/d/index.ts", E),
    ]);
    let r = Resolver::new(&disk, BUN);
    assert_eq!(
        r.load_path("/r/node_modules/p/lib").unwrap(),
        "/r/node_modules/p/lib.js"
    );
    assert_eq!(
        r.load_path("/r/node_modules/p/d").unwrap(),
        "/r/node_modules/p/d/index.mjs"
    );
    assert_eq!(r.load_path("/r/lib").unwrap(), "/r/lib.ts");
    // a relative directory's "main" comes before its index
    assert_eq!(r.load_path("/r/d").unwrap(), "/r/d/z.js");
    assert_eq!(r.load_path("/r/d/").unwrap(), "/r/d/z.js");
    assert_eq!(r.load_path("/r/none"), None);
}

// PACKAGE_SELF_RESOLVE (PACKAGE_RESOLVE step 7): the enclosing
// package's own name, only through "exports", before node_modules
#[test]
fn self_reference() {
    let disk = [
        (
            "/r/package.json",
            r#"{"name": "me", "exports": {".": "./lib/a.js", "./b": "./lib/b.ts"}}"#,
        ),
        ("/r/lib/a.js", E),
        ("/r/lib/b.ts", E),
        ("/r/node_modules/me/package.json", "{}"),
        ("/r/node_modules/me/index.js", E),
    ];
    assert_eq!(pkg(&disk, "me", "/r/src").unwrap(), "/r/lib/a.js");
    assert_eq!(pkg(&disk, "me/b", "/r").unwrap(), "/r/lib/b.ts");
    let no_exports = [
        ("/r/package.json", r#"{"name": "me", "main": "./lib/a.js"}"#),
        ("/r/lib/a.js", E),
    ];
    assert_eq!(pkg(&no_exports, "me", "/r"), Err("ERR_MODULE_NOT_FOUND"));
}

// PACKAGE_IMPORTS_RESOLVE through LOOKUP_PACKAGE_SCOPE (bun 1.4.4 for
// the target forms)
#[test]
fn hash_imports() {
    let disk = [
        (
            "/r/package.json",
            r##"{"imports": {"#a": "./src/a.js", "#d/*": "./src/d/*.js", "#p": "p",
                "#c": {"bun": "./src/bun.ts", "default": "./src/def.ts"},
                "#n": "node:fs", "#e": "./src/e", "#/x": "./src/a.js"}}"##,
        ),
        ("/r/src/a.ts", E),
        ("/r/src/d/x.js", E),
        ("/r/src/bun.ts", E),
        ("/r/src/e.ts", E),
        ("/r/node_modules/p/package.json", "{}"),
        ("/r/node_modules/p/index.js", "import '#a';"),
        ("/r/sub/package.json", r#"{"name": "sub"}"#),
        ("/r/bad/package.json", "{ broken"),
    ];
    let file = |s: &str| Module::File(s.to_string());
    assert_eq!(hash(&disk, "#a", "/r/src"), Ok(file("/r/src/a.ts")));
    assert_eq!(hash(&disk, "#d/x", "/r"), Ok(file("/r/src/d/x.js")));
    assert_eq!(
        hash(&disk, "#p", "/r/src"),
        Ok(file("/r/node_modules/p/index.js"))
    );
    assert_eq!(hash(&disk, "#c", "/r"), Ok(file("/r/src/bun.ts")));
    assert_eq!(
        hash(&disk, "#n", "/r"),
        Ok(Module::Builtin("fs".to_string()))
    );
    // Node 25.4: `#/` is a valid prefix (bun 1.4.4 does not resolve it)
    assert_eq!(hash(&disk, "#/x", "/r"), Ok(file("/r/src/a.ts")));
    assert_eq!(hash(&disk, "#e", "/r"), Err("ERR_MODULE_NOT_FOUND"));
    assert_eq!(
        hash(&disk, "#zz", "/r"),
        Err("ERR_PACKAGE_IMPORT_NOT_DEFINED")
    );
    // the nearest package.json is the scope even without "imports"
    assert_eq!(
        hash(&disk, "#a", "/r/sub"),
        Err("ERR_PACKAGE_IMPORT_NOT_DEFINED")
    );
    // bun 1.4.4: a package.json that is not JSON reads as absent, and the
    // scope is the next one up
    assert_eq!(hash(&disk, "#a", "/r/bad"), Ok(file("/r/src/a.ts")));
    // a scope never crosses a node_modules directory
    assert_eq!(
        hash(&disk, "#a", "/r/node_modules/p"),
        Err("ERR_PACKAGE_IMPORT_NOT_DEFINED")
    );
    assert_eq!(
        hash(&disk, "#a", "/elsewhere"),
        Err("ERR_PACKAGE_IMPORT_NOT_DEFINED")
    );
}

#[test]
fn builtins_and_other_specifiers() {
    assert_eq!(pkg(&[], "fs", "/r"), Err("builtin"));
    assert_eq!(pkg(&[], "./x", "/r"), Err("ERR_INVALID_MODULE_SPECIFIER"));
}
