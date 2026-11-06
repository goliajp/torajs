//! `runtime_linked_image!(BASE, "ENV_A", "ENV_B", ...)` — `BASE` is the
//! image's preferred load address, each string names an env var the
//! embedding crate's build script set to a staticlib path, in link
//! search order. The macro builds the runtime image from those
//! archives (stripped as `runtime_image!` strips it, so both images
//! hold the same runtime), links it into one fixed-layout image
//! ([`torajs_link::rtlinked_format`]) and expands to a pair: the image
//! as a `&'static [u8]` whose first byte sits on a [`SEGMENT_ALIGN`]
//! boundary, and a `&'static [torajs_runload::ImportAddr]` holding, at
//! index `i`, the address of import `i` when it is a libSystem import
//! (null otherwise), each declared as an extern static so the
//! embedding binary's own link binds it and the loader needs no symbol
//! lookup. The image's templates are segment-aligned within the blob,
//! so they are segment-aligned in the embedding binary's memory and
//! file too.
//!
//! `runtime_image!("ENV_A", "ENV_B", ...)` expands to the runtime
//! image `tr build` links against: the same archives, every atom no
//! program can reach already stripped
//! ([`torajs_link::runtime_prestrip`]), as a byte-string literal.
//!
//! Both run the same pre-strip, so it runs once when one compilation
//! expands both over the same archives.
//!
//! `runtime_reachable_image!("ENV_A", "ENV_B", ...)` expands to the
//! image before that pre-strip: the members a program can pull
//! (`torajs_rtimage::image::build_reachable`), as a byte-string
//! literal. torajs-link's tests and examples feed it to the pre-strip
//! and the prelinker themselves.
//!
//! Any of them may start with `target = "<triple>"`: the env names then get
//! the `__<TRIPLE>` suffix (upper case, `-` as `_`) under which the
//! build script publishes that target's archives.
//!
//! Every archive is also registered with `proc_macro::tracked::path`,
//! so the embedding crate rebuilds when one changes; an unused
//! `include_bytes!` would also store the archive in crate metadata.

#![feature(proc_macro_tracked_path)]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::SystemTime;

use proc_macro::{Literal, TokenStream, TokenTree, tracked};
use torajs_link::elf::read::image::build_elf_image;
use torajs_link::rtlinked_build::build_rtlinked_image;
use torajs_link::rtlinked_format::{ImportKind, RtLinkedImage, SEGMENT_ALIGN};
use torajs_link::runtime_prestrip::prestripped_runtime_image;
use torajs_rtimage::macro_args::{env_path, literal_args};
use torajs_target::{Format, Target};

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

/// The runtime image of the ELF archives at `paths`: every member,
/// as the archives hold it.
fn elf_image(paths: &[String], mac: &str) -> Rc<[u8]> {
    let archives: Vec<Vec<u8>> = paths
        .iter()
        .map(|p| std::fs::read(p).unwrap_or_else(|e| panic!("{mac}: read {p}: {e}")))
        .collect();
    let borrowed: Vec<&[u8]> = archives.iter().map(Vec::as_slice).collect();
    build_elf_image(&borrowed)
        .unwrap_or_else(|e| panic!("{mac}: {e:?}"))
        .into()
}

fn parse_base(lit: &str) -> u64 {
    let digits: String = lit.chars().filter(|c| *c != '_').collect();
    let parsed = match digits.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => digits.parse(),
    };
    parsed.unwrap_or_else(|e| panic!("runtime_linked_image!: base {lit}: {e}"))
}

/// Puts every archive in the embedding crate's dep-info.
fn track(paths: &[String]) {
    for p in paths {
        tracked::path(p);
    }
}

