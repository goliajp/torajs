//! `tr debug unit <module> [--tag-base <n>]` — compile the built-in
//! module `<module>` on its own as a unit for this machine and print
//! how many functions it compiled to and what their relocations name,
//! by kind.

use std::process::ExitCode;

use torajs_codegen::isa::{self, Arm64, Complete};
use torajs_target::{Isa, Target};
use torajs_unit_build::refs::{CLASSES, RefClass};
use torajs_unit_build::unit::{UnitTarget, compile_unit};

pub(crate) fn run(args: &[String]) -> ExitCode {
    let mut name: Option<&str> = None;
    let mut tag_base = 0u32;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--tag-base" => match args.get(i + 1).and_then(|v| v.parse().ok()) {
                Some(n) => {
                    tag_base = n;
                    i += 2;
                }
                None => {
                    eprintln!("error: `--tag-base` requires a count");
                    return ExitCode::from(2);
                }
            },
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
        eprintln!("USAGE: tr debug unit <module> [--tag-base <n>]");
        return ExitCode::from(2);
    };
    let Ok(target) = Target::host() else {
        eprintln!("error: this machine is not a target tr builds for");
        return ExitCode::from(2);
    };
    match target.isa() {
        Isa::Aarch64 => report::<Arm64>(name, tag_base, target),
        Isa::X86_64 => report::<isa::X86_64>(name, tag_base, target),
        Isa::Wasm32 => {
            eprintln!("error: tr has no code generator for `{target}` yet");
            ExitCode::from(2)
        }
    }
}

fn report<I: Complete>(name: &str, tag_base: u32, target: Target) -> ExitCode {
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
    let at = UnitTarget {
        target,
        facts,
        image,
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
    println!("  {:<15} {}", "unclassified", unit.refs.unclassified.len());
    let mut names = unit.refs.unclassified.clone();
    names.sort();
    names.dedup();
    for n in &names {
        println!("    {n}");
    }
    std::mem::forget(unit); // the process exits next
    ExitCode::SUCCESS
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
    }
}
