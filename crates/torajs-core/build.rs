//! Build script — turn on `cfg(torajs_checks)` in the `iter` gate
//! build and the test builds only, and hash the sources that define
//! the injected `Error` hierarchy's unit.

use std::env;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set by cargo"));
    let hash = error_unit_sources();
    std::fs::write(out_dir.join("error_unit_sources.rs"), format!("{hash:?}"))
        .expect("build.rs: write error_unit_sources.rs");
    // OUT_DIR layout (cargo internal):
    //   <target>/<profile>/build/<crate>-<hash>/out
    // Pop 3 to reach <target>/<profile>/.
    let mut target_profile_dir = out_dir;
    for _ in 0..3 {
        target_profile_dir.pop();
    }
    // The checks that two phases agree, which cost compile time: on in
    // the `iter` gate build and the test builds only, so neither the
    // release tr nor a `release-vanilla` control carries them.
    if target_profile_dir
        .file_name()
        .is_some_and(|p| p == "iter" || p == "debug")
    {
        println!("cargo::rustc-cfg=torajs_checks");
    }
}

/// The runtime's half of what the hierarchy's unit is compiled
/// against, as paths under `crates/`: the field offsets the
/// constructor kernel writes at, and the factory signatures the
/// constructor parameter lists are pinned to.
const ERROR_UNIT_RUNTIME_SOURCES: [&str; 2] = [
    "torajs-anyvalue/src/error_ctor.rs",
    "torajs-throw/src/registry.rs",
];

/// The class injection: `<this>.rs` and every `.rs` file under it.
const ERROR_UNIT_INJECTION: &str = "torajs-core/src/ast/inject_builtin_classes";

/// SHA-256 over the sources that define the injected `Error`
/// hierarchy's unit, one after the other in byte order of their paths
/// under `crates/`: [`ERROR_UNIT_INJECTION`] and
/// [`ERROR_UNIT_RUNTIME_SOURCES`].
fn error_unit_sources() -> [u8; 32] {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let crates = manifest.parent().expect("the crate sits under crates/");
    let mut paths: Vec<String> = ERROR_UNIT_RUNTIME_SOURCES.map(String::from).to_vec();
    paths.push(format!("{ERROR_UNIT_INJECTION}.rs"));
    rs_files_under(crates, ERROR_UNIT_INJECTION, &mut paths);
    paths.sort();
    let mut all = Vec::new();
    for p in &paths {
        println!("cargo::rerun-if-changed={}", crates.join(p).display());
        let bytes = std::fs::read(crates.join(p)).unwrap_or_else(|e| panic!("read {p}: {e}"));
        all.extend_from_slice(&bytes);
    }
    torajs_crypto::sha2::sha256(&all)
}

/// Add every `.rs` file under `root/dir`, as its path under `root`.
fn rs_files_under(root: &Path, dir: &str, out: &mut Vec<String>) {
    // a file added to or removed from the directory changes the hash
    println!("cargo::rerun-if-changed={}", root.join(dir).display());
    let entries = std::fs::read_dir(root.join(dir)).unwrap_or_else(|e| panic!("read {dir}: {e}"));
    for entry in entries {
        let entry = entry.unwrap_or_else(|e| panic!("read {dir}: {e}"));
        let path = format!("{dir}/{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            rs_files_under(root, &path, out);
        } else if path.ends_with(".rs") {
            out.push(path);
        }
    }
}
