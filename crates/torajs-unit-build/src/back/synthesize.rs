//! Hand-rolled entry-point + intrinsic stubs emitted by `tr build`
//! directly as machine code, for intrinsics that have no SSA-level
//! body.
//!
//! Three intrinsics live here:
//!
//! - `synthesize_main_argv_wrapper` — `_main` wrapper that calls
//!   `___torajs_argv_init` before user main; `entry_site` lets the
//!   link swap in the wrapper without that call when nothing reads
//!   what it captures.
//! - `synthesize_obj_drop_sized` — `___torajs_obj_drop_sized` tail-call
//!   to `___torajs_free`.
//! - `synthesize_obj_alloc` — `___torajs_obj_alloc` tail-call to
//!   `___torajs_malloc`.
//!
//! The bytes are the target instruction set's ([`Glue`]).
//!
//! The two entry symbol names (`_main` / `_main_user`) also live here
//! since they identify the entry pair this module emits; the link
//! config reads them for `LinkConfig.entry` and the user-main rename
//! pass.

use torajs_codegen::frame::FrameLayout;
use torajs_link::format::{ObjectFormat, c_name};
use torajs_link::link_config::{ElidableSite, Guard, SiteShape};
use torajs_link::symbol::lt::CompiledFunction;
use torajs_link::symbol::lt::{CallTarget, RelocKind};
use torajs_link::symbol::{
    Definition, MachoName, ProgramName, StandIn, c_symbol_static, program_symbol, stand_in,
};

use super::glue::{Code, Glue};

pub use torajs_link::symbol::entry;

/// Renamed user-main sym — the `__torajs_main_entry` wrapper below
/// occupies the real `_main` symbol so it can run argv-init before
/// jumping to the user main body: a `__torajs_argv_init(argc,
/// argv, envp)` call ahead of the user `main`'s entry block.
pub fn user_main() -> Definition {
    program_symbol(ProgramName::TopLevel)
}

/// The readers of what `__torajs_argv_init` captures, in Mach-O's
/// spelling: `process.argv`, `process.env.NAME`, the runtime's own
/// raw lookup (the Date local-time accessors read `TZ` through it,
/// reachable by dynamic dispatch with no call in the user code to
/// show it) and the census dump of the entry clock. Each is a
/// torajs-process entry the other crates reach by symbol, and the
/// captured statics are read nowhere else.
const CAPTURE_READERS: [&str; 4] = [
    "___torajs_process_argv",
    "___torajs_process_getenv",
    "___torajs_env_lookup_raw",
    "___torajs_process_census_dump",
];

/// The `_main` the link judges: the capturing wrapper stays exactly
/// when a reader of the capture is live with the capture assumed
/// away; otherwise the plain wrapper takes its place, so a program
/// that never reads its environment runs no instruction for it.
/// `None` when a user fn calls a reader itself: the capture stays,
/// and the judgment needs no round to find that out.
pub fn entry_site<F: ObjectFormat, I: Glue>(funcs: &[CompiledFunction]) -> Option<ElidableSite> {
    let mut readers = CAPTURE_READERS.to_vec();
    if cfg!(torajs_census) {
        // the census dump may be inlined into the exit every program ends in
        readers.push("___torajs_process_exit");
    }
    let called = |f: &CompiledFunction| {
        f.relocs.iter().any(|r| match &r.kind {
            RelocKind::CallSite {
                target: CallTarget::Extern(name),
            } => readers.iter().any(|r| name.is_c::<F>(c_name(r))),
            _ => false,
        })
    };
    if funcs.iter().filter(|f| !f.bytes.is_empty()).any(called) {
        return None;
    }
    let (bytes, relocs) = I::entry_wrapper(&[user_main().into_symbol()]);
    Some(ElidableSite {
        func: entry::<F>().into_symbol(),
        guard: Guard::Symbols(
            (readers.iter())
                .map(|&r| c_symbol_static::<F>(MachoName::literal(r)))
                .collect(),
        ),
        shape: SiteShape::Body { bytes, relocs },
    })
}

/// SD-4c gap2 — wrapper that occupies `_main` and forwards the
/// kernel-supplied `(argc, argv, envp)` triple to
/// `__torajs_argv_init` before invoking the user main body, which
/// takes no arguments ([`Glue::entry_wrapper`]); [`entry_site`] offers
/// the link the same wrapper without that call.
pub(crate) fn synthesize_main_argv_wrapper<F: ObjectFormat, I: Glue>() -> CompiledFunction {
    let argv_init = c_symbol_static::<F>(MachoName::literal("___torajs_argv_init"));
    hand_written(
        entry::<F>(),
        I::entry_wrapper(&[argv_init, user_main().into_symbol()]),
        I::ENTRY_FRAME,
        false,
    )
}

