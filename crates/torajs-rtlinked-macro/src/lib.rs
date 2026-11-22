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
//! expands both over the same archives; the cache keeps every archive
//! list stripped on the thread, so expanding `runtime_overlay_image!`
//! as well strips the default archives no second time.
//!
//! `runtime_reachable_image!("ENV_A", "ENV_B", ...)` expands to the
//! image before that pre-strip: the members a program can pull
//! (`torajs_rtimage::image::build_reachable`), as a byte-string
//! literal. torajs-link's tests and examples feed it to the pre-strip
//! and the prelinker themselves.
//!
//! `runtime_overlay_image!("ENV_A", ..., "--", "ENV_OPT", ...)` takes the
//! default image's env names, the separator literal `"--"` and the
//! optional archives' (further `"--"` may split those into groups). It
//! checks the whole image (default archives followed by every optional
//! one) against the default image
//! ([`torajs_link::runtime_optional_check`]), and expands to the
//! overlay of the whole image over the default one
//! ([`torajs_rtimage::image::build_overlay`]), zero-padded to a
//! multiple of [`OVERLAY_ALIGN`], as a byte-string literal. Both images
//! are pre-stripped as `runtime_image!` strips the default one, so the
//! overlay reads back against the image `runtime_image!` embeds. It has
//! no `target = ` form: only the host carries optional archives.
//!
//! Any of the others may start with `target = "<triple>"`: the env names then get
//! the `__<TRIPLE>` suffix (upper case, `-` as `_`) under which the
//! build script publishes that target's archives.
//!
//! Every archive is also registered with `proc_macro::tracked::path`,
//! so the embedding crate rebuilds when one changes; an unused
//! `include_bytes!` would also store the archive in crate metadata.

#![feature(proc_macro_tracked_path)]

use std::cell::RefCell;
use std::fmt::Debug;
use std::rc::Rc;
use std::time::SystemTime;

use proc_macro::{Literal, TokenStream, TokenTree, tracked};
use torajs_link::coff::read::image::build_pe_image;
use torajs_link::elf::read::image::build_elf_image;
use torajs_link::format::MachOCpu;
use torajs_link::rtlinked_build::build_rtlinked_image;
use torajs_link::rtlinked_format::SEGMENT_ALIGN;
use torajs_link::runtime_optional_check::{
    default_never_imports_optional, no_new_undefined, optional_archives_last,
};
use torajs_link::runtime_prestrip::prestripped_runtime_image;
use torajs_rtimage::image::{Image, MemberCpus, build_overlay};
use torajs_rtimage::macro_args::{env_path, literal_args};
use torajs_target::{Format, Target};

/// What identifies an archive file between two reads: its path, size
/// and modification time.
type ArchiveStamp = (String, u64, SystemTime);

/// Archives and the pre-stripped image built from them.
type Prestripped = (Vec<ArchiveStamp>, Rc<[u8]>);

thread_local! {
    /// Every archive list pre-stripped on this thread and its image.
    static LAST_PRESTRIP: RefCell<Vec<Prestripped>> = const { RefCell::new(Vec::new()) };
}

/// The pre-stripped runtime image of the archives at `paths`. The
/// embedding crate expands several macros over the same archives in one
/// rustc, so a later one reuses an earlier one's image instead of
/// reading and stripping again; archives that differ in path, size or
/// modification time are stripped anew.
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
    LAST_PRESTRIP.with_borrow_mut(|seen| {
        if let Some((_, image)) = seen.iter().find(|(s, _)| *s == stamps) {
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
        seen.push((stamps, Rc::clone(&image)));
        image
    })
}

/// A runtime image builder over the archives' bytes.
type ImageBuild<E> = fn(&[&[u8]]) -> Result<Vec<u8>, E>;

/// The runtime image `build` makes of the ELF or PE archives at
/// `paths`: every member, as the archives hold it.
fn member_image<E: Debug>(paths: &[String], mac: &str, build: ImageBuild<E>) -> Rc<[u8]> {
    let archives: Vec<Vec<u8>> = paths
        .iter()
        .map(|p| std::fs::read(p).unwrap_or_else(|e| panic!("{mac}: read {p}: {e}")))
        .collect();
    let borrowed: Vec<&[u8]> = archives.iter().map(Vec::as_slice).collect();
    build(&borrowed)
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
    let src = format!(
        "{{\n#[repr(C, align({SEGMENT_ALIGN}))]\nstruct Aligned([u8; {}]);\n\
         static IMAGE: Aligned = Aligned(*{});\n&IMAGE.0\n}}",
        image.len(),
        Literal::byte_string(&image),
    );
    src.parse()
        .expect("runtime_linked_image!: generated expression parses")
}

