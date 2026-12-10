//! Compiling a program's SSA functions for the link.

use std::sync::Arc;

use torajs_codegen::CompiledFunction;
use torajs_codegen::frame::FrameLayout;
use torajs_codegen::isa::Complete;
use torajs_core::ssa::{FuncId, Module};
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::UserLoops;

use super::extern_relocs::{lower_body_relocs, rewrite_extern_relocs};
use super::glue::Glue;
use super::synthesize::{
    USER_MAIN_SYM, synthesize_main_argv_wrapper, synthesize_obj_alloc, synthesize_obj_drop_sized,
};
use super::units::{Placed, Slot};

/// Compile each SSA function to `I`'s machine code + per-fn reloc table.
///
/// The synthesized top-level wrapper ssa_lower emits as "main" needs
/// to surface as the Apple Silicon `_main` entry — renamed after
/// compile (to `_main_user`; the `_main` entry sym goes to the
/// argv-init wrapper synthesized at the tail so `process.argv` /
/// `Bun.argv` see the kernel-supplied argc/argv before the user body
/// runs).
///
/// SSA's `funcs` includes ~370 extern declarations (runtime
/// intrinsics with `is_declaration() == true`). Those have no body
/// and `compile_function` would emit a stub prologue at a zero-byte
/// vaddr, collapsing every extern call onto the same address. The
/// orthodox fix is to leave them in the slot space (so caller FuncIds
/// stay stable) but emit empty bytes AND rewrite any reloc targeting
/// them from `CallTarget::Func(fid)` to `CallTarget::Extern("_name")`
/// so the link layer resolves through the archive symbol table
/// (`___torajs_*` with Apple's `_` prefix). Mirrors how LLVM/clang
/// distinguishes external declarations from internal definitions.
pub fn compile_module_funcs<F: ObjectFormat, I: Complete + Glue>(
    ssa_module: &Module,
    isa: torajs_target::Isa,
) -> (Vec<CompiledFunction>, Arc<UserLoops>, Placed) {
    // Indexed by FuncId, like the `funcs` vec below.
    let facts = I::module_facts(ssa_module);
    let mut looped: Vec<(usize, Vec<(u32, u32)>)> = Vec::new();
    let mut slots = Vec::with_capacity(ssa_module.funcs.len());
    let mut funcs: Vec<_> = ssa_module
        .funcs
        .iter()
        .enumerate()
        .map(|(i, f)| {
            debug_assert!(
                f.local == torajs_core::ssa::is_local_label(f.name.as_str())
                    || (f.local && f.name == "___torajs_promise_obj_return_root")
            );
            if f.is_declaration() {
                slots.push(Slot::External {
                    c_name: f.name.as_str(),
                });
                // Reserve a fn_vaddrs slot with empty bytes so call-site
                // reloc rewrites below preserve FuncId indexing.
                CompiledFunction {
                    name: f.name.to_string(),
                    bytes: Vec::new(),
                    relocs: Vec::new(),
                    frame: FrameLayout::leaf_no_spill(),
                    exported: false,
                }
            } else {
                let (mut cf, loops) = match I::compile_module_function(f, FuncId(i as u32), &facts)
                {
                    Ok(compiled) => compiled,
                    // the exit-3 contract of the front half (`crate::front`);
                    // a target that emits every function has no such arm
                    Err(e) => {
                        eprintln!("not yet supported: {} {e:?}", f.name);
                        std::process::exit(3);
                    }
                };
                if !loops.is_empty() {
                    looped.push((i, loops));
                }
                slots.push(Slot::Body(std::mem::take(&mut cf.relocs)));
                cf.map_symbols(|_| {
                    unreachable!("body relocations are lowered after unit placement")
                })
            }
        })
        .collect::<Vec<_>>();
    let placed = super::units::place::<F>(ssa_module, isa, &mut funcs, &mut slots, &mut looped);
    if ssa_module.linked_unit.is_some() && std::env::var_os("TORAJS_UNIT_STUB_DIAG").is_some() {
        super::units::report_placement(ssa_module, &slots);
    }
    for fid in &ssa_module.kept_fns {
        funcs[fid.0 as usize].exported = true;
    }
    lower_body_relocs::<F>(&mut funcs, &mut slots);
    rewrite_extern_relocs::<F>(&mut funcs, &slots, &ssa_module.vd_binds);
    funcs.push(synthesize_obj_drop_sized::<F, I>());
    funcs.push(synthesize_obj_alloc::<F, I>());
    if let Some(entry) = ssa_module.program_entry {
        funcs[entry.0 as usize].name = USER_MAIN_SYM.to_string();
    }
    funcs.push(synthesize_main_argv_wrapper::<F, I>());
    let loops = (looped.into_iter())
        .map(|(i, l)| (funcs[i].name.clone(), l))
        .collect();
    (funcs, loops, placed)
}
