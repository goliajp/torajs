//! SD-4c-prereq+e3 — `__torajs_fn_<fid>` sym → vaddr resolution.
//!
//! Codegen's `emit_fn_addr` (taking a function pointer at the SSA
//! layer) emits an ADRP+ADD pair targeting `__torajs_fn_<fid>`. The
//! ID is the SSA `FuncId(n)` value, which equals the user-fn index
//! into `LinkConfig.funcs` (codegen compiles them in vec order).
//!
//! The codegen-emitted `__torajs_fn_<i>` sym is *not* a user-fn
//! `.name` — it's a parallel naming scheme. The reloc resolver
//! (`resolve::apply_relocs`) reads `<i>` back out of the name with
//! [`fn_addr_alias_index`] and takes `fn_vaddrs[i]`, so no alias is
//! ever written into the sym table (one per user fn per prefix, and
//! every program carries about a thousand user fns).

use crate::resolve::SymIndex;
use crate::symbol::lt::CompiledFunction;

/// The two alias namespaces codegen takes a user fn's address
/// under: `FnAddr` → `__torajs_fn_<i>`; `BoxedEntryAddr` (a closure
/// mint storing its `__boxed_` adapter) → `__torajs_boxed_<i>`. Both
/// resolve to `fn_vaddrs[i]`; the second exists so `dead_strip_elide`
/// can judge the mints without touching the other address-takers.
pub const FN_ADDR_ALIAS_PREFIXES: [&str; 2] = ["__torajs_fn_", "__torajs_boxed_"];

/// Parse either alias → `<i>` (`None` for any other name).
pub fn parse_fn_addr_alias(sym: &str) -> Option<usize> {
    FN_ADDR_ALIAS_PREFIXES
        .iter()
        .find_map(|p| sym.strip_prefix(p))
        .and_then(|t| t.parse().ok())
}

/// `<i>` when `sym` is either alias exactly as codegen spells it
/// (`format!("{prefix}{i}")`: decimal, no sign, no leading zero).
pub fn fn_addr_alias_index(sym: &str) -> Option<usize> {
    fn_addr_alias_index_bytes(sym.as_bytes())
}

/// [`fn_addr_alias_index`] of a name read as bytes.
pub(crate) fn fn_addr_alias_index_bytes(sym: &[u8]) -> Option<usize> {
    let t = FN_ADDR_ALIAS_PREFIXES
        .iter()
        .find_map(|p| sym.strip_prefix(p.as_bytes()))?;
    let canonical =
        !t.is_empty() && t.iter().all(u8::is_ascii_digit) && (t == b"0" || t[0] != b'0');
    // ASCII digits only, so a str
    canonical
        .then(|| std::str::from_utf8(t).ok()?.parse().ok())
        .flatten()
}

