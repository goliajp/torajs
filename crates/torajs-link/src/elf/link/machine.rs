//! What the link does per instruction set, the executable's
//! `e_machine` (`cfg.format.machine`): the patchers the user functions
//! go through. Every member must be an object for the same machine
//! ([`super::pool::Pool::read`]); the user functions carry no machine
//! of their own, so `tr build` compiles them for the target whose
//! runtime image it links.

use torajs_codegen::CompiledFunction;

use crate::dead_strip_elide::SiteShape;
use crate::dead_strip_elide_patch::{ShapePatcher, patch_arm64};
use crate::elf::read::member_obj::ElfMachine;
use crate::resolve::{NamedSlots, ResolvedFunction, SymLookup};

/// The patcher an elided site of the user functions goes through.
pub(super) fn shape_patcher(machine: ElfMachine) -> ShapePatcher {
    match machine {
        ElfMachine::Aarch64 => patch_arm64,
        ElfMachine::X86_64 => no_x86_64_sites,
    }
}

/// No x86-64 elidable site is written yet: one reaching the link is
/// refused, never patched as AArch64 code.
fn no_x86_64_sites(f: &mut CompiledFunction, shape: &SiteShape) -> Result<(), String> {
    Err(format!(
        "elidable site: {}{shape} is not patched for x86-64 yet",
        f.name
    ))
}

/// The user functions' relocations resolved and patched with the
/// patcher of `machine`.
pub(super) fn user_relocs(
    machine: ElfMachine,
    funcs: &[CompiledFunction],
    fn_vaddrs: &[u64],
    syms: &dyn SymLookup,
) -> Vec<ResolvedFunction> {
    let apply = match machine {
        ElfMachine::Aarch64 => crate::resolve::apply_relocs,
        ElfMachine::X86_64 => crate::isa_x86_64::apply_relocs,
    };
    apply(funcs, fn_vaddrs, syms, NamedSlots::Defined)
}

#[cfg(test)]
mod tests {
    use torajs_codegen::frame::FrameLayout;
    use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
    use torajs_core::ssa::FuncId;

    use super::*;
    use crate::resolve::SymTable;

    fn call_f1(bytes: &[u8], byte_offset: u32) -> [CompiledFunction; 2] {
        let f = |name: &str, bytes: &[u8], relocs| CompiledFunction {
            name: name.into(),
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
}
