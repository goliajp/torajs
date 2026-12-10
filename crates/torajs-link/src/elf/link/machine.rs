//! What the link does per instruction set, the executable's
//! `e_machine` (`cfg.format.machine`): the patchers the user functions
//! go through. Every member must be an object for the same machine
//! ([`super::pool::Pool::read`]); the user functions carry no machine
//! of their own, so `tr build` compiles them for the target whose
//! runtime image it links. The patchers are the instruction set's
//! ([`crate::isa_ops::IsaOps`]), the ones a Mach-O link of the same
//! instruction set goes through.

use crate::symbol::lt::CompiledFunction;

use crate::dead_strip_elide_patch::ShapePatcher;
use crate::elf::read::member_obj::ElfMachine;
use crate::format::{Elf64, ObjectFormat};
use crate::isa_ops::IsaOps;
use crate::resolve::{NamedSlots, ResolvedFunction, SymLookup};

/// What the link does for the instruction set of `machine`.
pub(super) fn isa_ops(machine: ElfMachine) -> IsaOps {
    IsaOps::of(Elf64 { machine }.isa())
}

/// The patcher an elided site of the user functions goes through.
pub(super) fn shape_patcher(machine: ElfMachine) -> ShapePatcher {
    isa_ops(machine).shape_patcher
}

/// The user functions' relocations resolved and patched with the
/// patcher of `machine`.
pub(super) fn user_relocs(
    machine: ElfMachine,
    funcs: &[CompiledFunction],
    fn_vaddrs: &[u64],
    syms: &dyn SymLookup,
) -> Vec<ResolvedFunction> {
    (isa_ops(machine).apply_relocs)(funcs, fn_vaddrs, syms, NamedSlots::Defined)
}

#[cfg(test)]
mod tests {
    use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
    use torajs_codegen::frame::FrameLayout;
    use torajs_core::ssa::FuncId;

    use super::*;
    use crate::archive_link::ArchiveLayoutError;
    use crate::elf::link::{ElfLinkError, link_elf};
    use crate::format::{Elf64, MachO};
    use crate::link_config::LinkConfig;
    use crate::resolve::SymTable;
    use torajs_target::Isa;

    fn call_f1(bytes: &[u8], byte_offset: u32) -> [CompiledFunction; 2] {
        let f = |name: &str, bytes: &[u8], relocs| CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes: bytes.to_vec(),
            relocs,
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };
        let call = Reloc {
            byte_offset,
            kind: RelocKind::CallSite {
                target: CallTarget::Func(FuncId(1)),
            },
        };
        [f("f0", bytes, vec![call]), f("f1", &[0xc3], Vec::new())]
    }

    /// One call, `f0` at 0x40_1000 to `f1` at 0x40_2000, patched as
    /// each machine encodes it.
    #[test]
    fn each_machine_patches_with_its_own_encoding() {
        let at = [0x40_1000, 0x40_2000];
        let syms = SymTable::new();
        // x86-64 `call rel32`: the field holds -4 and counts from its end
        let x86 = call_f1(&[0xe8, 0xfc, 0xff, 0xff, 0xff], 1);
        let out = user_relocs(ElfMachine::X86_64, &x86, &at, &syms);
        let rel: i32 = 0x40_2000 - (0x40_1001 + 4);
        assert_eq!(out[0].bytes[1..], rel.to_le_bytes());
        // AArch64 `bl`: imm26 in words, from the instruction itself
        let arm = call_f1(&0x9400_0000u32.to_le_bytes(), 0);
        let out = user_relocs(ElfMachine::Aarch64, &arm, &at, &syms);
        assert_eq!(out[0].bytes, (0x9400_0000u32 | (0x1000 / 4)).to_le_bytes());
    }

    fn config<F>(format: F, funcs: Vec<CompiledFunction>) -> LinkConfig<F> {
        LinkConfig {
            format,
            user_loops: Default::default(),
            funcs,
            entry: crate::symbol::test_symbol("f0"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[]).unwrap().into(),
            strings: Vec::new(),
            data_globals: Vec::new(),
            vtable_globals: Vec::new(),
            class_layouts: Vec::new(),
            force_emit_class_layouts_globals: false,
            fn_name_globals: Vec::new(),
            force_emit_fn_name_globals: false,
            class_names: Vec::new(),
            force_emit_class_names_globals: false,
            baked_regex_entries: Vec::new(),
        }
    }

    /// Code for one instruction set linked as the other's is an error
    /// naming the first relocation the other has no encoding for.
    #[test]
    fn a_function_of_the_other_isa_is_a_link_error() {
        let mut x86 = call_f1(&[0x48, 0x8d, 0x05, 0xfc, 0xff, 0xff, 0xff], 3);
        x86[0].relocs.push(Reloc {
            byte_offset: 3,
            kind: RelocKind::Pc32 {
                target_sym: crate::symbol::test_symbol("t"),
            },
        });
        let arm64 = Elf64 {
            machine: ElfMachine::Aarch64,
        };
        let cfg = config(arm64, x86.to_vec());
        assert_eq!(cfg.isa(), Isa::Aarch64);
        match link_elf(cfg) {
            Err(ElfLinkError::ForeignReloc(e)) => {
                assert_eq!((e.isa, e.func.as_str()), (Isa::Aarch64, "f0"));
                assert!(matches!(e.kind, RelocKind::Pc32 { .. }));
            }
            other => panic!("{other:?}"),
        }
        match crate::link_to_exec_with_archives(&config(MachO::ARM64, x86.to_vec())) {
            Err(ArchiveLayoutError::ForeignReloc(e)) => assert_eq!(e.isa, Isa::Aarch64),
            other => panic!("{other:?}"),
        }
        let mut arm = call_f1(&0x9000_0000u32.to_le_bytes(), 0);
        arm[0].relocs[0].kind = RelocKind::Page21 {
            target_sym: crate::symbol::test_symbol("t"),
        };
        let x86_64 = Elf64 {
            machine: ElfMachine::X86_64,
        };
        match link_elf(config(x86_64, arm.to_vec())) {
            Err(ElfLinkError::ForeignReloc(e)) => assert_eq!(e.isa, Isa::X86_64),
            other => panic!("{other:?}"),
        }
    }
}
