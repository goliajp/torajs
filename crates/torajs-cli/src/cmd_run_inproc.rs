//! `tr run` on an arm64 macOS host: the program is linked against
//! the prelinked runtime image tr embeds (rtlinked.rs) and runs inside
//! the tr process, with no runtime link, no file written and no new
//! executable started. The program's exit is the process's exit: a
//! status code it returns or passes to `process.exit`, or the signal
//! that kills it.

use std::ffi::CString;
use std::process::ExitCode;

use torajs_codegen::isa::Arm64;
use torajs_core::ssa::Module;
use torajs_link::archive_link::ArchiveLayoutError;
use torajs_link::archives_merge::ArchiveLinkError;
use torajs_link::format::MachO;
use torajs_link::overlay_defining;
use torajs_link::phase_timer::PhaseTimer;
use torajs_link::rtlinked_build::USER_TABLE_NAMES;
use torajs_link::rtlinked_format::RtLinkedImage;
use torajs_link::rtlinked_program::{ProgramLinkError, link_program_for_image};
use torajs_runload::{bind_tlv, bind_user_tables, enter, image, image_export, program};
use torajs_runtime_image::OPTIONAL_FEATURES;
use torajs_target::CapabilitySet;
use torajs_unit_build::back::link_config::link_config;

use crate::cmd_build_world::World;
use crate::rtlinked::RTLINKED_IMAGE;
use crate::runtime_image::TORAJS_RUNTIME_OVERLAYS;

/// The runtime's process exit: flush, then the exit system call.
const PROCESS_EXIT: &str = "___torajs_process_exit";

/// How a run inside tr ended, when it returns at all.
pub(crate) enum Inproc {
    /// It failed, having said why.
    Exit(ExitCode),
    /// The program references an optional runtime library, which the
    /// prelinked image does not hold: it runs as an executable linked
    /// against the runtime image's overlay.
    Spawn,
}

/// Link, place and enter `module`, leaving out the capabilities in
/// `deny`; returns only when linking or placing fails. The program sees
/// `script` as its `argv[0]`, then `args`.
pub(crate) fn run(module: &Module, deny: CapabilitySet, script: &str, args: &[String]) -> Inproc {
    let argv: Vec<CString> = std::iter::once(script)
        .chain(args.iter().map(String::as_str))
        .map(|a| CString::new(a).expect("argv strings hold no NUL"))
        .collect();
    let mut t = PhaseTimer::start(1);
    if !TORAJS_RUNTIME_OVERLAYS.is_empty() && references_optional(module, OPTIONAL_FEATURES) {
        return Inproc::Spawn;
    }
    let img = RtLinkedImage::parse(RTLINKED_IMAGE).expect("the embedded image parses");
    let at = match image::reserve(&img) {
        Ok(at) => at,
        Err(e) => return Inproc::Exit(fail("reserve", e)),
    };
    t.tick("inproc_reserve");
    torajs_runload::note_placement(at.program_at, at.image_at, u64::from(img.header.vm_size));
    let world = World::Prelinked { deny };
    let cfg = link_config::<MachO, Arm64, _>(MachO::ARM64, module, &world, true);
    t.tick("build_link_config");
    let prog = match link_program_for_image(cfg, &img, at.image_at, at.program_at) {
        Ok(p) => p,
        // the reservation stays unused until tr exits
        Err(e) if needs_overlay(&e, TORAJS_RUNTIME_OVERLAYS) => return Inproc::Spawn,
        Err(e) => {
            eprintln!("link error: {e:?}");
            return Inproc::Exit(ExitCode::from(1));
        }
    };
    t.tick("inproc_link");
    let tables: Vec<(&str, Option<u64>)> = USER_TABLE_NAMES
        .iter()
        .copied()
        .zip(prog.user_tables.iter().copied())
        .collect();
    // SAFETY: `at` was reserved for this image, nothing else maps into
    // it, and the image is the one tr embeds
    let entry = unsafe {
        let placed = image::map_image(&img, &at)
            .and_then(|()| program::map_program(&prog.macho, &at))
            .and_then(|entry| bind_user_tables(&img, &at, &tables).map(|()| entry))
            .and_then(|entry| bind_tlv(&img, &at).map(|()| entry));
        match placed {
            Ok(entry) => entry,
            Err(e) => return Inproc::Exit(fail("place", e)),
        }
    };
    let exit = match image_export(&img, &at, PROCESS_EXIT) {
        Ok(a) => a,
        Err(e) => return Inproc::Exit(fail("place", e)),
    };
    t.tick("inproc_place");
    // SAFETY: the program and the image are placed and bound
    unsafe { enter::enter(entry, exit, &argv) }
}

/// Whether a declaration in `module` names a symbol of an optional
/// library: its name starts with one of `prefixes`' C symbol prefixes.
/// A prefix test, not a lookup in the runtime image's index, so a
/// program using no optional library pays a few byte compares per
/// declaration. It only saves the in-process link a sure failure;
/// [`needs_overlay`] after that failure is what keeps a missed use
/// correct, and a body the e-graph removed after declarations were
/// pruned only costs a spawned run.
fn references_optional(module: &Module, prefixes: &[(&str, &str)]) -> bool {
    (module.funcs.iter())
        .filter(|f| f.is_declaration())
        .any(|f| prefixes.iter().any(|(p, _)| f.name.starts_with(p)))
}

/// Whether the in-process link failed only for names one of
/// `overlays` defines.
fn needs_overlay(err: &ProgramLinkError, overlays: &[&[u8]]) -> bool {
    match err {
        ProgramLinkError::Layout(ArchiveLayoutError::Link(
            ArchiveLinkError::UnresolvedExterns { names },
        )) => overlay_defining(overlays, names).is_some(),
        _ => false,
    }
}

fn fail(what: &str, e: torajs_runload::LoadError) -> ExitCode {
    eprintln!("tr run: in-process {what}: {e:?}");
    ExitCode::from(1)
}

#[cfg(test)]
#[path = "cmd_run_inproc_tests.rs"]
mod tests;
