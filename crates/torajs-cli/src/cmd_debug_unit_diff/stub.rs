//! `tr debug unit-diff --stub <unit dir> <program.ts>`: compile the
//! program twice against the hierarchy's unit in `<unit dir>`
//! (`error.unit`), both under the opaque mode with the unit's tags:
//! once whole, the injected classes compiled from source, and once
//! linking the unit (`TORAJS_BUILTIN_UNITS=error`), the classes stubs.
//! The first splits its prologue by class as the unit does, so each
//! function the second defines, `main` and the prologue included, must
//! compile to the same code and relocations as the first's of that
//! name; and each class's init the first defines must compile as the
//! unit's function of that name, which the second calls.
//!
//! `--stub-prod` compiles the second with only the switches a build
//! linking the unit sets (`TORAJS_BUILTIN_UNITS`, `TORAJS_UNIT_DIR`),
//! the stubs taking the opaque mode on their own.
//!
//! Prints how many were compared and agree, how many functions the
//! stubs left to the unit, and each one that differs; exits 1 when one
//! differs, the second defines a function the first does not, or none
//! was compared. A program that does not link the stubs prints how it
//! came out (`TORAJS_UNIT_STUB_DIAG`) and exits 4.

use std::collections::HashMap;
use std::process::ExitCode;

use torajs_codegen::isa::{self, Arm64, Complete};
use torajs_core::ast::unit_marks::stub::{ERROR_UNIT_FILE, is_error_class_init};
use torajs_core::ssa::{FuncId, Module};
use torajs_target::{Isa, Target};
use torajs_unit_build::front::Front;
use torajs_unit_build::torajs_unit::{FunctionRow, RelocRow, UnitView};

use super::{Norm, UnitSide, dump, first_difference, program_reloc, whole_program};

/// Each function a module defines, compiled: its code and relocations
/// by its name.
type Compiled = HashMap<String, (Vec<u8>, Vec<Norm>)>;

/// The switches the whole side compiles under, and the `--stub` side
/// on top of the two that link the unit.
const MEASURED: [&str; 4] = [
    "TORAJS_UNIT_CONSERVATIVE",
    "TORAJS_VD_ALIAS",
    "TORAJS_UNIT_OPAQUE",
    "TORAJS_UNIT_TAGS",
];

pub(super) fn usage() -> ExitCode {
    eprintln!("USAGE: tr debug unit-diff <unit file> <program.ts>");
    eprintln!("       tr debug unit-diff --stub|--stub-prod <unit dir> <program.ts>");
    ExitCode::from(2)
}

pub(super) fn run(args: &[String]) -> ExitCode {
    let [flag, dir, input] = args else {
        return usage();
    };
    let prod = match flag.as_str() {
        "--stub" => false,
        "--stub-prod" => true,
        _ => return usage(),
    };
    let unit = std::path::Path::new(dir).join(ERROR_UNIT_FILE);
    let bytes = match std::fs::read(&unit) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: cannot read `{}`: {e}", unit.display());
            return ExitCode::from(2);
        }
    };
    let view = match UnitView::parse(&bytes) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: `{}` is not a unit: {e}", unit.display());
            return ExitCode::from(2);
        }
    };
    // SAFETY: single-threaded subcommand entry point, before any compile.
    unsafe {
        std::env::set_var("TORAJS_UNIT_CONSERVATIVE", "1");
        std::env::set_var("TORAJS_VD_ALIAS", "1");
        std::env::set_var("TORAJS_UNIT_OPAQUE", "1");
        std::env::set_var("TORAJS_UNIT_TAGS", &unit);
        std::env::set_var("TORAJS_UNIT_STUB_DIAG", "1");
        std::env::remove_var("TORAJS_BUILTIN_UNITS");
    }
    let Ok(target) = Target::host() else {
        eprintln!("error: this machine is not a target tr builds for");
        return ExitCode::from(2);
    };
    match target.isa() {
        Isa::Aarch64 => diff::<Arm64>(&view, dir, input, (target, prod)),
        Isa::X86_64 => diff::<isa::X86_64>(&view, dir, input, (target, prod)),
        Isa::Wasm32 => {
            eprintln!("error: tr has no code generator for `{target}` yet");
            ExitCode::from(2)
        }
    }
}

