//! `tr build` — AOT pipeline. Routes the source through
//! `torajs-codegen` (aarch64 emit) + `torajs-obj` (relocs) +
//! `torajs-link` (Mach-O exec with `link_to_exec_with_archives`).
//! All user-code data sections (`strings` / `data_globals` /
//! relative `vtable_globals` / `__DATA_CONST` rebase chain) are wired into
//! the link layer; this module materializes `ssa::Module` →
//! `LinkConfig` and shells out to the staticlib-aware emit path.

use std::process::ExitCode;

use crate::cmd_build_glue::Glue;
use crate::cmd_build_link_config::build_link_config;
use torajs_codegen::isa::{self, Arm64, X86_64Win64};
use torajs_core::modules::test_patterns::TestPatterns;
use torajs_link::format::{Elf64, ElfMachine, MachO, MachOCpu, ObjectFormat, Pe};
use torajs_link::phase_timer::PhaseTimer;
use torajs_target::{CapabilitySet, Format, Isa, Target, TargetError};

use crate::cmd_build_lower::{Front, lower_to_ssa};

/// The value after the flag at `args[*i]`, with `*i` moved past both;
/// `None`, once it printed that the flag requires `what`, when there is
/// none.
fn flag_value<'a>(args: &'a [String], i: &mut usize, what: &str) -> Option<&'a str> {
    let flag = &args[*i];
    *i += 2;
    let value = args.get(*i - 1).map(String::as_str);
    if value.is_none() {
        eprintln!("error: `{flag}` requires {what}");
    }
    value
}

