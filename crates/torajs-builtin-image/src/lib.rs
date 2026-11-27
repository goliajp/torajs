//! `error_unit!("ENV_A", "ENV_B", ...)` — each string names an env var
//! the embedding crate's build script set to a runtime staticlib path,
//! in link search order, as `runtime_image!` takes them. The macro
//! builds the runtime image a program links against from those
//! archives, compiles the injected `Error` hierarchy as a unit against
//! it for the build's own target, as `tr debug unit error --out` does,
//! and expands to the unit's export data as a byte-string literal.
//!
//! The compiler is this source tree's, built for the machine that
//! compiles tr, so the unit a tr carries is the one that tr itself
//! compiles; `tr debug unit error --check` compares the two. The
//! unit's header carries the hash of the sources that define the
//! hierarchy (`torajs_core::ast::unit_marks::stub::ERROR_UNIT_SOURCES`),
//! which the embedding crate checks against its own compiler's.
//!
//! A unit is carried for arm64 Mach-O only so far; the macro refuses
//! any other target.
//!
//! Every archive is registered with `proc_macro::tracked::path`, so
//! the embedding crate rebuilds when one changes.

#![feature(proc_macro_tracked_path)]

use proc_macro::{Literal, TokenStream, TokenTree, tracked};
use torajs_codegen::isa::{Arm64, Isa as _};
use torajs_core::ast::unit_marks::ERROR_UNIT;
use torajs_core::ssa::TargetFacts;
use torajs_link::runtime_prestrip::prestripped_runtime_image;
use torajs_rtimage::macro_args::{env_path, literal_args};
use torajs_target::{Format, Isa, Target};
use torajs_unit_build::torajs_unit::UnitView;
use torajs_unit_build::unit::{UnitTarget, compile_unit};

const MAC: &str = "error_unit!";

#[proc_macro]
pub fn error_unit(input: TokenStream) -> TokenStream {
    let (triple, lits) = literal_args(input, MAC);
    assert!(
        triple.is_empty(),
        "{MAC}: a unit is carried for the build's own target only"
    );
    let paths: Vec<String> = lits.iter().map(|l| env_path(l, &triple, MAC)).collect();
    let target = Target::host().unwrap_or_else(|e| panic!("{MAC}: {e}"));
    assert!(
        target.isa() == Isa::Aarch64 && target.format() == Format::MachO,
        "{MAC}: no unit is carried for {} yet",
        target.triple()
    );
    let archives: Vec<Vec<u8>> = paths
        .iter()
        .map(|p| std::fs::read(p).unwrap_or_else(|e| panic!("{MAC}: read {p}: {e}")))
        .collect();
    let borrowed: Vec<&[u8]> = archives.iter().map(Vec::as_slice).collect();
    let image = prestripped_runtime_image(&borrowed).unwrap_or_else(|e| panic!("{MAC}: {e:?}"));
    let unit = compile(target, &image);
    for p in &paths {
        tracked::path(p);
    }
    TokenTree::Literal(Literal::byte_string(&unit)).into()
}

/// The hierarchy's unit for `target`, compiled against the runtime
/// `image` and read back once, so that what tr carries is a unit
/// `UnitView::parse` accepted.
fn compile(target: Target, image: &[u8]) -> Vec<u8> {
    let facts = TargetFacts {
        jscvt: UnitTarget::every_core_has_jscvt(target),
        ..Arm64::FACTS
    };
    // the hierarchy depends on no unit and no optional runtime library
    let at = UnitTarget {
        target,
        facts,
        image,
        overlays: &[],
        error_unit: None,
    };
    // a failure has printed its diagnostic
    let unit = compile_unit::<Arm64>(ERROR_UNIT, 0, at)
        .unwrap_or_else(|_| panic!("{MAC}: the hierarchy does not compile as a unit"));
    let bytes = torajs_unit_build::emit::emit(&unit, (image, &[]))
        .unwrap_or_else(|e| panic!("{MAC}: {e}"))
        .write();
    if let Err(e) = UnitView::parse(&bytes) {
        panic!("{MAC}: the unit does not read back: {e}");
    }
    bytes
}
