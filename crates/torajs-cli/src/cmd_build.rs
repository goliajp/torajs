//! `tr build` — AOT pipeline. Routes the source through
//! `torajs-codegen` (aarch64 emit) + `torajs-obj` (relocs) +
//! `torajs-link` (Mach-O exec with `link_to_exec_with_archives`).
//! All user-code data sections (`strings` / `data_globals` /
//! relative `vtable_globals` / `__DATA_CONST` rebase chain) are wired into
//! the link layer; this module materializes `ssa::Module` →
//! `LinkConfig` and shells out to the staticlib-aware emit path.

use std::process::ExitCode;

use crate::cmd_build_world::World;
use torajs_codegen::isa::{self, Arm64, X86_64Win64};
use torajs_core::modules::test_patterns::TestPatterns;
use torajs_link::format::{Elf64, ElfMachine, MachO, MachOCpu, ObjectFormat, Pe};
use torajs_link::phase_timer::PhaseTimer;
use torajs_target::{CapabilitySet, Format, Isa, Os, Target, TargetError};
use torajs_unit_build::back::glue::Glue;
use torajs_unit_build::back::link_config::link_config;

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
        crate::cmd_build_help::print_help();
        return ExitCode::SUCCESS;
    }

    let mut input: Option<&str> = None;
    let mut output: Option<&str> = None;
    let mut no_strip = false;
    let mut source_paths = false;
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
            // not in the help: `tr test` and `tr bench` run the build
            // beside its sources
            "--source-paths" => {
                source_paths = true;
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
        error_unit: crate::builtin_units::error_for(target),
        paths_beside_executable: paths_beside_executable(source_paths, target.os()),
        compiles_strings: false,
    };
    let out = (output, no_strip, image, deny);
    build_for(input, out, &front, (target, cpu))
}

/// Whether a build's `import.meta` paths sit beside the executable:
/// not when the build is asked for its source files' paths, and only
/// for a host whose executable's canonical path the runtime reads (a
/// Windows or WebAssembly host answers none).
fn paths_beside_executable(source_paths: bool, os: Os) -> bool {
    !source_paths && matches!(os, Os::Darwin | Os::Linux)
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

/// `out`: the output path, whether to keep the runtime's symbols, the
/// runtime image and the capabilities left out.
fn build<F: ObjectFormat, I: isa::Complete + Glue>(
    format: F,
    input: &str,
    (output, no_strip, image, deny): (&str, bool, &'static [u8], CapabilitySet),
    front: &Front,
    (target, cpu): (Target, Option<&str>),
) -> ExitCode
where
    F::LinkError: crate::link_error::UnresolvedNames,
{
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
    torajs_unit_build::back::prune::prune_unreachable(&mut ssa_module);
    t.tick("pre_egraph_prune");

    // Phase 0 step 8b — egraph mid-end pass. Honors TORAJS_EGRAPH_OFF=1.
    let mut ssa_module = torajs_egraph::transform_module(ssa_module);
    t.tick("egraph");
    torajs_unit_build::back::prune::prune_after_egraph(&mut ssa_module);
    t.tick("post_egraph_prune");

    let world = World::Archives {
        image,
        dead_strip: true,
        deny,
    };
    let cfg = link_config::<F, I, _>(format, &ssa_module, &world, !no_strip);
    t.tick("build_link_config");

    let overlays = crate::runtime_image::overlays_for(target);
    let bytes = match F::link_for_exit_over(cfg, overlays) {
        Ok(b) => b,
        Err(e) => {
            return crate::link_error::report(target.triple(), F::SYMBOL_PREFIX, overlays, &e);
        }
    };
    t.tick("link_to_exec_with_archives");

    if let Err(e) = crate::util::write_executable(std::path::Path::new(output), &bytes) {
        eprintln!("write error: {e}");
        return ExitCode::from(1);
    }

    std::mem::forget((ssa_module, bytes)); // the process exits next
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_unix_executable_places_its_paths_beside_itself() {
        assert!(paths_beside_executable(false, Os::Darwin));
        assert!(paths_beside_executable(false, Os::Linux));
        assert!(!paths_beside_executable(true, Os::Darwin));
        assert!(!paths_beside_executable(true, Os::Linux));
        assert!(!paths_beside_executable(false, Os::Windows));
        assert!(!paths_beside_executable(false, Os::Wasi));
        assert!(!paths_beside_executable(false, Os::None));
    }
}
