//! Re-export the runtime staticlib paths torajs-core's build script
//! publishes (`DEP_TORAJS_RUNTIME_<NAME>_STATICLIB_PATH`) as rustc env
//! vars of this crate, under the names `runtime_staticlib_envs!` lists,
//! so `runtime_image!` and `runtime_linked_image!` read the archives
//! torajs-core's build script produced.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=tr.order");
    // tr.order packs the functions `tr build` executes into the fewest pages;
    // the link map next to the binary lets scripts/order-file.sh tell when the
    // names in it have gone stale (nothing matched, nothing moved)
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::rustc-link-arg-bin=tr=-Wl,-order_file,{manifest}/tr.order");
    let mut profile_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    for _ in 0..3 {
        profile_dir.pop();
    }
    println!(
        "cargo::rustc-link-arg-bin=tr=-Wl,-map,{}/tr.map",
        profile_dir.display()
    );
    // Opt-in flag the census build sets (RUSTFLAGS=--cfg=torajs_census);
    // this crate has no [lints] table, so it declares the name itself.
    println!("cargo::rustc-check-cfg=cfg(torajs_census)");
    // an extra target's archives (`TORAJS_EXTRA_TARGETS`) arrive under
    // `..._STATICLIB_PATH__<TRIPLE>`; `cfg(torajs_runtime_<triple>)`
    // tells the crate that target's runtime image can be built
    let mut n = 0;
    let mut triples = std::collections::BTreeSet::new();
    for (key, path) in std::env::vars() {
        if let Some(name) = key.strip_prefix("DEP_TORAJS_RUNTIME_") {
            println!("cargo::rustc-env={name}={path}");
            n += 1;
            if let Some((_, triple)) = name.split_once("_STATICLIB_PATH__") {
                triples.insert(triple.to_lowercase());
            }
        }
    }
    assert!(n > 0, "torajs-core published no staticlib paths");
    let triple = "aarch64_unknown_linux_musl";
    println!("cargo::rustc-check-cfg=cfg(torajs_runtime_{triple})");
    if triples.contains(triple) {
        println!("cargo::rustc-cfg=torajs_runtime_{triple}");
    }
}
