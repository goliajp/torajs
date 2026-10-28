//! `runtime_image!("ENV_A", "ENV_B", ...)` — each argument names an
//! env var the embedding crate's build script set to a staticlib
//! path. The macro reads those archives in the given order (link
//! search order), builds the runtime image of the members a program can
//! pull (`image::build_reachable`) and expands to it as one
//! byte-string literal; nothing is written to disk.
//!
//! `runtime_image!(target = "<triple>", "ENV_A", ...)` reads another
//! target's archives instead: each name gets the `__<TRIPLE>` suffix
//! (upper case, `-` as `_`) the build script gives that target's paths.
//!
//! Dependency tracking: the expansion also names every archive in an
//! unused `include_bytes!`, which puts the file in rustc's dep-info
//! (cargo rebuilds the crate when an archive changes) without
//! embedding it — an unused `const _` is evaluated, not emitted.

use proc_macro::{Literal, TokenStream};
use torajs_rtimage::macro_args::{env_path, literal_args};

#[proc_macro]
pub fn runtime_image(input: TokenStream) -> TokenStream {
    const MAC: &str = "runtime_image!";
    let (triple, lits) = literal_args(input, MAC);
    let paths: Vec<String> = lits.iter().map(|l| env_path(l, &triple, MAC)).collect();
    let archives: Vec<Vec<u8>> = paths
        .iter()
        .map(|p| std::fs::read(p).unwrap_or_else(|e| panic!("runtime_image!: read {p}: {e}")))
        .collect();
    let borrowed: Vec<&[u8]> = archives.iter().map(Vec::as_slice).collect();
    let image = torajs_rtimage::image::build_reachable(&borrowed)
        .unwrap_or_else(|e| panic!("runtime_image!: {e:?}"));

    let mut src = String::from("{\n");
    for p in &paths {
        src.push_str(&format!("const _: &[u8] = include_bytes!({p:?});\n"));
    }
    src.push_str(&format!("{}\n}}", Literal::byte_string(&image)));
    src.parse()
        .expect("runtime_image!: generated expression parses")
}
