//! What a link does differently per instruction set, picked once per
//! link from the instruction set its executable is for
//! ([`crate::format::ObjectFormat::isa`]). Every format reads its
//! per-instruction-set behaviour from here, so the layout and the
//! writers stay one path: a field is read once, outside any loop over
//! functions or members, and the patchers it holds are the same ones
//! a fixed instruction set would call.

use std::collections::BTreeSet;

use crate::symbol::lt::CompiledFunction;
use torajs_target::Isa;

use crate::dead_strip_elide_patch::ShapePatcher;
use crate::macho::read::dead_strip_rewrite_relocs::{CutIsa, CutRelocs, walk_relocs_for};
use crate::macho::read::member_apply::{MemberTextPatch, walk};
use crate::macho::read::member_apply_patch::Arm64Member;
use crate::macho::read::member_apply_x86_64::X86_64Member;
use crate::resolve::{NamedSlots, ResolvedFunction, SymLookup};

/// The user functions' relocations resolved and patched for one
/// instruction set.
pub(crate) type ApplyRelocs =
    fn(&[CompiledFunction], &[u64], &dyn SymLookup, NamedSlots) -> Vec<ResolvedFunction>;

#[derive(Clone, Copy)]
pub(crate) struct IsaOps {
    pub(crate) apply_relocs: ApplyRelocs,
    /// The patcher an elided site of the user functions goes through.
    pub(crate) shape_patcher: ShapePatcher,
    /// Where a function starts: a multiple of this, a power of two.
    pub(crate) fn_align: u32,
    /// One Mach-O import stub's bytes: it jumps through the 8-byte
    /// pointer slot dyld binds.
    pub(crate) stub_size: u64,
    /// Appends the stub at `stub_vaddr` that jumps through the slot at
    /// `slot_vaddr`, [`Self::stub_size`] bytes.
    pub(crate) write_stub: fn(&mut Vec<u8>, u64, u64),
    /// A Mach-O member's `__text` relocs patched, read in this
    /// instruction set's numbering.
    pub(crate) member_text: MemberTextPatch,
    /// Mach-O's `SUBTRACTOR` reloc type in this instruction set's
    /// numbering (`UNSIGNED` is `0` in every one), when the link
    /// patches the differences of a member's `__TEXT` sections other
    /// than `__text`; `None` copies those sections as they are.
    pub(crate) macho_text_differences: Option<u8>,
    /// A dead-strip cut's walk over a Mach-O member's relocs.
    pub(crate) macho_cut_relocs: CutRelocs,
    /// How far past a section-keyed pc-relative 4-byte field of a
    /// reloc type its instruction ends ([`CutIsa::pcrel_bias`]), when
    /// the instruction set has such fields.
    pub(crate) macho_pcrel_bias: Option<fn(u8) -> Option<u64>>,
    /// The reloc type of a Mach-O member site that reads a GOT slot the
    /// link lays out ([`crate::macho::write::got_layout`]), when the
    /// instruction set has one.
    pub(crate) macho_got_reloc: Option<u8>,
    /// The libSystem names a Mach-O link binds through dyld.
    pub(crate) macho_libsystem: fn() -> &'static BTreeSet<&'static str>,
}

impl IsaOps {
    /// AArch64 opens a function on an Apple Silicon fetch line; its
    /// stub is `adrp` + `ldr` + `br x16`.
    const AARCH64: IsaOps = IsaOps {
        apply_relocs: crate::resolve::apply_relocs,
        shape_patcher: crate::dead_strip_elide_patch::patch_arm64,
        fn_align: crate::isa_arm64::TEXT_FN_ALIGN,
        stub_size: crate::isa_arm64::STUB_SIZE,
        write_stub: |buf, stub, slot| {
            buf.extend_from_slice(&crate::isa_arm64::stub_bytes(stub, slot))
        },
        member_text: walk::<Arm64Member>,
        // arm64 members' relocs there are `__eh_frame`'s, left unpatched
        macho_text_differences: None,
        macho_cut_relocs: walk_relocs_for::<Arm64Member>,
        macho_pcrel_bias: None,
        // a GOT_LOAD pair relaxes to its symbol's address
        macho_got_reloc: None,
        macho_libsystem: crate::macho::write::dyld_syms::libsystem_set,
    };

    /// x86-64 opens a function on the 16 bytes compilers align one to;
    /// its stub is `jmp *slot(%rip)`.
    const X86_64: IsaOps = IsaOps {
        apply_relocs: crate::isa_x86_64::apply_relocs,
        shape_patcher: crate::isa_x86_64::patch_x86_64,
        fn_align: 16,
        stub_size: crate::isa_x86_64::STUB_SIZE,
        write_stub: crate::isa_x86_64::write_stub,
        member_text: walk::<X86_64Member>,
        macho_text_differences: Some(torajs_macho::X86_64_RELOC_SUBTRACTOR),
        macho_cut_relocs: walk_relocs_for::<X86_64Member>,
        macho_pcrel_bias: Some(<X86_64Member as CutIsa>::pcrel_bias),
        macho_got_reloc: Some(torajs_macho::X86_64_RELOC_GOT),
        macho_libsystem: crate::macho::write::dyld_syms_x86_64::libsystem_set_x86_64,
    };