/// Panics unless every Mach-O member of `image` is for `target`'s CPU.
/// A link takes the image's word for its members' CPU
/// ([`Image::member_cpus`]) and reads no member header for it, so the
/// image tr carries is checked here, when tr is compiled.
fn check_member_cpus(image: &[u8], target: Target) {
    let want = MachOCpu::for_isa(target.isa()).map(|c| MemberCpus::One(c.cputype()));
    let image = Image::parse(image).unwrap_or_else(|e| panic!("runtime_image!: {e:?}"));
    let got = image.member_cpus();
    assert!(
        want == Some(got),
        "runtime_image!: the {} archives' members are for {got:?}, not its cpu",
        target.triple()
    );
}

#[proc_macro]
pub fn runtime_image(input: TokenStream) -> TokenStream {
    let (triple, lits) = literal_args(input, "runtime_image!");
    let paths: Vec<String> = lits
        .iter()
        .map(|l| env_path(l, &triple, "runtime_image!"))
        .collect();
    let target = if triple.is_empty() {
        Target::host()
    } else {
        Target::parse(&triple)
    }
    .unwrap_or_else(|e| panic!("runtime_image!: {e}"));
    let format = target.format();
    let image: Rc<[u8]> = match format {
        Format::MachO => {
            let image = prestripped(&paths, "runtime_image!");
            check_member_cpus(&image, target);
            image
        }
        Format::Elf64 => member_image(&paths, "runtime_image!", build_elf_image),
        Format::Pe => member_image(&paths, "runtime_image!", build_pe_image),
        // only implemented targets parse, and none of them uses this
        Format::WasmComponent => {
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

/// The literal that ends the default list of `runtime_overlay_image!`
/// and separates its optional groups.
const OVERLAY_SEPARATOR: &str = "\"--\"";

/// The embedded overlay is zero-padded to a multiple of this, the arm64
/// page size; the padding is past every region the overlay's header
/// names, so a reader never sees it.
const OVERLAY_ALIGN: usize = 16384;

/// Panics with `what` and the offending names when a check fails.
fn require(what: &str, verdict: Result<(), Vec<String>>) {
    if let Err(names) = verdict {
        panic!("runtime_overlay_image!: {what}: {}", names.join(", "));
    }
}

#[proc_macro]
pub fn runtime_overlay_image(input: TokenStream) -> TokenStream {
    const MAC: &str = "runtime_overlay_image!";
    let (triple, lits) = literal_args(input, MAC);
    assert!(
        triple.is_empty(),
        "{MAC}: only the host has optional archives"
    );
    let mut groups = lits.split(|l| l == OVERLAY_SEPARATOR);
    let default_envs = groups.next().unwrap_or_default();
    let optional_envs: Vec<&String> = groups.flatten().collect();
    assert!(
        !optional_envs.is_empty(),
        "{MAC}: no optional archive after {OVERLAY_SEPARATOR}"
    );
    let to_path = |l: &String| env_path(l, "", MAC);
    let default_paths: Vec<String> = default_envs.iter().map(to_path).collect();
    let optional_paths: Vec<String> = optional_envs.into_iter().map(to_path).collect();
    let whole_paths: Vec<String> = default_paths
        .iter()
        .chain(&optional_paths)
        .cloned()
        .collect();

    let default = prestripped(&default_paths, MAC);
    let whole = prestripped(&whole_paths, MAC);
    let host = Target::host().unwrap_or_else(|e| panic!("{MAC}: {e}"));
    assert!(
        host.format() == Format::MachO,
        "{MAC}: only a Mach-O runtime has overlays"
    );
    check_member_cpus(&whole, host);
    require(
        "optional archives out of place",
        optional_archives_last(&default, &whole, optional_paths.len()),
    );
    require(
        "default archives import optional names",
        default_never_imports_optional(&whole, default_paths.len()),
    );
    require("names left undefined", no_new_undefined(&default, &whole));
    let mut overlay = build_overlay(&default, &whole).unwrap_or_else(|e| panic!("{MAC}: {e:?}"));
    overlay.resize(overlay.len().next_multiple_of(OVERLAY_ALIGN), 0);

    track(&whole_paths);
    TokenTree::Literal(Literal::byte_string(&overlay)).into()
}