/// The extern declarations of the image's libSystem imports and the
/// initialisers of the address table, one entry per import.
fn libsystem_imports(image: &[u8]) -> (String, String) {
    let img = RtLinkedImage::parse(image).expect("runtime_linked_image!: parse the image");
    let imports = img
        .imports()
        .expect("runtime_linked_image!: read the imports");
    let (mut externs, mut addrs) = (String::new(), String::new());
    for (i, imp) in imports.iter().enumerate() {
        if imp.kind != ImportKind::LibSystem {
            addrs.push_str("::torajs_runload::ImportAddr(::core::ptr::null()),\n");
            continue;
        }
        let c_name = imp
            .name
            .strip_prefix('_')
            .unwrap_or_else(|| panic!("runtime_linked_image!: import {} has no `_`", imp.name));
        externs.push_str(&format!(
            "#[link_name = {}] static IMPORT_{i}: u8;\n",
            Literal::string(c_name)
        ));
        addrs.push_str(&format!(
            "::torajs_runload::ImportAddr(&raw const IMPORT_{i}),\n"
        ));
    }
    (externs, addrs)
}

#[proc_macro]
pub fn runtime_linked_image(input: TokenStream) -> TokenStream {
    let (triple, lits) = literal_args(input, "runtime_linked_image!");
    let (base, envs) = lits
        .split_first()
        .expect("runtime_linked_image!: missing base address");
    let base = parse_base(base);
    let paths: Vec<String> = envs
        .iter()
        .map(|l| env_path(l, &triple, "runtime_linked_image!"))
        .collect();
    let runtime = prestripped(&paths, "runtime_linked_image!");
    let image = build_rtlinked_image(&runtime, base)
        .unwrap_or_else(|e| panic!("runtime_linked_image!: {e:?}"));

    track(&paths);
    let (externs, addrs) = libsystem_imports(&image);
    let src = format!(
        "{{\n#[repr(C, align({SEGMENT_ALIGN}))]\nstruct Aligned([u8; {}]);\n\
         static IMAGE: Aligned = Aligned(*{});\n\
         unsafe extern \"C\" {{\n{externs}}}\n\
         static IMPORTS: [::torajs_runload::ImportAddr; {}] = [{addrs}];\n\
         (&IMAGE.0, &IMPORTS)\n}}",
        image.len(),
        Literal::byte_string(&image),
        addrs.matches("ImportAddr(").count(),
    );
    src.parse()
        .expect("runtime_linked_image!: generated expression parses")
}

#[proc_macro]
pub fn runtime_image(input: TokenStream) -> TokenStream {
    let (triple, lits) = literal_args(input, "runtime_image!");
    let paths: Vec<String> = lits
        .iter()
        .map(|l| env_path(l, &triple, "runtime_image!"))
        .collect();
    let format = if triple.is_empty() {
        Target::host()
    } else {
        Target::parse(&triple)
    }
    .unwrap_or_else(|e| panic!("runtime_image!: {e}"))
    .format();
    let image: Rc<[u8]> = match format {
        Format::MachO => prestripped(&paths, "runtime_image!"),
        Format::Elf64 => elf_image(&paths, "runtime_image!"),
        // only implemented targets parse, and none of them uses these
        Format::Pe | Format::WasmComponent => {
            unreachable!("runtime_image!: no implemented target is {format:?}")
        }
    };

    track(&paths);
    TokenTree::Literal(Literal::byte_string(&image)).into()
}

#[proc_macro]
pub fn runtime_reachable_image(input: TokenStream) -> TokenStream {
    const MAC: &str = "runtime_reachable_image!";
    let (triple, lits) = literal_args(input, MAC);
    let paths: Vec<String> = lits.iter().map(|l| env_path(l, &triple, MAC)).collect();
    let archives: Vec<Vec<u8>> = paths
        .iter()
        .map(|p| std::fs::read(p).unwrap_or_else(|e| panic!("{MAC}: read {p}: {e}")))
        .collect();
    let borrowed: Vec<&[u8]> = archives.iter().map(Vec::as_slice).collect();
    let image = torajs_rtimage::image::build_reachable(&borrowed)
        .unwrap_or_else(|e| panic!("{MAC}: {e:?}"));

    track(&paths);
    TokenTree::Literal(Literal::byte_string(&image)).into()
}
