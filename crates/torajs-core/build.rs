//! Build script — turn on `cfg(torajs_checks)` in the `iter` gate
//! build and the test builds only.

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set by cargo"));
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