    /// The behaviour of `isa`.
    ///
    /// # Panics
    ///
    /// On an instruction set no native format links for.
    pub(crate) const fn of(isa: Isa) -> IsaOps {
        match isa {
            Isa::Aarch64 => IsaOps::AARCH64,
            Isa::X86_64 => IsaOps::X86_64,
            Isa::Wasm32 => panic!("no native executable is linked for wasm32"),
        }
    }

    /// The behaviour of the instruction set the header of the Mach-O
    /// object `bytes` names; `None` for a CPU no link is for.
    pub(crate) fn of_macho_object(bytes: &[u8]) -> Option<IsaOps> {
        let cputype = u32::from_le_bytes(bytes.get(4..8)?.try_into().unwrap());
        crate::macho::cpu::MachOCpu::from_cputype(cputype).map(|c| IsaOps::of(c.isa()))
    }
}

#[cfg(test)]
mod tests {
    use super::IsaOps;
    use torajs_target::Isa;

    #[test]
    fn each_isa_keeps_its_stub_and_alignment() {
        let arm = IsaOps::of(Isa::Aarch64);
        let mut buf = Vec::new();
        (arm.write_stub)(&mut buf, 0x1_0000_8000, 0x1_0000_c008);
        let want = crate::isa_arm64::stub_bytes(0x1_0000_8000, 0x1_0000_c008);
        assert_eq!(buf, want);
        assert_eq!(buf.len() as u64, arm.stub_size);
        let x86 = IsaOps::of(Isa::X86_64);
        buf.clear();
        (x86.write_stub)(&mut buf, 0x1_0000_8000, 0x1_0000_c008);
        // `jmp *disp32(%rip)`, counted from the stub's end
        let disp = (0x1_0000_c008u64 - 0x1_0000_8006) as u32;
        assert_eq!(buf[..2], [0xff, 0x25]);
        assert_eq!(buf[2..], disp.to_le_bytes());
        assert_eq!(buf.len() as u64, x86.stub_size);
        assert_eq!((arm.fn_align, x86.fn_align), (64, 16));
    }

    fn x86_config() -> crate::LinkConfig<crate::format::MachO> {
        use crate::symbol::lt::CompiledFunction;
        use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
        use torajs_codegen::frame::FrameLayout;
        let f = |name: &str, bytes: &[u8], relocs| CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes: bytes.to_vec(),
            relocs,
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };
        let call = Reloc {
            byte_offset: 1,
            kind: RelocKind::CallSite {
                target: CallTarget::Func(torajs_core::ssa::FuncId(1)),
            },
        };
        let funcs = vec![
            f("_f0", &[0xe8, 0xfc, 0xff, 0xff, 0xff, 0xc3], vec![call]),
            f("_f1", &[0xc3], Vec::new()),
        ];
        crate::LinkConfig {
            format: crate::format::MachO {
                cpu: crate::format::MachOCpu::X86_64,
            },
            user_loops: Default::default(),
            funcs,
            entry: crate::symbol::test_symbol("_f0"),
            sym_table: Default::default(),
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
            force_emit_class_names_globals: false,
            force_emit_fn_name_globals: false,
            class_names: Vec::new(),
            baked_regex_entries: Vec::new(),
        }
    }

    /// A Mach-O link for x86-64 writes an x86-64 header, opens each
    /// function on 16 bytes and patches a call as `call rel32`.
    #[test]
    fn an_x86_64_macho_link_patches_x86_64_code() {
        let cfg = x86_config();
        let layout = crate::compute_archive_layout(&cfg).unwrap();
        let [f0, f1] = layout.fn_vaddrs[..] else {
            panic!("{:?}", layout.fn_vaddrs)
        };
        assert_eq!((f0 % 16, f1 - f0), (0, 16));
        let text_section_align = |bytes: &[u8]| {
            let at = bytes
                .windows(16)
                .position(|w| w == b"__text\0\0\0\0\0\0\0\0\0\0");
            u32::from_le_bytes(bytes[at.unwrap() + 52..][..4].try_into().unwrap())
        };
        let out = crate::link_to_exec_with_archives(&cfg).unwrap();
        let cputype = u32::from_le_bytes(out[4..8].try_into().unwrap());
        assert_eq!(cputype, torajs_macho::CPU_TYPE_X86_64);
        assert_eq!(text_section_align(&out), 4);
        let at = (f0 - layout.text_vmaddr) as usize + 1;
        let rel = (f1 as i64 - (f0 as i64 + 5)) as i32;
        assert_eq!(out[at..at + 4], rel.to_le_bytes());
        let baseline = crate::macho::write::exec_baseline::link_to_exec(&cfg).unwrap();
        assert_eq!(baseline, out);
    }
}
