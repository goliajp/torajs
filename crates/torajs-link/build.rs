// The tests and probes that read the real runtime staticlibs find them
// where `scripts/release-build.sh` writes them, `target/<triple>/release`;
// the triple is the one this crate is compiled for.
fn main() {
    let target = std::env::var("TARGET").expect("cargo sets TARGET for build scripts");
    println!("cargo:rustc-env=TORAJS_BUILD_TARGET={target}");
    println!("cargo:rerun-if-changed=build.rs");
}
