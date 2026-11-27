//! `tr debug unit error --check`: compare the `Error` hierarchy's unit
//! a build for this machine links under `TORAJS_BUILTIN_UNITS=error`
//! (the `error.unit` in `TORAJS_UNIT_DIR` when that is set, else the
//! unit this tr carries) with the unit this tr compiles now, byte for
//! byte.
//!
//! Prints where the linked unit comes from, its size and the hash of
//! the hierarchy's sources its header names, then this compiler's
//! hash; exits 1 naming each function whose code or relocations
//! differ (or that the two do not both hold) when the bytes differ,
//! 2 when there is no unit to compare.

use std::process::ExitCode;

use torajs_core::ast::unit_marks::stub::{ERROR_UNIT_FILE, ERROR_UNIT_SOURCES};
use torajs_core::ast::unit_marks::{ERROR_UNIT, UnitSource};
use torajs_unit_build::torajs_unit::{FunctionRow, RelocRow, UnitView, header_source_hash};
use torajs_unit_build::unit::Unit;

pub(super) fn against_linked(unit: &Unit, image: (&[u8], &[&[u8]])) -> ExitCode {
    if unit.spec.source != UnitSource::ErrorHierarchy {
        eprintln!("error: `--check` compares the `{ERROR_UNIT}` unit only");
        return ExitCode::from(2);
    }
    let fresh = match torajs_unit_build::emit::emit(unit, image) {
        Ok(d) => d.write(),
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    let (linked, from) = match linked(unit) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let named = header_source_hash(&linked).map_or("none".to_string(), |h| hex(&h));
    println!("linked {ERROR_UNIT} unit: {from}, {} bytes", linked.len());
    println!("  sources {named}");
    println!("  this tr {}", hex(&ERROR_UNIT_SOURCES));
    if linked == fresh {
        println!("  agrees with the unit this tr compiles");
        return ExitCode::SUCCESS;
    }
    let n = fresh.len();
    eprintln!("error: the linked unit is not the unit this tr compiles ({n} bytes)");
    for name in differing(&linked, &fresh) {
        eprintln!("  differs: {name}");
    }
    ExitCode::from(1)
}

/// The unit a build links, and where it comes from.
fn linked(unit: &Unit) -> Result<(Vec<u8>, String), String> {
    match std::env::var("TORAJS_UNIT_DIR") {
        Ok(dir) if !dir.is_empty() => {
            let path = std::path::Path::new(&dir).join(ERROR_UNIT_FILE);
            let bytes = std::fs::read(&path).map_err(|e| format!("`{}`: {e}", path.display()))?;
            Ok((bytes, format!("`{}`", path.display())))
        }
        _ => match crate::builtin_units::error_for(unit.target) {
            Some(bytes) => Ok((bytes.to_vec(), "carried by this tr".to_string())),
            None => Err("this tr carries no `error` unit for this machine".to_string()),
        },
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What differs between the units `linked` and `fresh`: each function
/// whose code or relocations differ, or that only one holds; when none
/// does, or one of them does not read as a unit, that much.
fn differing(linked: &[u8], fresh: &[u8]) -> Vec<String> {
    let (a, b) = match (UnitView::parse(linked), UnitView::parse(fresh)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) => return vec![format!("the linked unit does not read: {e}")],
        (_, Err(e)) => return vec![format!("the compiled unit does not read: {e}")],
    };
    let relocs = |v: &UnitView, f: &FunctionRow| -> Vec<String> {
        (v.rows_in::<RelocRow>(f.relocs))
            .map(|r| format!("{} {:?} {:?}", r.offset, r.kind, r.target))
            .collect()
    };
    let mut out = Vec::new();
    for f in a.rows::<FunctionRow>() {
        match b.rows::<FunctionRow>().find(|g| g.symbol == f.symbol) {
            Some(g) if g.code == f.code && relocs(&b, &g) == relocs(&a, &f) => {}
            Some(_) => out.push(format!("function {}", f.symbol)),
            None => out.push(format!("function {} (linked only)", f.symbol)),
        }
    }
    for g in b.rows::<FunctionRow>() {
        if !a.rows::<FunctionRow>().any(|f| f.symbol == g.symbol) {
            out.push(format!("function {} (compiled only)", g.symbol));
        }
    }
    if out.is_empty() {
        out.push("outside the functions' code and relocations".to_string());
    }
    out
}
