//! The relocation targets a unit records, counted by kind, and the
//! names the census classes print as.

use torajs_unit_build::refs::{CLASSES, RefClass};
use torajs_unit_build::torajs_unit::{FunctionRow, RelocRow, RelocTargetRef, UnitView};
use torajs_unit_build::unit::Unit;

/// The relocations read back, by what their target names: a function
/// of the unit, a string, a data global, a runtime symbol or a program symbol.
pub(super) fn target_counts(view: &UnitView) -> [usize; 5] {
    let mut out = [0; 5];
    for f in view.rows::<FunctionRow>() {
        for r in view.rows_in::<RelocRow>(f.relocs) {
            let i = match r.target {
                RelocTargetRef::Func(_) | RelocTargetRef::BoxedEntry(_) => 0,
                RelocTargetRef::StaticStr(_) | RelocTargetRef::DynStr(_) => 1,
                RelocTargetRef::Data(_) => 2,
                RelocTargetRef::Runtime(_) => 3,
                RelocTargetRef::Program(_) => 4,
            };
            out[i] += 1;
        }
    }
    out
}

/// [`target_counts`] as the census kinds predict it; the unit defines
/// a data global for each function-value cell its code addresses.
pub(super) fn census_targets(unit: &Unit) -> [usize; 5] {
    let mut out = [0; 5];
    for (class, n) in CLASSES.iter().zip(unit.refs.counts) {
        let i = match class {
            RefClass::Call | RefClass::FnAddr => 0,
            RefClass::Str => 1,
            RefClass::DataGlobal | RefClass::FnCell => 2,
            RefClass::Vtable | RefClass::VdDecl | RefClass::LinkedUnit => 4,
            _ => 3,
        };
        out[i] += n;
    }
    out
}

pub(super) fn label(class: RefClass) -> &'static str {
    match class {
        RefClass::Call => "call",
        RefClass::FnAddr => "fn-addr",
        RefClass::Str => "string",
        RefClass::RuntimeCall => "runtime-call",
        RefClass::RuntimeStatic => "runtime-static",
        RefClass::DataGlobal => "data-global",
        RefClass::FnCell => "fncell",
        RefClass::Synthesized => "synthesized",
        RefClass::Vtable => "vtable",
        RefClass::VdDecl => "vd",
        RefClass::FrameDesc => "frame-desc",
        RefClass::BakedRegex => "baked-regex",
        RefClass::ThenTwins => "then-twins",
        RefClass::LinkedUnit => "linked-unit",
        RefClass::Overlay => "overlay",
    }
}
