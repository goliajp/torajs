//! `tr debug unit <module> [--tag-base <n>] [--out <file>] [--list] [--check]` —
//! compile the built-in module `<module>` (`error`: the injected `Error`
//! hierarchy; `streams`: the injected stream classes, against the
//! `error` unit this tr carries) on its own as a unit for this machine
//! and print how many functions it compiled to and what their
//! relocations name, by kind. Its class tags start after `--tag-base`,
//! by default after those of the units it depends on.
//! With `--out`, write the unit's export data to `<file>`, read it back,
//! check its counts against the compile and print what it records.
//! With `--list`, print each function and each named class's tag and
//! the name it prints as, then the runtime names it takes from an
//! overlay, the units it depends on, the class inits a program linking
//! it calls, and its relocation targets by prefix.
//! With `--check`, compare the unit a build links (`check`) with it.

use std::process::ExitCode;

use torajs_codegen::isa::{self, Arm64, Complete};
use torajs_target::{Isa, Target};
use torajs_unit_build::refs::{CLASSES, RefClass};
use torajs_unit_build::torajs_unit::{FunctionRow, RelocRow, RelocTargetRef, Section, UnitView};
use torajs_unit_build::unit::{Unit, UnitTarget, compile_unit};

mod check;
mod deps;

pub(crate) fn run(args: &[String]) -> ExitCode {
    let mut name: Option<&str> = None;
    let mut tag_base: Option<u32> = None;
    let mut out: Option<&str> = None;
    let (mut list, mut check) = (false, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => match args.get(i + 1) {
                Some(f) => {
                    out = Some(f);
                    i += 2;
                }
                None => {
                    eprintln!("error: `--out` requires a file");
                    return ExitCode::from(2);
                }
            },
            "--tag-base" => match args.get(i + 1).and_then(|v| v.parse().ok()) {
                Some(n) => {
                    tag_base = Some(n);
                    i += 2;
                }
                None => {
                    eprintln!("error: `--tag-base` requires a count");
                    return ExitCode::from(2);
                }
            },
            "--list" | "--check" => {
                list |= args[i] == "--list";
                check |= args[i] == "--check";
                i += 1;
            }
            other if !other.starts_with('-') && name.is_none() => {
                name = Some(other);
                i += 1;
            }
            other => {
                eprintln!("error: unexpected argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }
    let Some(name) = name else {
        eprintln!(
            "USAGE: tr debug unit <module> [--tag-base <n>] [--out <file>] [--list] [--check]"
        );
        return ExitCode::from(2);
    };
    for_host(name, (tag_base, out, list, check))
}

/// [`report`] for this machine; the class tags start after `tag_base`,
/// by default after those of the units `name` depends on.
fn for_host(
    name: &str,
    (tag_base, out, list, check): (Option<u32>, Option<&str>, bool, bool),
) -> ExitCode {
    let Ok(target) = Target::host() else {
        eprintln!("error: this machine is not a target tr builds for");
        return ExitCode::from(2);
    };
    let tag_base = match tag_base.map_or_else(|| deps::default_tag_base(name, target), Ok) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    match target.isa() {
        Isa::Aarch64 => report::<Arm64>(name, (tag_base, out, list, check), target),
        Isa::X86_64 => report::<isa::X86_64>(name, (tag_base, out, list, check), target),
        Isa::Wasm32 => {
            eprintln!("error: tr has no code generator for `{target}` yet");
            ExitCode::from(2)
        }
    }
}

fn report<I: Complete>(
    name: &str,
    (tag_base, out, list, check): (u32, Option<&str>, bool, bool),
    target: Target,
) -> ExitCode {
    let Some(image) = crate::runtime_image::for_target(target) else {
        eprintln!(
            "error: this tr was built without the `{}` runtime",
            target.triple()
        );
        return ExitCode::from(2);
    };
    let facts = match crate::target_cpu::facts(I::FACTS, target, None) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let overlays = crate::runtime_image::overlays_for(target);
    let at = UnitTarget {
        target,
        facts,
        image,
        overlays,
        error_unit: crate::builtin_units::error_for(target),
    };
    let unit = match compile_unit::<I>(name, tag_base, at) {
        Ok(u) => u,
        Err(code) => return code,
    };
    println!("unit {name}: {} functions", unit.funcs.len());
    let named = (unit.module.class_layouts.iter()).filter(|c| c.is_named);
    println!("  named classes {}", named.count());
    println!("  entries {}", unit.module.unit_entries.len());
    for (class, n) in CLASSES.iter().zip(unit.refs.counts) {
        println!("  {:<15} {n}", label(*class));
    }
    print_unclassified(&unit);
    if list {
        print_list(&unit);
    }
    let code = match out {
        Some(path) => write_out(&unit, (image, overlays), path),
        None if check => check::against_linked(&unit, (image, overlays)),
        None => ExitCode::SUCCESS,
    };
    std::mem::forget(unit); // the process exits next
    code
}

/// How many relocations of `unit` no kind covers, and each name they
/// target, once.
fn print_unclassified(unit: &Unit) {
    println!("  {:<15} {}", "unclassified", unit.refs.unclassified.len());
    let mut names = unit.refs.unclassified.clone();
    names.sort();
    names.dedup();
    for n in &names {
        println!("    {n}");
    }
}

/// Each function of `unit` (bytes, relocations, `entry` when a program
/// calls it), then each named class with its tag.
fn print_list(unit: &Unit) {
    let m = &unit.module;
    let entries: Vec<_> = m.unit_entries.iter().map(|f| m.func_name(*f)).collect();
    for (id, cf) in &unit.funcs {
        let name = m.func_name(*id);
        let entry = if entries.contains(&name) {
            " entry"
        } else {
            ""
        };
        let (bytes, relocs) = (cf.bytes.len(), cf.relocs.len());
        println!("  fn {name} {bytes} B {relocs} relocs{entry}");
    }
    for (i, c) in m.class_layouts.iter().enumerate() {
        if c.is_named {
            let name = c.class_name.as_str();
            let shown = c
                .shown
                .map_or(name, |(at, n)| &name[at as usize..(at + n) as usize]);
            println!("  class {name} tag {} shown {shown}", i + 1);
        }
    }
    deps::print_deps(unit);
    deps::print_reloc_groups(unit);
}

/// Write `unit`'s export data to `path`, read the file back and check
/// it holds every function the unit compiled and every relocation the
/// census sorted, the census kinds matching the targets read back.
fn write_out(unit: &Unit, image: (&[u8], &[&[u8]]), path: &str) -> ExitCode {
    let data = match torajs_unit_build::emit::emit(unit, image) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    if let Err(e) = std::fs::write(path, data.write()) {
        eprintln!("error: cannot write `{path}`: {e}");
        return ExitCode::from(1);
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("error: cannot read `{path}` back: {e}");
            return ExitCode::from(1);
        }
    };
    let view = match UnitView::parse(&bytes) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: `{path}` does not read back: {e}");
            return ExitCode::from(1);
        }
    };
    let (funcs, relocs) = (view.count(Section::Functions), view.count(Section::Relocs));
    let census_relocs: usize = unit.refs.counts.iter().sum();
    let by_target = target_counts(&view);
    let by_census = census_targets(unit);
    println!("wrote {path}: {} bytes", bytes.len());
    println!("  read back: functions {funcs}, relocations {relocs}");
    println!(
        "  compiled:  functions {}, relocations {census_relocs}",
        unit.funcs.len()
    );
    println!("  targets read back (own function, string, data, runtime, program): {by_target:?}");
    println!("  targets by census kind:                               {by_census:?}");
    let agree = funcs == unit.funcs.len()
        && relocs == census_relocs
        && by_target == by_census
        && view.to_unit() == data;
    if !agree || !unit.refs.unclassified.is_empty() {
        eprintln!("error: `{path}` does not account for the compiled unit");
        return ExitCode::from(1);
    }
    println!("  counts agree");
    deps::print_read_back(&view);
    ExitCode::SUCCESS
}

/// The relocations read back, by what their target names: a function
/// of the unit, a string, a data global, a runtime symbol or a program symbol.
fn target_counts(view: &UnitView) -> [usize; 5] {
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
fn census_targets(unit: &Unit) -> [usize; 5] {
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

fn label(class: RefClass) -> &'static str {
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
