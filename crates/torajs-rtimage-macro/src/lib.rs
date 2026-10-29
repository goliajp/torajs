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
//! Dependency tracking: every archive is registered with
//! `proc_macro::tracked::path`, which puts the file in rustc's dep-info
//! (cargo rebuilds the crate when an archive changes). An unused
//! `const _ = include_bytes!(..)` would do the same but stores each
//! archive's bytes in the crate metadata, gigabytes for the runtime.

#![feature(proc_macro_tracked_path)]

use proc_macro::{Literal, TokenStream, TokenTree, tracked};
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

    for p in &paths {
        tracked::path(p);
    }
    TokenTree::Literal(Literal::byte_string(&image)).into()
}