pub(crate) fn run(args: &[String]) -> ExitCode {
    if matches!(
        args.first().map(String::as_str),
        Some("--help") | Some("-h")
    ) {
        print_help();
        return ExitCode::SUCCESS;
    }

    let mut input: Option<&str> = None;
    let mut output: Option<&str> = None;
    let mut no_strip = false;
    let mut production = false;
    let mut target: Option<&str> = None;
    let mut cpu: Option<&str> = None;
    let mut conditions: Vec<String> = Vec::new();
    let mut deny = CapabilitySet::empty();
    let mut test_patterns = TestPatterns::default();
    let mut i = 0;
    while i < args.len() {
        match crate::test_pattern_arg::take_for_build(args, &mut i, &mut test_patterns) {
            Ok(true) => continue,
            Ok(false) => {}
            Err(code) => return code,
        }
        if crate::cmd_build_deny::take_deny(args, &mut i, &mut deny) {
            continue;
        }
        if let Some(name) = crate::conditions_arg::take_condition(args, &mut i) {
            match name {
                Ok(name) => conditions.push(name),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            }
            continue;
        }
        match args[i].as_str() {
            "--no-strip" => {
                no_strip = true;
                i += 1;
            }
            "--production" => {
                production = true;
                i += 1;
            }
            "--target" => match flag_value(args, &mut i, "a triple") {
                Some(triple) => target = Some(triple),
                None => return ExitCode::from(2),
            },
            "--target-cpu" => match flag_value(args, &mut i, "a core name") {
                Some(name) => cpu = Some(name),
                None => return ExitCode::from(2),
            },
            "-o" => match flag_value(args, &mut i, "a path") {
                Some(path) => output = Some(path),
                None => return ExitCode::from(2),
            },
            other if !other.starts_with('-') && input.is_none() => {
                input = Some(other);
                i += 1;
            }
            other => {
                eprintln!("error: unexpected argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }

    if let Err(e) = crate::cmd_build_deny::link_passes_on(deny) {
        eprintln!("error: {e}");
        return ExitCode::from(2);
    }
    let Some(input) = input else {
        eprintln!("error: missing input file");
        return ExitCode::from(2);
    };
    let Some(output) = output else {
        eprintln!("error: missing `-o <output>`");
        return ExitCode::from(2);
    };
    let target = match target.map_or_else(Target::host, Target::parse) {
        Ok(t) => t,
        Err(e @ TargetError::Unknown) => {
            eprintln!("error: `{}`: {e}", target.unwrap_or_default());
            return ExitCode::from(2);
        }
        Err(TargetError::NotYetSupported(triple)) => {
            eprintln!(
                "error: target `{triple}` is not available in this tr build (backends: {})",
                crate::runtime_image::Backends
            );
            return ExitCode::from(2);
        }
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = crate::cmd_build_deny::format_places_stubs(deny, target) {
        eprintln!("error: {e}");
        return ExitCode::from(2);
    }
    let Some(image) = crate::runtime_image::for_target(target) else {
        eprintln!(
            "error: this tr was built without the `{}` runtime",
            target.triple()
        );
        return ExitCode::from(2);
    };
    let conditions = crate::conditions_arg::with_defaults(target.profile(), &conditions);
    let front = Front {
        target: Some(target.spec()),
        conditions: &conditions,
        jsx: crate::jsx_base::jsx_base(crate::jsx_base::Command::Build { production }),
        test_patterns: &test_patterns,
    };
    let out = (output, no_strip, image, deny);
    build_for(input, out, &front, (target, cpu))
}

/// The one place the instruction set and the format turn from values
/// into types; a pair whose runtime this tr does not carry is refused.
fn build_for(
    input: &str,
    out: (&str, bool, &'static [u8], CapabilitySet),
    front: &Front,
    at: (Target, Option<&str>),
) -> ExitCode {
    let target = at.0;
    use crate::runtime_image::{
        CARRIES_AARCH64_ELF64, CARRIES_X86_64_ELF64, CARRIES_X86_64_MACHO, CARRIES_X86_64_PE,
    };
    match (target.isa(), target.format()) {
        (Isa::Aarch64, Format::MachO) => build::<MachO, Arm64>(MachO::ARM64, input, out, front, at),
        (Isa::Aarch64, Format::Elf64) if CARRIES_AARCH64_ELF64 => {
            let elf = Elf64 {
                machine: ElfMachine::Aarch64,
            };
            build::<Elf64, Arm64>(elf, input, out, front, at)
        }
        (Isa::X86_64, Format::Elf64) if CARRIES_X86_64_ELF64 => {
            let elf = Elf64 {
                machine: ElfMachine::X86_64,
            };
            build::<Elf64, isa::X86_64>(elf, input, out, front, at)
        }
        (Isa::X86_64, Format::MachO) if CARRIES_X86_64_MACHO => {
            let macho = MachO {
                cpu: MachOCpu::X86_64,
            };
            build::<MachO, isa::X86_64>(macho, input, out, front, at)
        }
        (Isa::X86_64, Format::Pe) if CARRIES_X86_64_PE => {
            build::<Pe, X86_64Win64>(Pe, input, out, front, at)
        }
        // `for_target` found no image for one of these targets in a tr
        // that carries none
        (Isa::Aarch64, Format::Elf64)
        | (Isa::X86_64, Format::Elf64 | Format::MachO | Format::Pe) => {
            eprintln!(
                "error: this tr was built without the `{}` runtime",
                target.triple()
            );
            ExitCode::from(2)
        }
        (Isa::Aarch64, Format::Pe)
        | (Isa::Aarch64 | Isa::X86_64, Format::WasmComponent)
        | (Isa::Wasm32, _) => {
            eprintln!("error: tr has no code generator for `{target}` yet");
            ExitCode::from(2)
        }
    }
}

fn print_help() {
    println!("tr build — AOT via codegen + obj + link");
    println!();
    println!(
        "USAGE: tr build <input.ts> -o <output> [--no-strip] [--target <triple>] \
         [--target-cpu <name>] [--conditions <name>]... [--production] [--deny-net]"
    );
    println!();
    println!("  --target     the triple to link for (default: the host's; supported:");
    println!("               {})", torajs_target::Implemented);
    println!("  --target-cpu the arm64 core to generate code for (default: any Apple");
    println!("               core on Darwin, the Armv8.0 baseline on Linux; supported:");
    println!("               {})", crate::target_cpu::names());
    println!("  --no-strip   keep the runtime's symbols in the artifact's symbol table");
    println!("               (default strips them; user functions always stay)");
    println!("  --conditions a package exports / imports condition to match besides");
    println!(
        "               the target profile's defaults (native: {});",
        torajs_target::Profile::Native.conditions().join(", ")
    );
    println!("               repeat for more, also as --conditions=<name>");
    println!("  --production lower JSX to the automatic runtime's production form");
    println!("               (`NODE_ENV`, when production or development, decides instead)");
    println!("  --deny-net   build without network access: fetch rejects with NotCapable");
}

/// `out`: the output path, whether to keep the runtime's symbols, the
/// runtime image and the capabilities left out.
fn build<F: ObjectFormat, I: isa::Complete + Glue>(
    format: F,
    input: &str,
    (output, no_strip, image, deny): (&str, bool, &'static [u8], CapabilitySet),
    front: &Front,
    (target, cpu): (Target, Option<&str>),
) -> ExitCode {
    let mut t = PhaseTimer::start(0);
    let facts = match crate::target_cpu::facts(I::FACTS, target, cpu) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let mut ssa_module = match lower_to_ssa(input, front, facts, None) {
        Ok(m) => m,
        Err(code) => return code,
    };
    t.tick("lower_to_ssa");
    crate::cmd_build_prune::prune_unreachable(&mut ssa_module);
    t.tick("pre_egraph_prune");

    // Phase 0 step 8b — egraph mid-end pass. Honors TORAJS_EGRAPH_OFF=1.
    let mut ssa_module = torajs_egraph::transform_module(ssa_module);
    t.tick("egraph");
    crate::cmd_build_prune::prune_after_egraph(&mut ssa_module);
    t.tick("post_egraph_prune");

    let cfg = build_link_config::<F, I>(format, &ssa_module, image, true, !no_strip, deny);
    t.tick("build_link_config");

    let bytes = match F::link_for_exit(cfg) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("link error: {e:?}");
            return ExitCode::from(1);
        }
    };
    t.tick("link_to_exec_with_archives");

    if let Err(e) = std::fs::write(output, &bytes) {
        eprintln!("write error: {e}");
        return ExitCode::from(1);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = match std::fs::metadata(output) {
            Ok(m) => m.permissions(),
            Err(e) => {
                eprintln!("stat error: {e}");
                return ExitCode::from(1);
            }
        };
        perms.set_mode(0o755);
        if let Err(e) = std::fs::set_permissions(output, perms) {
            eprintln!("chmod error: {e}");
            return ExitCode::from(1);
        }
    }

    std::mem::forget((ssa_module, bytes)); // the process exits next
    ExitCode::SUCCESS
}
