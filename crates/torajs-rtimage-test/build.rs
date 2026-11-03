//! Re-export the runtime staticlib paths torajs-runtime-image's build script
//! publishes (`DEP_TORAJS_RUNTIME_<NAME>_STATICLIB_PATH`) as rustc env
//! vars of this crate, under the names `runtime_staticlib_envs!` lists.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let mut n = 0;
    for (key, path) in std::env::vars() {
        if let Some(name) = key.strip_prefix("DEP_TORAJS_RUNTIME_") {
            println!("cargo::rustc-env={name}={path}");
            n += 1;
        }
    }
    assert!(n > 0, "torajs-runtime-image published no staticlib paths");
}
