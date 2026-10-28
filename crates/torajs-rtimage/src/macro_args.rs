//! The argument list the runtime-image proc macros share: an optional
//! leading `target = "<triple>"`, then string literals that name
//! build-script env vars. Only the proc-macro crates turn on the
//! `macro-args` feature that compiles this module.

extern crate proc_macro;

use proc_macro::{Delimiter, TokenStream, TokenTree};

/// The macro's literals in order, as written, and the triple an
/// optional leading `target = "<triple>"` names (empty for the build's
/// own target). `mac` names the macro in panic messages.
pub fn literal_args(input: TokenStream, mac: &str) -> (String, Vec<String>) {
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
    let mut triple = String::new();
    if matches!(flat.peek(), Some(TokenTree::Ident(i)) if i.to_string() == "target") {
        flat.next();
        match (flat.next(), flat.next()) {
            (Some(TokenTree::Punct(eq)), Some(TokenTree::Literal(lit))) if eq.as_char() == '=' => {
                triple = unquote(&lit.to_string(), mac);
            }
            _ => panic!("{mac}: expected `target = \"<triple>\"`"),
        }
    }
    let mut lits = Vec::new();
    for tt in flat {
        match tt {
            TokenTree::Literal(lit) => lits.push(lit.to_string()),
            TokenTree::Punct(p) if p.as_char() == ',' => {}
            other => panic!("{mac}: unexpected token {other}"),
        }
    }
    (triple, lits)
}

/// The value of the env var the string literal `lit` names; for an
/// extra target the name carries the build script's `__<TRIPLE>`
/// suffix (upper case, `-` as `_`).
pub fn env_path(lit: &str, triple: &str, mac: &str) -> String {
    let suffix = if triple.is_empty() {
        String::new()
    } else {
        format!("__{}", triple.to_uppercase().replace('-', "_"))
    };
    let var = format!("{}{suffix}", unquote(lit, mac));
    std::env::var(&var).unwrap_or_else(|e| panic!("{mac}: env var {var}: {e}"))
}

fn unquote(lit: &str, mac: &str) -> String {
    lit.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or_else(|| panic!("{mac}: expected a string literal, got {lit}"))
        .to_string()
}