/// `__torajs_obj_drop_sized(ptr, size) -> void` — the sized free of
/// an object cell. Every cell `___torajs_obj_alloc` hands out is a
/// bare mmalloc block (no size header in front of it), so the size
/// the lowering already carries as a constant is what the allocator
/// needs back; the runtime-side frees of the same cells recover it
/// from the class layout table or the cell's own tag.
///
/// A tail jump to `___torajs_free`: ptr and size are already its
/// arguments.
pub(crate) fn synthesize_obj_drop_sized<F: ObjectFormat, I: Glue>() -> CompiledFunction {
    hand_written(
        stand_in::<F>(OBJ_DROP_SIZED),
        I::tail_jump(c_symbol_static::<F>(MachoName::literal("___torajs_free"))),
        FrameLayout::leaf_no_spill(),
        true,
    )
}

/// `__torajs_obj_alloc(size) -> ptr` — the sized allocation of an
/// object cell: a bare mmalloc block of exactly `size` bytes, freed
/// back through `__torajs_obj_drop_sized` with the same constant.
///
/// A tail jump to `___torajs_malloc`: size is already its argument,
/// and its answer flows straight back to the caller.
pub(crate) fn synthesize_obj_alloc<F: ObjectFormat, I: Glue>() -> CompiledFunction {
    hand_written(
        stand_in::<F>(OBJ_ALLOC),
        I::tail_jump(c_symbol_static::<F>(MachoName::literal("___torajs_malloc"))),
        FrameLayout::leaf_no_spill(),
        true,
    )
}

const OBJ_DROP_SIZED: StandIn = StandIn::__torajs_obj_drop_sized;
const OBJ_ALLOC: StandIn = StandIn::__torajs_obj_alloc;

fn hand_written(
    name: Definition,
    (bytes, relocs): Code,
    frame: FrameLayout,
    exported: bool,
) -> CompiledFunction {
    CompiledFunction {
        name,
        bytes,
        relocs,
        frame,
        exported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_codegen::isa::Arm64;
    use torajs_link::format::MachO;
    use torajs_link::symbol::c_symbol;
    use torajs_link::symbol::lt::Reloc;

    fn calls(f: &CompiledFunction) -> Vec<&str> {
        f.relocs
            .iter()
            .map(|r| match &r.kind {
                RelocKind::CallSite {
                    target: CallTarget::Extern(n),
                } => n.spelled(),
                _ => panic!("the wrappers only call by name"),
            })
            .collect()
    }

    #[test]
    fn the_entry_site_swaps_in_the_plain_wrapper() {
        let argv = synthesize_main_argv_wrapper::<MachO, Arm64>();
        assert_eq!(argv.bytes.len(), 36);
        assert_eq!(calls(&argv), ["___torajs_argv_init", user_main().spelled()]);
        let user = CompiledFunction {
            name: user_main(),
            bytes: vec![0; 4],
            relocs: vec![Reloc {
                byte_offset: 0,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(c_symbol::<MachO>("__torajs_print_i64")),
                },
            }],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };
        let site = entry_site::<MachO, Arm64>(&[user.clone(), argv.clone()]).expect("offered");
        assert_eq!(site.func, *entry::<MachO>().symbol());
        assert_eq!(
            site.guard.to_string(),
            "syms:___torajs_process_argv|___torajs_process_getenv|\
             ___torajs_env_lookup_raw|___torajs_process_census_dump"
        );
        let SiteShape::Body { bytes, relocs } = &site.shape else {
            panic!("the entry site is a body");
        };
        assert_eq!(bytes.len(), 32);
        assert_eq!(bytes[..20], argv.bytes[..20], "same prelude and frame");
        assert_eq!(relocs.len(), 1);
        assert_eq!(relocs[0].byte_offset, 20);
        let elf = entry_site::<torajs_link::format::Elf64, Arm64>(std::slice::from_ref(&user))
            .expect("offered");
        assert!(
            elf.guard
                .to_string()
                .starts_with("syms:__torajs_process_argv|")
        );
        // a user fn that reads argv itself keeps the capture unjudged
        let mut reader = user;
        reader.relocs[0].kind = RelocKind::CallSite {
            target: CallTarget::Extern(c_symbol::<MachO>("__torajs_process_argv")),
        };
        assert!(entry_site::<MachO, Arm64>(&[reader.clone()]).is_none());
        reader.bytes.clear();
        assert!(
            entry_site::<MachO, Arm64>(&[reader]).is_some(),
            "a stripped fn calls nothing"
        );
    }
}
