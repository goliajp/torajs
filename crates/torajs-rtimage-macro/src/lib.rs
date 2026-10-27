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

use proc_macro::{Delimiter, Literal, TokenStream, TokenTree};

fn unquote(lit: &str) -> &str {
    lit.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or_else(|| panic!("runtime_image!: expected a string literal, got {lit}"))
}

#[proc_macro]
pub fn runtime_image(input: TokenStream) -> TokenStream {
    // a literal forwarded through a `macro_rules!` fragment arrives
    // wrapped in an invisible group
    let mut flat = input
        .into_iter()
        .flat_map(|tt| match tt {
            TokenTree::Group(g) if g.delimiter() == Delimiter::None => {
                g.stream().into_iter().collect()
            }
            other => vec![other],
        })
        .peekable();
    let mut suffix = String::new();
    if matches!(flat.peek(), Some(TokenTree::Ident(i)) if i.to_string() == "target") {
        flat.next();
        match (flat.next(), flat.next()) {
            (Some(TokenTree::Punct(eq)), Some(TokenTree::Literal(lit))) if eq.as_char() == '=' => {
                let triple = lit.to_string();
                suffix = format!("__{}", unquote(&triple).to_uppercase().replace('-', "_"));
            }
            _ => panic!("runtime_image!: expected `target = \"<triple>\"`"),
        }
    }
    let mut paths: Vec<String> = Vec::new();
    for tt in flat {
        match tt {
            TokenTree::Literal(lit) => {
                let s = lit.to_string();
                let var = format!("{}{suffix}", unquote(&s));
                let path = std::env::var(&var)
                    .unwrap_or_else(|e| panic!("runtime_image!: env var {var}: {e}"));
                paths.push(path);
            }
            TokenTree::Punct(p) if p.as_char() == ',' => {}
            other => panic!("runtime_image!: unexpected token {other}"),
        }
    }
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
