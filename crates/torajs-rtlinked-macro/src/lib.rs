//! `runtime_linked_image!(BASE, "ENV_A", "ENV_B", ...)` — `BASE` is the
//! image's preferred load address, each string names an env var the
//! embedding crate's build script set to a staticlib path, in link
//! search order. The macro builds the runtime image from those
//! archives (stripped as `runtime_image!` strips it, so both images
//! hold the same runtime), links it into one fixed-layout image
//! ([`torajs_link::rtlinked_format`]) and expands to a `&'static [u8]`
//! whose first byte sits on a [`SEGMENT_ALIGN`] boundary. The image's
//! templates are segment-aligned within the blob, so they are
//! segment-aligned in the embedding binary's memory and file too.
//!
//! `runtime_image!("ENV_A", "ENV_B", ...)` expands to the runtime
//! image `tr build` links against: the same archives, every atom no
//! program can reach already stripped
//! ([`torajs_link::runtime_prestrip`]), as a byte-string literal.
//!
//! Both run the same pre-strip, so it runs once when one compilation
//! expands both over the same archives.
//!
//! Either may start with `target = "<triple>"`: the env names then get
//! the `__<TRIPLE>` suffix (upper case, `-` as `_`) under which the
//! build script publishes that target's archives.
//!
//! Every archive is also named in an unused `include_bytes!`, so the
//! embedding crate rebuilds when one changes.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::SystemTime;

use proc_macro::{Delimiter, Literal, TokenStream, TokenTree};
use torajs_link::rtlinked_build::build_rtlinked_image;
use torajs_link::rtlinked_format::SEGMENT_ALIGN;
use torajs_link::runtime_prestrip::prestripped_runtime_image;

/// What identifies an archive file between two reads: its path, size
/// and modification time.
type ArchiveStamp = (String, u64, SystemTime);

/// Archives and the pre-stripped image built from them.
type Prestripped = (Vec<ArchiveStamp>, Rc<[u8]>);

thread_local! {
    /// The archives last pre-stripped on this thread and their image.
    static LAST_PRESTRIP: RefCell<Option<Prestripped>> = const { RefCell::new(None) };
}

/// The pre-stripped runtime image of the archives at `paths`. The
/// embedding crate expands both macros over the same archives, one
/// after the other in one rustc, so the second reuses the first's image
/// instead of reading and stripping again; archives that differ in
/// path, size or modification time are stripped anew.
fn prestripped(paths: &[String], mac: &str) -> Rc<[u8]> {
    let stamps: Vec<ArchiveStamp> = paths
        .iter()
        .map(|p| {
            let meta = std::fs::metadata(p).unwrap_or_else(|e| panic!("{mac}: stat {p}: {e}"));
            let mtime = meta
                .modified()
                .unwrap_or_else(|e| panic!("{mac}: mtime {p}: {e}"));
            (p.clone(), meta.len(), mtime)
        })
        .collect();
    LAST_PRESTRIP.with_borrow_mut(|last| {
        if let Some((seen, image)) = last
            && *seen == stamps
        {
            return Rc::clone(image);
        }
        let archives: Vec<Vec<u8>> = paths
            .iter()
            .map(|p| std::fs::read(p).unwrap_or_else(|e| panic!("{mac}: read {p}: {e}")))
            .collect();
        let borrowed: Vec<&[u8]> = archives.iter().map(Vec::as_slice).collect();
        let image: Rc<[u8]> = prestripped_runtime_image(&borrowed)
            .unwrap_or_else(|e| panic!("{mac}: {e:?}"))
            .into();
        *last = Some((stamps, Rc::clone(&image)));
        image
    })
}

fn parse_base(lit: &str) -> u64 {
    let digits: String = lit.chars().filter(|c| *c != '_').collect();
    let parsed = match digits.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => digits.parse(),
    };
    parsed.unwrap_or_else(|e| panic!("runtime_linked_image!: base {lit}: {e}"))
}

/// The env var `lit` names, read with `suffix` appended to the name.
fn env_path(lit: &str, suffix: &str) -> String {
    let var = lit
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or_else(|| panic!("expected a string literal, got {lit}"));
    let var = format!("{var}{suffix}");
    std::env::var(&var).unwrap_or_else(|e| panic!("env var {var}: {e}"))
}

/// The macro's literals in order, and the env-name suffix an optional
/// leading `target = "<triple>"` selects (`__<TRIPLE>`, upper case,
/// `-` as `_`; empty for the build's own target).
fn literal_args(input: TokenStream, mac: &str) -> (String, Vec<String>) {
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
                let lit = lit.to_string();
                let triple = lit
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .unwrap_or_else(|| panic!("{mac}: target {lit}: expected a string literal"));
                suffix = format!("__{}", triple.to_uppercase().replace('-', "_"));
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
    (suffix, lits)
}

#[proc_macro]
pub fn runtime_linked_image(input: TokenStream) -> TokenStream {
    let (suffix, lits) = literal_args(input, "runtime_linked_image!");
    let (base, envs) = lits
        .split_first()
        .expect("runtime_linked_image!: missing base address");
    let base = parse_base(base);
    let paths: Vec<String> = envs.iter().map(|l| env_path(l, &suffix)).collect();
    let runtime = prestripped(&paths, "runtime_linked_image!");
    let image = build_rtlinked_image(&runtime, base)
        .unwrap_or_else(|e| panic!("runtime_linked_image!: {e:?}"));

    let mut src = String::from("{\n");
    for p in &paths {
        src.push_str(&format!("const _: &[u8] = include_bytes!({p:?});\n"));
    }
    src.push_str(&format!(
        "#[repr(C, align({SEGMENT_ALIGN}))]\nstruct Aligned([u8; {}]);\n\
         static IMAGE: Aligned = Aligned(*{});\n&IMAGE.0\n}}",
        image.len(),
        Literal::byte_string(&image),
    ));
    src.parse()
        .expect("runtime_linked_image!: generated expression parses")
}

#[proc_macro]
pub fn runtime_image(input: TokenStream) -> TokenStream {
    let (suffix, lits) = literal_args(input, "runtime_image!");
    let paths: Vec<String> = lits.iter().map(|l| env_path(l, &suffix)).collect();
    let image = prestripped(&paths, "runtime_image!");

    let mut src = String::from("{\n");
    for p in &paths {
        src.push_str(&format!("const _: &[u8] = include_bytes!({p:?});\n"));
    }
    src.push_str(&format!("{}\n}}", Literal::byte_string(&image)));
    src.parse()
        .expect("runtime_image!: generated expression parses")
}
