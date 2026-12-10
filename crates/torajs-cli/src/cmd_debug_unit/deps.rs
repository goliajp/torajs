//! What `--list` prints of a unit compiled against another: the units
//! it depends on and the classes of theirs it uses, the inits a program
//! linking it calls in order, the runtime names it takes from an
//! overlay, and every relocation target grouped by its prefix; and what
//! `--out` reads back of the units and the overlay names it records.

use std::collections::BTreeMap;

use torajs_codegen::reloc::{AsmCallTarget as CallTarget, AsmRelocKind as RelocKind};
use torajs_core::ast::unit_marks::ERROR_UNIT;
use torajs_core::ast::unit_marks::stub::init_name;
use torajs_core::ast::unit_marks::tags::UnitTags;
use torajs_target::Target;
use torajs_unit_build::emit_names::{OVERLAY_NAMES, SINGLE_INSTANCE};
use torajs_unit_build::torajs_unit::{DepRow, ScanFactRow, UnitView};
use torajs_unit_build::unit::Unit;

/// The class tags the units `name` depends on hold, which its own
/// start after: the count the carried `error` unit fixes, or 0 for a
/// unit that depends on none. `Err` when it depends on a unit this tr
/// does not carry for `target`.
pub(super) fn default_tag_base(name: &str, target: Target) -> Result<u32, String> {
    let spec = torajs_core::ast::unit_marks::UnitSpec::named(name, 0);
    if !spec.deps.contains(&ERROR_UNIT) {
        return Ok(0);
    }
    let bytes = crate::builtin_units::error_for(target).ok_or_else(|| {
        format!("the `{name}` unit depends on the `{ERROR_UNIT}` unit, which this tr does not carry for `{target}`")
    })?;
    let tags = UnitTags::accepted(bytes).map_err(|e| format!("the carried unit: {e}"))?;
    Ok(tags.last)
}

/// The runtime names `unit` takes from an overlay, the exported
/// generic classes a program reaches through one instance, the units it
/// depends on, the classes of theirs it was compiled against with the
/// init of each, and its own class inits in the order its source
/// declares them.
pub(super) fn print_deps(unit: &Unit) {
    for n in &unit.refs.overlay_names {
        println!("  overlay-name {n}");
    }
    for c in torajs_unit_build::lint::single_instance(&unit.surface) {
        println!("  single-instance {c}");
    }
    let deps = unit.spec.deps;
    if deps.is_empty() {
        return;
    }
    println!("  deps {}", deps.join(","));
    let m = &unit.module;
    let mut stubs: Vec<&str> = (m.unit_code.iter())
        .filter_map(|f| m.func_name(*f).strip_prefix("__new_"))
        .filter(|c| !c.contains('$'))
        .collect();
    stubs.dedup();
    for c in &stubs {
        println!("  dep-class {ERROR_UNIT} {c} init {}", init_name(c));
    }
    for (n, _) in &unit.surface.names {
        if unit.spec.is_class_init(n) {
            println!("  class-init {n}");
        }
    }
}

/// The units the unit file `view` depends on, the overlay names it
/// records and its single-instance generic classes, as read back.
pub(super) fn print_read_back(view: &UnitView) {
    let deps: Vec<&str> = view.rows::<DepRow>().map(|d| d.name).collect();
    println!("  read back: deps [{}]", deps.join(","));
    let names = (view.rows::<ScanFactRow>()).find(|f| f.name == OVERLAY_NAMES);
    let names = names.map_or(String::new(), |f| {
        String::from_utf8_lossy(f.data).replace('\n', ",")
    });
    println!("  read back: {OVERLAY_NAMES} [{names}]");
    let single = (view.rows::<ScanFactRow>()).find(|f| f.name == SINGLE_INSTANCE);
    let single = single.map_or(String::new(), |f| {
        String::from_utf8_lossy(f.data).replace('\n', ",")
    });
    println!("  read back: {SINGLE_INSTANCE} [{single}]");
}

/// Every relocation target of `unit` by its prefix ([`prefix`]).
pub(super) fn print_reloc_groups(unit: &Unit) {
    let m = &unit.module;
    let mut groups: BTreeMap<String, usize> = BTreeMap::new();
    let mut exact: BTreeMap<&str, usize> = BTreeMap::new();
    for r in unit.funcs.iter().flat_map(|(_, cf)| &cf.relocs) {
        let target = match &r.kind {
            RelocKind::CallSite { target } => match target {
                CallTarget::Func(f) => m.func_name(*f).to_string(),
                CallTarget::Extern(n) => n.legacy_name().into_owned(),
            },
            RelocKind::Page21 { target_sym }
            | RelocKind::PageOff12 { target_sym }
            | RelocKind::Pc32 { target_sym }
            | RelocKind::AbsPtr64 { target_sym } => {
                torajs_unit_build::emit_names::printed_name(m, target_sym)
            }
        };
        for watched in WATCHED {
            if target == *watched {
                *exact.entry(*watched).or_default() += 1;
            }
        }
        *groups.entry(prefix(&target)).or_default() += 1;
    }
    for (p, n) in &groups {
        println!("  reloc-group {p} {n}");
    }
    for w in WATCHED {
        println!("  reloc-target {w} {}", exact.get(w).copied().unwrap_or(0));
    }
}

/// The relocation targets counted one by one: the call that reads a
/// program's replacement of a `Promise` static.
const WATCHED: &[&str] = &["__torajs_promise_ctor_patched"];

/// The group the relocation target `name` counts under; a runtime
/// name keeps its second word (`__torajs_any_`), which tells the
/// kernels apart.
fn prefix(name: &str) -> String {
    if let Some(rest) = name.strip_prefix("__tmr.") {
        let key = rest.split('.').next().unwrap_or_default();
        return format!("__tmr.{key}");
    }
    if let Some(rest) = name.strip_prefix("__torajs_") {
        let word = rest.split('_').next().unwrap_or_default();
        return format!("__torajs_{word}_");
    }
    let body = name.trim_start_matches('_');
    let lead = name.len() - body.len();
    match body.find('_') {
        Some(i) => name[..lead + i + 1].to_string(),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::prefix;

    #[test]
    fn targets_group_by_unit_key_or_leading_word() {
        assert_eq!(
            prefix("__tmr.error.76d2739757769147.init.Error"),
            "__tmr.error"
        );
        assert_eq!(prefix("__torajs_rc_inc"), "__torajs_rc_");
        assert_eq!(prefix("__torajs_any_call_method"), "__torajs_any_");
        assert_eq!(prefix("__new_TypeError"), "__new_");
        assert_eq!(prefix("memcpy"), "memcpy");
        assert_eq!(prefix("_abort"), "_abort");
    }
}
