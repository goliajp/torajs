//! Compiling a program's SSA functions for the link.

use std::collections::HashMap;
use std::sync::Arc;

use torajs_codegen::frame::FrameLayout;
use torajs_codegen::isa::Complete;
use torajs_core::ssa::{FuncId, Module};
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::{LinkFn, UserLoops};
use torajs_link::symbol::{ProgramName, program_function, program_symbol};

use super::extern_relocs::{lower_body_relocs, rewrite_extern_relocs};
use super::glue::Glue;
use super::synthesize::{
    synthesize_main_argv_wrapper, synthesize_obj_alloc, synthesize_obj_drop_sized, user_main,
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
) -> (Vec<LinkFn>, Arc<UserLoops>, Placed) {
    // Indexed by FuncId, like the `funcs` vec below.
    let facts = I::module_facts(ssa_module);
    let mut looped: Vec<(usize, Vec<(u32, u32)>)> = Vec::new();
    let mut slots = Vec::with_capacity(ssa_module.funcs.len());
    let mut funcs: Vec<_> = ssa_module
        .funcs
        .iter()
        .enumerate()
        .map(|(i, f)| {
            if f.is_declaration() {
                slots.push(Slot::External {
                    c_name: f.name.as_str(),
                });
                // Reserve a fn_vaddrs slot with empty bytes so call-site
                // reloc rewrites below preserve FuncId indexing.
                LinkFn {
                    name: program_symbol(ProgramName::Declared {
                        fid: i as u32,
                        c_name: &f.name,
                    }),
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
                    looped.push((cf.name.id.0 as usize, loops));
                }
                slots.push(Slot::Body(std::mem::take(&mut cf.relocs)));
                LinkFn {
                    // the code generator's copy of `f.name`
                    name: program_function(cf.name.name, f.local),
                    bytes: cf.bytes,
                    relocs: Vec::new(),
                    frame: cf.frame,
                    exported: cf.exported,
                }
            }
        })
        .collect::<Vec<_>>();
    let placed = super::units::place::<F>(ssa_module, isa, &mut funcs, &mut slots, &mut looped)
        .unwrap_or_else(|e| {
            eprintln!("internal error: {e}");
            std::process::exit(crate::panic_report::INTERNAL_ERROR_EXIT);
        });
    if !ssa_module.linked_units.is_empty() && std::env::var_os("TORAJS_UNIT_STUB_DIAG").is_some() {
        super::units::report_placement(ssa_module, &slots);
    }
    for fid in &ssa_module.kept_fns {
        funcs[fid.0 as usize].exported = true;
    }
    lower_body_relocs::<F>(&mut funcs, &mut slots, &ssa_module.data_globals);
    rewrite_extern_relocs::<F>(&mut funcs, &slots, &ssa_module.vd_binds);
    funcs.push(synthesize_obj_drop_sized::<F, I>());
    funcs.push(synthesize_obj_alloc::<F, I>());
    if let Some(entry) = ssa_module.program_entry {
        funcs[entry.0 as usize].name = user_main();
    }
    funcs.push(synthesize_main_argv_wrapper::<F, I>());
    let loops = legacy_loop_slots(&funcs, looped);
    (funcs, loops, placed)
}

/// The old layout used the first loop record with the function's spelling.
/// Preserve that choice when different slots share a symbol in this migration.
fn legacy_loop_slots(funcs: &[LinkFn], looped: Vec<(usize, Vec<(u32, u32)>)>) -> Arc<UserLoops> {
    if looped.is_empty() {
        return Arc::default();
    }
    // a record and how many slots still take it: the last one moves it
    let mut first = HashMap::with_capacity(looped.len());
    for (slot, loops) in looped {
        first
            .entry(funcs[slot].name.symbol())
            .or_insert((loops, 0usize));
    }
    let users: Vec<_> = (funcs.iter().enumerate())
        .filter_map(|(slot, func)| {
            let (_, n) = first.get_mut(func.name.symbol())?;
            *n += 1;
            Some((slot, func.name.symbol()))
        })
        .collect();
    (users.into_iter())
        .map(|(slot, name)| {
            let (loops, n) = first.get_mut(name).expect("counted above");
            *n -= 1;
            let loops = if *n == 0 {
                first.remove(name).expect("counted above").0
            } else {
                loops.clone()
            };
            (FuncId(slot as u32), loops)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_link::symbol::SsaName;

    #[test]
    fn same_spelling_uses_the_first_loop_record() {
        let func = |name| LinkFn {
            name: program_symbol(ProgramName::Fn {
                name: SsaName::function(&torajs_core::ssa::Function::new(
                    name,
                    torajs_core::ssa::Type::I64,
                )),
                local: false,
            }),
            bytes: Vec::new(),
            relocs: Vec::new(),
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };
        let funcs = [func("same"), func("other"), func("same"), func("same")];
        let first = vec![(8, 12)];
        let later = vec![(16, 24)];
        let loops = legacy_loop_slots(&funcs, vec![(2, first.clone()), (3, later)]);
        assert_eq!(
            &*loops,
            &[
                (FuncId(0), first.clone()),
                (FuncId(2), first.clone()),
                (FuncId(3), first)
            ],
        );
    }
}