fn diff<I: Complete>(
    view: &UnitView,
    dir: &str,
    input: &str,
    (target, prod): (Target, bool),
) -> ExitCode {
    let front = Front {
        target: Some(target.spec()),
        conditions: target.profile().conditions(),
        jsx: Default::default(),
        test_patterns: &Default::default(),
        error_unit: None,
        paths_beside_executable: false,
        compiles_strings: false,
    };
    let lower = || -> Result<Module, ExitCode> {
        let facts = crate::target_cpu::facts(I::FACTS, target, None).map_err(|e| {
            eprintln!("error: {e}");
            ExitCode::from(2)
        })?;
        let m = crate::cmd_build_lower::lower_to_ssa(input, &front, facts, None)?;
        Ok(whole_program(m))
    };
    let whole = match lower() {
        Ok(m) => m,
        Err(code) => return code,
    };
    // SAFETY: as above; the first compile is done.
    unsafe {
        if prod {
            MEASURED.iter().for_each(|k| std::env::remove_var(k));
        }
        std::env::set_var("TORAJS_BUILTIN_UNITS", "error");
        std::env::set_var("TORAJS_UNIT_DIR", dir);
    }
    let stub = match lower() {
        Ok(m) => m,
        Err(code) => return code,
    };
    // a stub program calls each class's init the unit defines
    let linked = (stub.funcs.iter()).any(|f| f.is_declaration() && is_error_class_init(&f.name));
    let (Some(ours), Some(theirs)) = (compiled::<I>(&stub), compiled::<I>(&whole)) else {
        return ExitCode::from(3);
    };
    let (mut compared, mut differ, mut only) = (0usize, Vec::new(), Vec::new());
    for (name, (bytes, relocs)) in &ours {
        let Some((code, rel)) = theirs.get(name) else {
            only.push(name.clone());
            continue;
        };
        compared += 1;
        if let Some(at) = first_difference((bytes, relocs), (code, rel)) {
            dump(name, (bytes, relocs), (code, rel));
            differ.push((name.clone(), at));
        }
    }
    let declared = (stub.funcs.iter())
        .filter(|f| f.is_declaration() && theirs.contains_key(f.name.as_str()))
        .count();
    let flag = if prod { "--stub-prod" } else { "--stub" };
    println!(
        "unit-diff {flag} {input}: compared {compared}, same {}, differ {}, only stubbed {}, \
         left to the unit {declared}",
        compared - differ.len(),
        differ.len(),
        only.len(),
    );
    for (name, at) in &differ {
        println!("  {name} @{at:#x}");
    }
    for name in &only {
        println!("  only stubbed: {name}");
    }
    let mut parted = !differ.is_empty() || !only.is_empty();
    if !prod {
        let (n, inits) = against_unit(view, &theirs);
        println!(
            "  inits against the unit: compared {n}, same {}, differ {}",
            n - inits.len(),
            inits.len()
        );
        for (name, at) in &inits {
            println!("  init {name} @{at:#x}");
        }
        parted |= !inits.is_empty();
    }
    if !linked {
        println!("  not linked as stubs: the `unit-stub error:` line says how it came out");
    }
    std::mem::forget((whole, stub)); // the process exits next
    match (linked, compared == 0 || parted) {
        (false, _) => ExitCode::from(4),
        (true, true) => ExitCode::from(1),
        (true, false) => ExitCode::SUCCESS,
    }
}

/// Each class's init of the hierarchy the whole program defines
/// (`whole`) against the unit's function of that name: how
/// many were compared, and each that differs with where it parts; one
/// the unit does not hold differs at 0.
fn against_unit(view: &UnitView, whole: &Compiled) -> (usize, Vec<(String, usize)>) {
    let unit = UnitSide::of(view);
    let mut names: Vec<&String> = (whole.keys()).filter(|n| is_error_class_init(n)).collect();
    names.sort();
    let mut differ = Vec::new();
    for name in &names {
        let (bytes, relocs) = &whole[*name];
        let Some(&k) = unit.by_name.get(UnitSide::bare(&unit.key, name)) else {
            differ.push((format!("{name} (not in the unit)"), 0));
            continue;
        };
        let row = view.row::<FunctionRow>(k);
        let theirs: Vec<Norm> = (view.rows_in::<RelocRow>(row.relocs))
            .map(|r| unit.reloc(view, &r))
            .collect();
        if let Some(at) = first_difference((bytes, relocs), (row.code, &theirs)) {
            dump(name, (bytes, relocs), (row.code, &theirs));
            differ.push(((*name).clone(), at));
        }
    }
    (names.len(), differ)
}

/// Each function `m` defines, compiled. `None` when one does not compile.
fn compiled<I: Complete>(m: &Module) -> Option<Compiled> {
    let facts = I::module_facts(m);
    let mut out = HashMap::new();
    for (i, f) in m.funcs.iter().enumerate() {
        if f.is_declaration() {
            continue;
        }
        let cf = match I::compile_module_function(f, FuncId(i as u32), &facts) {
            Ok((cf, _)) => cf,
            Err(e) => {
                eprintln!("not yet supported: {} {e:?}", f.name);
                return None;
            }
        };
        let relocs = cf
            .relocs
            .iter()
            .map(|r| program_reloc(m, r, true))
            .collect();
        out.insert(f.name.to_string(), (cf.bytes, relocs));
    }
    Some(out)
}
