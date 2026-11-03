use crate::modules::resolve_path::{DEFAULT_CONDITIONS, resolve_path};
use std::path::{Path, PathBuf};

/// A fresh directory holding `files` as (relative path, contents),
/// removed again on drop.
struct Disk(PathBuf);

impl Disk {
    fn new(tag: &str, files: &[(&str, &str)]) -> Disk {
        let dir =
            std::env::temp_dir().join(format!("torajs-tsconfig-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (f, text) in files {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, text).unwrap();
        }
        super::reset();
        Disk(dir.canonicalize().unwrap())
    }

    fn resolve(&self, from: &str, source: &str) -> Result<String, String> {
        resolve_path(&self.0.join(from), source, DEFAULT_CONDITIONS).map(|p| self.rel(&p))
    }

    fn rel(&self, p: &Path) -> String {
        p.strip_prefix(&self.0)
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const PATHS_X: &str = r#"{"compilerOptions": {"paths": {"@x": ["./x.ts"], "@/*": ["./src/*"]}}}"#;

#[test]
fn nearest_config_per_importing_directory() {
    let disk = Disk::new(
        "nearest",
        &[
            ("tsconfig.json", PATHS_X),
            ("x.ts", ""),
            ("src/util.ts", ""),
            (
                "sub/tsconfig.json",
                r#"{"compilerOptions": {"paths": {"@x": ["./own.ts"]}}}"#,
            ),
            ("sub/own.ts", ""),
            ("deep/inner/d.ts", ""),
            (
                "bare/tsconfig.json",
                r#"{"compilerOptions": {"strict": true}}"#,
            ),
        ],
    );
    assert_eq!(disk.resolve("", "@x").unwrap(), "x.ts");
    assert_eq!(disk.resolve("", "@/util").unwrap(), "src/util.ts");
    assert_eq!(disk.resolve("sub", "@x").unwrap(), "sub/own.ts");
    assert_eq!(disk.resolve("deep/inner", "@x").unwrap(), "x.ts");
    // the nearest file declares no paths, so the parent's do not apply
    assert!(disk.resolve("bare", "@x").is_err());
}

#[test]
fn which_specifiers_go_through_paths() {
    let disk = Disk::new(
        "kinds",
        &[
            (
                "tsconfig.json",
                r#"{"compilerOptions": {"paths": {"./rel": ["./t.ts"], "fs": ["./t.ts"], "/abs/*": ["./t.ts"]}}}"#,
            ),
            ("t.ts", ""),
            ("rel.ts", ""),
        ],
    );
    assert_eq!(disk.resolve("", "./rel").unwrap(), "rel.ts");
    assert_eq!(disk.resolve("", "/abs/q").unwrap(), "t.ts");
    // a builtin is never mapped: it loads as the built-in module
    let fs = resolve_path(&disk.0, "fs", DEFAULT_CONDITIONS);
    assert_eq!(fs, Ok(PathBuf::from("node:fs")));
}

#[test]
fn targets_fall_back_and_misses_reach_node_modules() {
    let disk = Disk::new(
        "fallback",
        &[
            (
                "jsconfig.json",
                r#"{"compilerOptions": {"paths": {"f/*": ["./missing/*", "./present/*"], "pkg": ["./nope.ts"], "@d": ["./lib/dir"]}}}"#,
            ),
            ("present/q.ts", ""),
            ("lib/dir/index.ts", ""),
            ("node_modules/pkg/package.json", r#"{"main": "index.js"}"#),
            ("node_modules/pkg/index.js", ""),
        ],
    );
    assert_eq!(disk.resolve("", "f/q").unwrap(), "present/q.ts");
    assert_eq!(disk.resolve("", "@d").unwrap(), "lib/dir/index.ts");
    assert_eq!(
        disk.resolve("", "pkg").unwrap(),
        "node_modules/pkg/index.js"
    );
}

#[test]
fn extends_is_followed_only_to_a_named_file() {
    let base = r#"{"compilerOptions": {"paths": {"@e": ["./x.ts"]}}}"#;
    let disk = Disk::new(
        "extends",
        &[
            ("a/tsconfig.json", r#"{"extends": "../cfg/base.json"}"#),
            ("b/tsconfig.json", r#"{"extends": "../cfg/base"}"#),
            ("c/tsconfig.json", r#"{"extends": "./tsconfig.json"}"#),
            (
                "d/tsconfig.json",
                r#"{"extends": "../cfg/base.json", "compilerOptions": {"paths": {}}}"#,
            ),
            ("cfg/base.json", base),
            ("cfg/x.ts", ""),
        ],
    );
    // targets are relative to the file that declares them
    assert_eq!(disk.resolve("a", "@e").unwrap(), "cfg/x.ts");
    assert!(disk.resolve("b", "@e").is_err());
    assert!(disk.resolve("c", "@e").is_err());
    assert!(disk.resolve("d", "@e").is_err());
}

#[test]
fn a_config_that_is_not_json_is_ignored() {
    let disk = Disk::new(
        "invalid",
        &[
            (
                "tsconfig.json",
                r#"{"compilerOptions": {"paths": {"@x": ["./x.ts"]"#,
            ),
            ("x.ts", ""),
            ("y.ts", ""),
        ],
    );
    assert!(disk.resolve("", "@x").is_err());
    assert_eq!(disk.resolve("", "./y").unwrap(), "y.ts");
}

const PKG_Q: &str = r#"{"main": "index.js"}"#;

#[test]
fn base_url_is_read_as_bun_reads_it() {
    let disk = Disk::new(
        "baseurl",
        &[
            (
                "moved/tsconfig.json",
                r#"{"compilerOptions": {"baseUrl": "./src", "paths": {"@/*": ["*"]}}}"#,
            ),
            ("moved/x.ts", ""),
            ("moved/src/x.ts", ""),
            (
                "same/tsconfig.json",
                r#"{"compilerOptions": {"baseUrl": "./", "paths": {"@/*": ["src/*"]}}}"#,
            ),
            ("same/src/x.ts", ""),
            ("same/node_modules/q/package.json", PKG_Q),
            ("same/node_modules/q/index.js", ""),
            (
                "bare/tsconfig.json",
                r#"{"compilerOptions": {"baseUrl": "./src"}}"#,
            ),
            ("bare/src/foo.ts", ""),
            ("bare/node_modules/foo/package.json", PKG_Q),
            ("bare/node_modules/foo/index.js", ""),
            ("bare/node_modules/q/package.json", PKG_Q),
            ("bare/node_modules/q/index.js", ""),
            (
                "inherited/cfg/base.json",
                r#"{"compilerOptions": {"baseUrl": "."}}"#,
            ),
            (
                "inherited/tsconfig.json",
                r#"{"extends": "./cfg/base.json", "compilerOptions": {"paths": {"@/*": ["./*"]}}}"#,
            ),
            ("inherited/x.ts", ""),
            ("inherited/cfg/x.ts", ""),
            (
                "star/tsconfig.json",
                r#"{"compilerOptions": {"baseUrl": "./src", "paths": {"*": ["types/*"]}}}"#,
            ),
            ("star/node_modules/q/package.json", PKG_Q),
            ("star/node_modules/q/index.js", ""),
        ],
    );
    // paths targets are relative to baseUrl, not to the declaring directory
    assert_eq!(disk.resolve("moved", "@/x").unwrap(), "moved/src/x.ts");
    assert_eq!(disk.resolve("same", "@/x").unwrap(), "same/src/x.ts");
    assert_eq!(
        disk.resolve("same", "q").unwrap(),
        "same/node_modules/q/index.js"
    );
    // a bare specifier found under baseUrl wins over a package of the name
    assert_eq!(disk.resolve("bare", "foo").unwrap(), "bare/src/foo.ts");
    assert_eq!(
        disk.resolve("bare", "q").unwrap(),
        "bare/node_modules/q/index.js"
    );
    // baseUrl set by the extended file is relative to that file
    assert_eq!(
        disk.resolve("inherited", "@/x").unwrap(),
        "inherited/cfg/x.ts"
    );
    // a key that matches with no target found under baseUrl falls
    // through to node_modules, as Bun does
    assert_eq!(
        disk.resolve("star", "q").unwrap(),
        "star/node_modules/q/index.js"
    );
}

#[test]
fn a_package_config_in_node_modules_applies_inside_the_package() {
    let disk = Disk::new(
        "nodemods",
        &[
            (
                "tsconfig.json",
                r#"{"compilerOptions": {"paths": {"@p/*": ["./rootlib/*"]}}}"#,
            ),
            ("rootlib/x.ts", ""),
            (
                "node_modules/own/tsconfig.json",
                r#"{"compilerOptions": {"paths": {"@p/*": ["./lib/*"]}}}"#,
            ),
            ("node_modules/own/lib/x.ts", ""),
            (
                "node_modules/plain/tsconfig.json",
                r#"{"compilerOptions": {"strict": true}}"#,
            ),
            ("node_modules/none/index.ts", ""),
        ],
    );
    assert_eq!(
        disk.resolve("node_modules/own", "@p/x").unwrap(),
        "node_modules/own/lib/x.ts"
    );
    // a package config without paths hides the outer one, as in Bun
    assert!(disk.resolve("node_modules/plain", "@p/x").is_err());
    assert_eq!(
        disk.resolve("node_modules/none", "@p/x").unwrap(),
        "rootlib/x.ts"
    );
}

#[cfg(unix)]
#[test]
fn an_extends_loop_through_a_link_ends() {
    let disk = Disk::new(
        "loop",
        &[("tsconfig.json", r#"{"extends": "./link/tsconfig.json"}"#)],
    );
    std::os::unix::fs::symlink(".", disk.0.join("link")).unwrap();
    super::reset();
    assert!(disk.resolve("", "@x").is_err());
}

#[test]
fn jsx_options_come_from_the_directory_itself_and_its_extends_chain() {
    use super::jsx_options;
    let disk = Disk::new(
        "jsx",
        &[
            (
                "tsconfig.json",
                r#"{ // jsonc
                "extends": "./cfg/base.json",
                "compilerOptions": {"jsx": "react", "jsxFactory": "h",},}"#,
            ),
            (
                "cfg/base.json",
                r#"{"compilerOptions": {"jsx": "react-jsx", "jsxFactory": "zz",
                    "jsxFragmentFactory": "F", "jsxImportSource": "preact"}}"#,
            ),
            (
                "both/tsconfig.json",
                r#"{"compilerOptions": {"jsx": "react"}}"#,
            ),
            (
                "both/jsconfig.json",
                r#"{"compilerOptions": {"jsx": "react-jsx"}}"#,
            ),
            (
                "js/jsconfig.json",
                r#"{"compilerOptions": {"jsx": "preserve"}}"#,
            ),
            ("bad/tsconfig.json", r#"{"compilerOptions": {"jsx": "#),
            ("sub/a.ts", ""),
        ],
    );
    let o = jsx_options(&disk.0).unwrap();
    let file = disk.0.join("tsconfig.json").canonicalize().unwrap();
    assert_eq!(o.file, file);
    assert_eq!(o.jsx.as_deref(), Some("react"));
    assert_eq!(o.factory.as_deref(), Some("h"));
    assert_eq!(o.fragment.as_deref(), Some("F"));
    assert_eq!(o.import_source.as_deref(), Some("preact"));
    // a parent's config does not apply
    assert_eq!(jsx_options(&disk.0.join("sub")), None);
    let o = jsx_options(&disk.0.join("both")).unwrap();
    assert_eq!(o.jsx.as_deref(), Some("react"));
    let o = jsx_options(&disk.0.join("js")).unwrap();
    assert_eq!(o.jsx.as_deref(), Some("preserve"));
    let o = jsx_options(&disk.0.join("bad")).unwrap();
    assert_eq!((o.jsx, o.factory), (None, None));
}