/// S2-5 blade 2 prereq — user-fn NAME → vaddr registration
/// (user-first shadow semantics).
///
/// The required-members walk (`compute_required_members`) and the
/// dead-strip reachability pass both consult `defined_in_user`
/// FIRST: a member's undef reloc whose name a user fn defines never
/// pulls (or roots) the archive copy of that symbol. This helper is
/// the vaddr half of that contract — without it a member's call to a
/// user-shadowed symbol either fails `UnresolvedSymbol` at patch
/// time (archive copy dead) or silently binds the archive copy
/// (kept alive by an unrelated export). Call AFTER the member
/// defined-extern sweep so the user definition wins the table.
pub fn register_user_fn_syms<'s>(
    funcs: &'s [CompiledFunction],
    fn_vaddrs: &[u64],
    sym_table: &mut SymIndex<'s>,
) {
    debug_assert_eq!(
        funcs.len(),
        fn_vaddrs.len(),
        "funcs and fn_vaddrs must zip 1:1"
    );
    for (f, vaddr) in funcs.iter().zip(fn_vaddrs) {
        sym_table.define(
            crate::resolve::Defined::Ours(&f.name),
            *vaddr,
            crate::resolve::Dup::Replace,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolve::SymTable;
    use torajs_codegen::frame::FrameLayout;

    // ---- S2-5 blade 2 prereq: user-fn shadow resolution probes ----
    //
    // The required-members walk and the dead-strip reachability pass
    // both consult `defined_in_user` FIRST: a member's undef reloc
    // whose name a user fn defines never pulls (or roots) the archive
    // copy of that symbol. These probes pin the vaddr half of that
    // contract — the member's patched BL must land on the USER
    // definition, whether the same-named archive member is dead
    // (probe 1) or kept alive by an unrelated symbol (probe 2).

    use crate::archive_link::compute_archive_layout;
    use crate::format::{MachO, ObjectFormat};
    use crate::link_config::LinkConfig;
    use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
    use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
    use torajs_codegen::isa::Arm64;
    use torajs_core::ssa::{
        BinOp, Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId,
        ValueInfo,
    };

    fn build_short_name_archive(name: &str, data: &[u8]) -> Vec<u8> {
        assert!(name.len() <= 16);
        let mut archive: Vec<u8> = Vec::new();
        archive.extend_from_slice(AR_MAGIC);
        let mut header = [b' '; AR_HEADER_SIZE];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[16] = b'0';
        let size_str = format!("{}", data.len());
        header[48..48 + size_str.len()].copy_from_slice(size_str.as_bytes());
        header[58] = b'`';
        header[59] = b'\n';
        archive.extend_from_slice(&header);
        archive.extend_from_slice(data);
        if !data.len().is_multiple_of(2) {
            archive.push(0);
        }
        archive
    }

    /// SSA fn returning `value` — compiled to real aarch64 bytes.
    fn make_ret_const_fn(name: &str, value: i64) -> Function {
        let v0 = ValueId(0);
        Function {
            name: name.into(),
            params: Vec::new(),
            ret: Type::I64,
            values: vec![ValueInfo {
                ty: Type::I64,
                name: Some("v0".into()),
            }],
            blocks: vec![Block {
                id: BlockId(0),
                insts: vec![Inst {
                    result: Some(v0),
                    kind: InstKind::BinOp(
                        BinOp::Add,
                        Operand::ConstI64(value),
                        Operand::ConstI64(0),
                    ),
                    origin: None,
                }],
                term: Terminator::Ret(Some(Operand::Value(v0))),
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        }
    }

    /// Hand-built non-leaf body: `stp; bl <e0>[; bl <e1>]; ldp; ret`
    /// with one undef CallSite reloc per extern.
    fn fn_calls_externs(name: &str, externs: &[&str]) -> CompiledFunction {
        let stp: [u8; 4] = [0xFD, 0x7B, 0xBF, 0xA9];
        let bl: [u8; 4] = [0x00, 0x00, 0x00, 0x94];
        let ldp: [u8; 4] = [0xFD, 0x7B, 0xC1, 0xA8];
        let ret: [u8; 4] = [0xC0, 0x03, 0x5F, 0xD6];
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&stp);
        let mut relocs = Vec::new();
        for e in externs {
            relocs.push(Reloc {
                byte_offset: bytes.len() as u32,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(crate::symbol::test_symbol(e)),
                },
            });
            bytes.extend_from_slice(&bl);
        }
        bytes.extend_from_slice(&ldp);
        bytes.extend_from_slice(&ret);
        CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes,
            relocs,
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    fn probe_cfg(funcs: Vec<CompiledFunction>, archives: Vec<Vec<u8>>) -> LinkConfig<MachO> {
        LinkConfig {
            format: MachO::ARM64,
            user_loops: Default::default(),
            funcs,
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: {
                let borrowed: Vec<&[u8]> = archives.iter().map(Vec::as_slice).collect();
                torajs_rtimage::image::build(&borrowed).unwrap().into()
            },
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

    /// Extract the patched BL displacement at `file_off` in `bytes`.
    fn bl_displacement_at(bytes: &[u8], file_off: usize) -> i64 {
        let word = u32::from_le_bytes(bytes[file_off..file_off + 4].try_into().unwrap());
        assert_eq!(word >> 26, 0b100101, "site must still be a BL");
        let imm26 = (word & 0x03FF_FFFF) as i32;
        i64::from((imm26 << 6) >> 6) * 4
    }

    /// Probe 1 — user fn `_probe_arm` + seam member with an undef
    /// reloc on that name + a SECOND archive defining the same name.
    /// The user definition must shadow: the second archive is never
    /// pulled (required-members already skips user-defined names) and
    /// the seam's BL patches onto the user fn's vaddr instead of
    /// failing UnresolvedSymbol at patch time.
    #[test]
    fn user_fn_shadows_dead_member_same_name() {
        let seam = fn_calls_externs("_probe_seam", &["_probe_arm"]);
        let seam_a = build_short_name_archive(
            "seam.o",
            &crate::symbol::write_test_object(std::slice::from_ref(&seam)),
        );
        let default_arm = Arm64::compile_function(&make_ret_const_fn("_probe_arm", 7));
        let default_a = build_short_name_archive(
            "arm.o",
            &torajs_obj::write_object(std::slice::from_ref(&default_arm)),
        );

        let main_cf = fn_calls_externs("_main", &["_probe_seam"]);
        let user_arm = crate::symbol::compile_test_function(&make_ret_const_fn("_probe_arm", 42));
        let cfg = probe_cfg(vec![main_cf, user_arm], vec![seam_a, default_a]);

        let bytes = crate::macho::write::archive_emit::link_to_exec_with_archives(&cfg)
            .expect("user definition must shadow the member copy, not UnresolvedSymbol");
        let layout = compute_archive_layout(&cfg).expect("layout");

        // Only the seam member integrates — the default-arm member's
        // sole export is user-shadowed, so nothing pulls it.
        assert_eq!(
            layout.member_layouts.len(),
            1,
            "default-arm member must stay dead"
        );
        let m = &layout.member_layouts[0];
        assert_eq!(m.key, (0, 0));

        // Seam's BL (member text offset 4) must land on the USER
        // `_probe_arm` (funcs[1]), not anywhere else.
        let bl_site_vaddr = m.vaddr + 4;
        let bl_file_off = (m.vaddr - MachO::IMAGE_BASE) as usize + 4;
        let got = bl_displacement_at(&bytes, bl_file_off);
        let want = layout.fn_vaddrs[1] as i64 - bl_site_vaddr as i64;
        assert_eq!(got, want, "seam BL must target the user _probe_arm");
    }

    /// Probe 2 — same shape, but the second archive member is kept
    /// alive by an unrelated symbol (`_probe_other`). Its `_probe_arm`
    /// definition enters the member sweep; the user fn must STILL win
    /// the vaddr table (user-first, not last-insert-wins).
    #[test]
    fn user_fn_shadows_live_member_same_name() {
        let seam = fn_calls_externs("_probe_seam", &["_probe_arm"]);
        let seam_a = build_short_name_archive(
            "seam.o",
            &crate::symbol::write_test_object(std::slice::from_ref(&seam)),
        );
        let default_arm = Arm64::compile_function(&make_ret_const_fn("_probe_arm", 7));
        let other = Arm64::compile_function(&make_ret_const_fn("_probe_other", 9));
        let default_a =
            build_short_name_archive("arm.o", &torajs_obj::write_object(&[default_arm, other]));

        // _main pulls BOTH the seam and (via _probe_other) the
        // default-arm member.
        let main_cf = fn_calls_externs("_main", &["_probe_seam", "_probe_other"]);
        let user_arm = crate::symbol::compile_test_function(&make_ret_const_fn("_probe_arm", 42));
        let cfg = probe_cfg(vec![main_cf, user_arm], vec![seam_a, default_a]);

        let bytes = crate::macho::write::archive_emit::link_to_exec_with_archives(&cfg)
            .expect("link with live same-name member");
        let layout = compute_archive_layout(&cfg).expect("layout");
        assert_eq!(layout.member_layouts.len(), 2, "both members integrate");
        let m = &layout.member_layouts[0];
        assert_eq!(m.key, (0, 0), "member_layouts sorted by key: seam first");

        let bl_site_vaddr = m.vaddr + 4;
        let bl_file_off = (m.vaddr - MachO::IMAGE_BASE) as usize + 4;
        let got = bl_displacement_at(&bytes, bl_file_off);
        let want = layout.fn_vaddrs[1] as i64 - bl_site_vaddr as i64;
        assert_eq!(
            got, want,
            "seam BL must target the user _probe_arm even while the member copy is live"
        );
    }
}
