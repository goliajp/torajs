//! Archive-aware emit pass (S7-C4): emits a complete `MH_EXECUTE`
//! Mach-O byte stream including user fns + member text/data
//! payloads + chained-fixups + ad-hoc codesign blob.

use std::borrow::Cow;

use super::archive_emit_lc_meta::compute_emit_lc_meta;
use super::archive_emit_lcs::{write_header_and_load_commands, write_symtab_and_strtab};
use super::archive_emit_members::MemberText;
use super::archive_emit_retry::{Failed, retry_against};
use super::chained_fixups_call::recompute_chained_fixups_with_data_rebase;
use super::data_section_emit::DataAt;
use super::dyld_emit::{write_la_ptr_section, write_stubs_section};
use super::sign::build_adhoc_codesign_blob;
use crate::archive_link::{ArchiveLayout, ArchiveLayoutError};
use crate::archive_link_member_scan::refuse_foreign_members;
use crate::archives_merge::{ArchiveLinkError, MergedArchives, merge_archive_indexes};
use crate::archives_merge_overlay::merge_overlay;
use crate::dead_strip_config::{Retired, Stripped, dead_strip_prepass, detach_image, strip_inputs};
use crate::dead_strip_reach_cache::ReachCache;
use crate::defined_extern_resolve::{effective_syms, link_defined_syms};
use crate::format::{MachO, ObjectFormat};
use crate::isa_ops::IsaOps;
use crate::isa_relocs::check_relocs;
use crate::link_config::LinkConfig;
use crate::macho::read::member_data_apply::patch_member_data;
use crate::member_data_rebase_layout::compute_member_data_rebase_targets;
use crate::phase_timer::PhaseTimer;
use crate::resolve::{SymLookup, apply_macho_relocs};
use crate::text_payload::write_text_payload;
use crate::user_vtables_layout::build_user_vtables_payload;

/// Link a `LinkConfig` against its runtime image into a complete
/// ad-hoc-codesigned `MH_EXECUTE` byte stream. User-fn + member
/// relocs both resolve against one effective sym table (caller
/// externs + every member defined-external + dyld stub vaddrs).
pub fn link_to_exec_with_archives(cfg: &LinkConfig<MachO>) -> Result<Vec<u8>, ArchiveLayoutError> {
    link(Cow::Borrowed(cfg), Release::Free, &[], &[]).map(|(bytes, _)| bytes)
}

/// [`link_to_exec_with_archives`] for a process that exits once the
/// bytes are written: the link's working state (the merged index, the
/// member parses, the layout, the payloads) is left to the exit
/// instead of being freed piece by piece, as clang's driver does with
/// `-disable-free`. The config is taken so the dead-strip pre-pass
/// can rewrite it in place instead of copying the parts it keeps.
pub fn link_to_exec_for_exit(cfg: LinkConfig<MachO>) -> Result<Vec<u8>, ArchiveLayoutError> {
    link(Cow::Owned(cfg), Release::AtExit, &[], &[]).map(|(bytes, _)| bytes)
}

/// [`link_to_exec_for_exit`] that also answers where the link put each
/// of `names` (`None` for a name it does not define), for a loader
/// that places the executable itself.
pub(crate) fn link_to_exec_with_addrs(
    cfg: LinkConfig<MachO>,
    names: &[&str],
) -> Result<(Vec<u8>, Vec<Option<u64>>), ArchiveLayoutError> {
    link(Cow::Owned(cfg), Release::AtExit, names, &[])
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Release {
    Free,
    AtExit,
}

/// The executable's bytes and where it put each asked-for name.
type Linked = (Vec<u8>, Vec<Option<u64>>);

/// Link `cfg` against its runtime image; when the image leaves names
/// unresolved that one of `overlays` (overlays of that image) defines
/// all of, link again against that overlay.
pub(super) fn link(
    mut cfg: Cow<'_, LinkConfig<MachO>>,
    release: Release,
    names: &[&str],
    overlays: &[&[u8]],
) -> Result<Linked, ArchiveLayoutError> {
    check_relocs(cfg.format.isa(), &cfg.funcs).map_err(ArchiveLayoutError::ForeignReloc)?;
    // Read the image once: the dead-strip pre-pass walks it and
    // installs its cuts into it, and layout and emit share it.
    let mut t = PhaseTimer::start(1);
    let image = detach_image(&mut cfg);
    let merged = merge_archive_indexes(&image).map_err(ArchiveLayoutError::Merge)?;
    let out = match link_merged(cfg, merged, (release, names), &mut t) {
        Ok(out) => out,
        Err(failed) => {
            let (cfg, overlay) = retry_against(failed, overlays)?;
            let merged = merge_overlay(&image, overlay).map_err(ArchiveLayoutError::Merge)?;
            link_merged(cfg, merged, (release, names), &mut t).map_err(|f| f.err)?
        }
    };
    if release == Release::AtExit {
        std::mem::forget(image);
    }
    Ok(out)
}

/// Link `cfg` against `merged`, its runtime image read back.
fn link_merged<'c>(
    cfg: Cow<'c, LinkConfig<MachO>>,
    merged: MergedArchives<'_>,
    (release, names): (Release, &[&str]),
    t: &mut PhaseTimer,
) -> Result<Linked, Failed<'c>> {
    refuse_foreign_members(&merged, cfg.format.cpu)?;
    t.tick("merge_archive_indexes");
    // one parse per member body for every closure walk of this link
    let mut cache = ReachCache::default();
    let mut retired = Retired::default();
    let prepass = match dead_strip_prepass(&cfg, &merged, &mut cache) {
        Ok(p) => p,
        Err(e) => return Err(Failed::unrewritten(named(e, &mut cache), cfg)),
    };
    let rewrites = prepass.is_some();
    let Stripped {
        cfg: link_cfg,
        dead_rows,
        required,
    } = strip_inputs(cfg, prepass, &merged, &mut cache, &mut retired, t)
        .map_err(|e| named(e, &mut cache))?;
    let laid_out = crate::archive_link::compute_archive_layout_with_required(
        &link_cfg, &merged, &dead_rows, required, &mut cache,
    );
    let mut layout = match laid_out {
        Ok(l) => l,
        Err(e) if rewrites => return Err(named(e, &mut cache).into()),
        Err(e) => return Err(Failed::unrewritten(named(e, &mut cache), link_cfg)),
    };
    let cfg = &*link_cfg;
    t.tick("compute_archive_layout");

    // SD-4c-prereq overrides for ADRP+ADD targets, after the SD-2b
    // dyld-stub vaddrs.
    let link_defined = link_defined_syms(&layout, &merged)?;
    t.tick("sym_overrides");
    // the index borrows the member names while the layout is written
    // to below; nothing else reads them
    let member_syms: Vec<Vec<(String, u64, u8)>> = layout
        .member_layouts
        .iter_mut()
        .map(|m| std::mem::take(&mut m.defined_syms))
        .collect();
    let effective_sym_table = effective_syms(cfg, &layout, &member_syms, &link_defined);
    t.tick("effective_sym_table");
    // chunk 2b-4: dyld-rebase member `__DATA,*` slots under ASLR.
    let data_rebase_targets = compute_member_data_rebase_targets(
        &layout,
        &merged,
        &effective_sym_table,
        layout.data_vmaddr,
    )
    .map_err(|err| ArchiveLayoutError::MemberReloc {
        archive_idx: 0,
        member_idx: 0,
        err,
    })?;
    t.tick("data_rebase_targets");
    let data_rebase_link_values = recompute_chained_fixups_with_data_rebase(
        &mut layout,
        &data_rebase_targets,
        &cfg.codesign_ident,
    );
    t.tick("chained_fixups");

    // r506 — relative vtable slots resolve straight off the fn vaddr
    // table; no chain link value is involved.
    let user_vtables_payload =
        build_user_vtables_payload(&layout.user_vtables_layout, &layout.fn_vaddrs);
    let data_const_payloads = layout
        .data_const_layout
        .tables
        .payloads(&cfg.baked_regex_entries, text_rebase_regions(&layout));
    t.tick("table_payloads");
    let isa = IsaOps::of(cfg.format.isa());
    let resolved = apply_macho_relocs(&isa, &cfg.funcs, &layout.fn_vaddrs, &effective_sym_table);
    t.tick("apply_relocs");

    // S7-C5 — each member's __text is patched in place in the output
    // against the effective sym table.
    let members = MemberText {
        merged: &merged,
        sym_table: &effective_sym_table,
        data_link_values: &data_rebase_link_values,
        isa: &isa,
    };
    let bytes = emit_binary(
        (cfg, &isa),
        &layout,
        &members,
        &resolved,
        &user_vtables_payload,
        &data_const_payloads,
    )?;
    t.tick("emit_binary");
    let addrs = names.iter().map(|n| effective_sym_table.vaddr(n)).collect();
    if release == Release::AtExit {
        std::mem::forget(effective_sym_table);
        std::mem::forget((merged, cache, layout, resolved, member_syms, link_defined));
        std::mem::forget((dead_rows, link_cfg, retired));
    }
    Ok((bytes, addrs))
}

/// A failed member closure as the names it could not resolve, whichever
/// pass ran it; a link stops at its first failed closure, so the names
/// the cache holds are that closure's.
fn named(err: ArchiveLayoutError, cache: &mut ReachCache<'_>) -> ArchiveLayoutError {
    if cache.unresolved.is_empty() {
        return err;
    }
    let names = std::mem::take(&mut cache.unresolved);
    ArchiveLayoutError::Link(ArchiveLinkError::UnresolvedExterns { names })
}

/// `text_rebase_link_values` split into class_layouts | fn_name_table
/// | class_name_table | baked_regex. The class_layouts count is the
/// head computed by subtraction, so the split has one source of truth.
fn text_rebase_regions(layout: &ArchiveLayout) -> [&[u64]; 4] {
    let total_text_rebase = layout.text_rebase_link_values.len();
    let fn_name_count = layout.fn_name_rebase_target_count;
    let class_name_count = layout.class_name_rebase_target_count;
    let baked_regex_count = layout.baked_regex_rebase_target_count;
    let class_count = total_text_rebase
        .checked_sub(fn_name_count + class_name_count + baked_regex_count)
        .expect("text_rebase_link_values has fewer entries than the 3 fixed regions combined");
    let (class_lv, rest) = layout.text_rebase_link_values.split_at(class_count);
    let (fn_name_lv, rest) = rest.split_at(fn_name_count);
    let (class_name_lv, baked_regex_lv) = rest.split_at(class_name_count);
    debug_assert_eq!(baked_regex_lv.len(), baked_regex_count);
    [class_lv, fn_name_lv, class_name_lv, baked_regex_lv]
}

/// Concatenate header + LCs + __text + __LINKEDIT (nlist, strtab,
/// codesign blob). Pure byte assembly — layout from `ArchiveLayout`.
#[allow(clippy::too_many_arguments)] // one payload slice per output region, assembled in order
fn emit_binary(
    (cfg, isa): (&LinkConfig<MachO>, &IsaOps),
    layout: &ArchiveLayout,
    members: &MemberText<'_, '_>,
    resolved: &[crate::resolve::ResolvedFunction],
    user_vtables_payload: &[u8],
    data_const_payloads: &[Vec<u8>; 4],
) -> Result<Vec<u8>, ArchiveLayoutError> {
    let meta = compute_emit_lc_meta(layout);
    let mut buf: Vec<u8> = Vec::with_capacity(layout.total_size as usize);
    let sect_addrs = write_header_and_load_commands(&mut buf, layout, cfg.format.cpu);

    // The load-command region must END at or before where the layout
    // said `__text` begins. `pad_to` cannot repair an overrun — it
    // no-ops when the buffer is already past the target — so an
    // oversized header would silently shift every `__text` byte while
    // every recorded address stayed put, and the entrypoint would
    // execute someone else's epilogue (the PC=1 latent bug). The
    // sizing now counts every section header, and this gate turns any
    // future drift between the two into a link-time panic instead of
    // a corrupt artifact.
    assert!(
        buf.len() <= layout.text_file_offset as usize,
        "load-command region (0x{:X} bytes) overruns text_file_offset (0x{:X}) —          header sizing and emit have drifted apart",
        buf.len(),
        layout.text_file_offset,
    );

    pad_to(&mut buf, layout.text_file_offset as usize);

    write_text_payload(&mut buf, layout, resolved, members)?;

    // Non-text section payloads + user-strings region + relative
    // vtables splice between member __texts and `__TEXT,__stubs`
    // (SD-4c-prereq-c / +e1 / r506).
    members.write_non_text(&mut buf, layout)?;
    buf.extend_from_slice(&layout.user_strings_payload);
    // Hard gate, same rationale as the load-command one above: a
    // drift between the text plan and this splice would shift every
    // slot while `__vtable_<C>` kept its recorded vaddr.
    assert_eq!(
        buf.len() as u32,
        layout.user_vtables_layout.region_file_offset(),
        "relative vtable region must start right after the user strings — text plan and emit have drifted apart",
    );
    buf.extend_from_slice(user_vtables_payload);

    // e8: __TEXT __stubs → __DATA_CONST (class_layouts + name tables)
    // → __DATA la_ptr.
    if meta.has_dyld {
        // chunk 3 — pad to `stubs_file_offset` past per-section align.
        pad_to(&mut buf, layout.stubs_file_offset as usize);
        write_stubs_section(&mut buf, layout, isa);
    }
    super::data_const_layout::write_data_const_payload(
        &mut buf,
        &layout.data_const_layout,
        data_const_payloads,
    );
    if meta.has_dyld {
        write_la_ptr_section(&mut buf, layout);
        let (merged, values) = (members.merged, members.data_link_values);
        patch_member_data(layout, merged, values, &mut DataAt(&mut buf))?;
        super::tlv_thunk_emit::patch_tlv_descriptors(&mut buf, layout, merged, members.sym_table)?;
    }

    pad_to(&mut buf, layout.linkedit_file_offset as usize);

    write_symtab_and_strtab(&mut buf, cfg, layout, &sect_addrs);

    // SD-3 + e8: chained-fixups blob lands after strtab (8-byte
    // aligned — dyld rejects unaligned chains) and before codesign.
    if meta.has_chained_fixups {
        pad_to(&mut buf, layout.chained_fixups_dataoff as usize);
        debug_assert_eq!(buf.len() as u32, layout.chained_fixups_dataoff);
        buf.extend_from_slice(&layout.chained_fixups_blob);
        debug_assert_eq!(
            (buf.len() as u32) - layout.chained_fixups_dataoff,
            layout.chained_fixups_datasize,
        );
    }

    // SD-4c-prereq+c: codesign blob also 8-byte aligned — pad any
    // gap left by chained_fixups_datasize not being a multiple of 8.
    pad_to(&mut buf, layout.codesign_dataoff as usize);
    debug_assert_eq!(buf.len() as u32, layout.codesign_dataoff);
    let blob = build_adhoc_codesign_blob(&buf, &cfg.codesign_ident);
    debug_assert_eq!(blob.len() as u32, layout.codesign_datasize);
    buf.extend_from_slice(&blob);

    debug_assert_eq!(
        buf.len() as u32,
        layout.total_size,
        "emitted file size must match layout total"
    );

    Ok(buf)
}

pub(crate) fn pad_to(buf: &mut Vec<u8>, target_len: usize) {
    if buf.len() < target_len {
        buf.resize(target_len, 0);
    }
    debug_assert_eq!(buf.len(), target_len, "buf grew past target_len");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive_link::compute_archive_layout;
    use crate::format::MachO;
    use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
    use crate::resolve::SymTable;
    use torajs_codegen::CompiledFunction;
    use torajs_codegen::frame::FrameLayout;
    use torajs_codegen::isa::Arm64;
    use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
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

    /// Build a SSA `Function` named `name` that returns the
    /// constant `value` (i64), via codegen → real aarch64
    /// instruction bytes. The compiled function ends with a
    /// proper `ret` so when integrated via archive its leaf
    /// position is honoured.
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
        }
    }

    /// Hand-build a `CompiledFunction` whose body is the canonical
    /// AAPCS64 non-leaf prologue + `bl <extern>` + epilogue. The
    /// prologue saves LR before the call so the `ret` at the end
    /// returns to the caller (kernel-side dyld trampoline for the
    /// entry function) instead of looping back into the prologue.
    ///
    /// Instructions (LE 4-byte each):
    ///   stp x29, x30, [sp, #-16]!   ; FD 7B BF A9
    ///   bl  <extern>                ; 00 00 00 94 — placeholder
    ///   ldp x29, x30, [sp], #16     ; FD 7B C1 A8
    ///   ret                         ; C0 03 5F D6
    fn fn_calls_extern_then_returns(name: &str, extern_name: &str) -> CompiledFunction {
        let stp_x29_x30_pre: [u8; 4] = [0xFD, 0x7B, 0xBF, 0xA9];
        let bl_placeholder: [u8; 4] = [0x00, 0x00, 0x00, 0x94];
        let ldp_x29_x30_post: [u8; 4] = [0xFD, 0x7B, 0xC1, 0xA8];
        let ret_bytes: [u8; 4] = [0xC0, 0x03, 0x5F, 0xD6];
        let mut bytes = Vec::with_capacity(16);
        bytes.extend_from_slice(&stp_x29_x30_pre);
        bytes.extend_from_slice(&bl_placeholder);
        bytes.extend_from_slice(&ldp_x29_x30_post);
        bytes.extend_from_slice(&ret_bytes);
        CompiledFunction {
            name: name.into(),
            bytes,
            relocs: vec![Reloc {
                byte_offset: 4,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(extern_name.into()),
                },
            }],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    /// Empty `cfg.archives` → identical binary to `link_to_exec`.
    /// The archive-aware path must be a strict superset of the
    /// baseline.
    #[test]
    fn empty_archives_byte_equal_to_baseline() {
        use crate::macho::write::exec_baseline::link_to_exec;
        let main_fn = Arm64::compile_function(&make_ret_const_fn("_main", 42));
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main_fn],
            entry: "_main".into(),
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
        };
        let archive_bytes = link_to_exec_with_archives(&cfg).unwrap();
        let baseline_bytes = link_to_exec(&cfg).unwrap();
        assert_eq!(
            archive_bytes, baseline_bytes,
            "empty-archives output must match baseline byte-for-byte"
        );
    }

    /// End-to-end: user `_main` BL's an extern `_foo` defined by
    /// a single-member archive (`_foo` returns 7). After link +
    /// exec the process must exit with code 7. macOS arm64 only.
    #[test]
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn end_to_end_user_calls_archive_member_exits_7() {
        use std::os::unix::fs::PermissionsExt;
        use std::process::Command;

        // _foo: `fn _foo() -> i64 { 7 }` via codegen.
        let foo_cf = Arm64::compile_function(&make_ret_const_fn("_foo", 7));
        let archive = build_short_name_archive(
            "a.o",
            &torajs_obj::write_object(std::slice::from_ref(&foo_cf)),
        );

        // _main: `bl _foo; ret` — the BL site picks up _foo's
        // return value in X0 by the AAPCS64 calling convention,
        // and _main's `ret` propagates X0 to the kernel as the
        // process exit code.
        let main_cf = fn_calls_extern_then_returns("_main", "_foo");

        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main_cf],
            entry: "_main".into(),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[archive.as_slice()])
                .unwrap()
                .into(),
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
        };
        let bytes = link_to_exec_with_archives(&cfg).expect("link_to_exec_with_archives");

        let path = format!("/private/tmp/torajs_link_s7c4_{}", std::process::id());
        std::fs::write(&path, &bytes).expect("write binary");
        let mut perms = std::fs::metadata(&path).expect("stat").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod +x");

        let run = Command::new(&path).output().expect("exec emitted binary");
        let exit = run.status.code();
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            exit,
            Some(7),
            "binary did not exit 7 — stdout={:?} stderr={:?}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }

    /// End-to-end transitive chain — `_main` BL's archive_a's
    /// `_foo`, which BL's archive_b's `_bar` (the leaf returning 7).
    /// _foo's `bl _bar` site is patched by S7-C5's
    /// `apply_member_relocs` against the effective sym table
    /// (which now resolves _bar to archive_b's final vaddr). Exec
    /// the result and the kernel-side X0 propagation must surface
    /// `_bar`'s return value as the process exit code. macOS arm64
    /// only.
    #[test]
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn end_to_end_transitive_member_chain_exits_7() {
        use std::os::unix::fs::PermissionsExt;
        use std::process::Command;

        // archive_b: _bar leaf returning 7 (via codegen).
        let bar_cf = Arm64::compile_function(&make_ret_const_fn("_bar", 7));
        let archive_b = build_short_name_archive(
            "b.o",
            &torajs_obj::write_object(std::slice::from_ref(&bar_cf)),
        );

        // archive_a: _foo's body = canonical AAPCS64 non-leaf
        // prologue + `bl _bar` + epilogue + ret. _foo is not a
        // leaf — it must save LR before the BL so its own RET
        // returns up the chain rather than looping back into the
        // prologue. The internal BL placeholder + reloc against
        // extern _bar is what S7-C5 patches.
        let foo_cf = fn_calls_extern_then_returns("_foo", "_bar");
        let archive_a = build_short_name_archive(
            "a.o",
            &torajs_obj::write_object(std::slice::from_ref(&foo_cf)),
        );

        // _main: canonical AAPCS64 non-leaf wrapping `bl _foo`.
        let main_cf = fn_calls_extern_then_returns("_main", "_foo");

        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main_cf],
            entry: "_main".into(),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[archive_a.as_slice(), archive_b.as_slice()])
                .unwrap()
                .into(),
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
        };
        let bytes = link_to_exec_with_archives(&cfg).expect("link_to_exec_with_archives");

        let path = format!("/private/tmp/torajs_link_s7c5_{}", std::process::id());
        std::fs::write(&path, &bytes).expect("write binary");
        let mut perms = std::fs::metadata(&path).expect("stat").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod +x");

        let run = Command::new(&path).output().expect("exec emitted binary");
        let exit = run.status.code();
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            exit,
            Some(7),
            "binary did not exit 7 — stdout={:?} stderr={:?}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr),
        );
    }

    /// SD-3 — when a user fn references a libSystem-resolved
    /// extern (`_malloc`), the emitted binary must:
    ///   - grow by exactly the `__stubs` payload (12 B per import)
    ///     plus a page-aligned `__DATA` segment carrying the
    ///     `__la_symbol_ptr` slot
    ///   - place the `__stubs` payload right after the user
    ///     `__text` inside the `__TEXT` segment
    ///   - encode the `__la_symbol_ptr` slot as a
    ///     `dyld_chained_ptr_64_bind` link (no longer zero-init —
    ///     SD-3 wires LC_DYLD_CHAINED_FIXUPS to bind it)
    ///   - report `ncmds = 12` (PAGEZERO + TEXT + DATA + LINKEDIT
    ///     segments + DYLINKER + LOAD_DYLIB + BUILD_VERSION +
    ///     LC_MAIN + SYMTAB + DYSYMTAB + DYLD_CHAINED_FIXUPS +
    ///     CODE_SIGNATURE)
    ///
    /// The test hands `apply_relocs` a within-page `_malloc`
    /// address so it can patch the BL displacement without
    /// panicking. That table stays out of `cfg.sym_table`: a name
    /// there is one the caller placed itself, which binds no stub.
    #[test]
    fn libsystem_extern_emits_stubs_section_and_la_ptr_slot() {
        // user `_main` does `stp; bl _malloc; ldp; ret`.
        let main_cf = fn_calls_extern_then_returns("_main", "_malloc");
        let mut sym_table = SymTable::new();
        // _main lands at MachO::IMAGE_BASE + text_file_offset (the
        // layout ignores sym_table, so probe it first). Point
        // `_malloc` at the same fn's epilogue so the BL reaches it;
        // the runtime never executes this
        // binary in this test.
        let probe_cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main_cf.clone()],
            entry: "_main".into(),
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
        };
        let probe_layout = compute_archive_layout(&probe_cfg).expect("probe layout");
        let fake_malloc_vaddr = MachO::IMAGE_BASE
            + u64::from(probe_layout.text_file_offset)
            + (main_cf.bytes.len() as u64 - 4);
        sym_table.insert("_malloc".into(), fake_malloc_vaddr);

        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main_cf.clone()],
            entry: "_main".into(),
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
        };
        let layout = compute_archive_layout(&cfg).expect("layout");
        assert!(!layout.dyld_imports.is_empty(), "dyld_imports populated");
        assert_eq!(layout.stubs_section_size, 12);
        assert_eq!(layout.la_ptr_section_size, 8);

        // Drive emit_binary directly — apply_relocs is happy
        // because the local table covers `_malloc`.
        let isa = IsaOps::of(cfg.format.isa());
        let resolved = apply_macho_relocs(&isa, &cfg.funcs, &layout.fn_vaddrs, &sym_table);
        let merged = merge_archive_indexes(&cfg.image).expect("merge");
        let members = MemberText {
            merged: &merged,
            sym_table: &sym_table,
            data_link_values: &[],
            isa: &isa,
        };
        let bytes = emit_binary(
            (&cfg, &isa),
            &layout,
            &members,
            &resolved,
            &[],
            &Default::default(),
        )
        .expect("emit");

        assert_eq!(
            bytes.len() as u32,
            layout.total_size,
            "emitted size must match layout total"
        );

        // __stubs payload sits at stubs_file_offset, 12 bytes.
        let stubs_off = layout.stubs_file_offset as usize;
        let stubs = &bytes[stubs_off..stubs_off + 12];
        let mut stub_bytes_match = Vec::new();
        crate::macho::write::stubs::write_stubs(
            &mut stub_bytes_match,
            &layout.dyld_imports,
            (layout.stubs_section_vaddr, layout.la_ptr_section_vaddr),
            &isa,
        );
        assert_eq!(stubs, &stub_bytes_match[..]);

        // SD-3 — __la_symbol_ptr slot now carries the
        // dyld_chained_ptr_64_bind encoding (bind=1, ordinal=0,
        // next=0 for single-import chain end). The byte pattern
        // matches `0x8000_0000_0000_0000` LE.
        let slot_off = layout.la_ptr_file_offset as usize;
        let slot = &bytes[slot_off..slot_off + 8];
        let expected_link = 0x8000_0000_0000_0000u64;
        assert_eq!(slot, &expected_link.to_le_bytes());
        assert_eq!(
            layout.la_ptr_slot_values,
            vec![expected_link],
            "la_ptr_slot_values must match the on-disk encoding",
        );

        // Header reflects the SD-3 LC chain: 12 cmds total
        // (PAGEZERO + TEXT + DATA + LINKEDIT segments = 4,
        // plus DYLINKER + LOAD_DYLIB + BUILD_VERSION + LC_MAIN +
        // SYMTAB + DYSYMTAB + DYLD_CHAINED_FIXUPS +
        // CODE_SIGNATURE = 8 → 12 total).
        let ncmds = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        assert_eq!(ncmds, 12);

        // SD-3 — the chained_fixups blob must land exactly at
        // layout.chained_fixups_dataoff and match the buffer the
        // layout cached.
        let cf_off = layout.chained_fixups_dataoff as usize;
        let cf_size = layout.chained_fixups_datasize as usize;
        assert_eq!(
            &bytes[cf_off..cf_off + cf_size],
            &layout.chained_fixups_blob[..]
        );
    }

    /// SD-2b — a user fn referencing a libSystem-resolved extern
    /// (`_malloc`) links successfully against an empty
    /// `cfg.sym_table`: `compute_required_members` routes
    /// `_malloc` into `dyld_imports`, `compute_archive_layout`
    /// allocates a `__stubs` trampoline, and
    /// `link_to_exec_with_archives` funnels that stub vaddr
    /// through `effective_sym_table` so `apply_relocs` patches
    /// the user fn's BL displacement onto the trampoline.
    ///
    /// The patched BL displacement must equal
    /// `stub_vaddr - bl_site_vaddr`, matching what
    /// `patch_branch26` would have written by hand. Exec is NOT
    /// asserted here — the `__la_symbol_ptr` slot is still
    /// zero-init until SD-3 wires `LC_DYLD_CHAINED_FIXUPS`, so
    /// any real run would jump through a null pointer. Link
    /// success + correct patched displacement = SD-2b
    /// acceptance.
    #[test]
    fn libsystem_extern_routes_through_stub_trampoline() {
        let main_cf = fn_calls_extern_then_returns("_main", "_malloc");
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main_cf.clone()],
            entry: "_main".into(),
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
        };
        // SD-2b — link must succeed even though cfg.sym_table is
        // empty. SD-2a's plumbing populates `layout.stub_vaddrs`;
        // SD-2b's effective_sym_table extension forwards those
        // into apply_relocs.
        let bytes = link_to_exec_with_archives(&cfg).expect("link must succeed via stub routing");
        let layout = compute_archive_layout(&cfg).expect("layout");
        assert_eq!(layout.dyld_imports.len(), 1);
        assert!(layout.stub_vaddrs.contains_key("_malloc"));

        // _main lands at vaddr = MachO::IMAGE_BASE + text_file_offset.
        let main_vaddr = MachO::IMAGE_BASE + u64::from(layout.text_file_offset);
        // BL site offset within _main = 4 (after the stp prologue).
        let bl_site_vaddr = main_vaddr + 4;
        let stub_vaddr = layout.stub_vaddrs["_malloc"];
        let expected_disp = stub_vaddr as i64 - bl_site_vaddr as i64;
        // The patched BL instruction sits at file offset
        // text_file_offset + 4. Extract its imm26 and reconstruct
        // the displacement = imm26 << 2.
        let bl_off = layout.text_file_offset as usize + 4;
        let bl_word = u32::from_le_bytes(bytes[bl_off..bl_off + 4].try_into().unwrap());
        let imm26 = (bl_word & 0x03FF_FFFF) as i32;
        // Sign-extend to 32 bits.
        let imm26_se = (imm26 << 6) >> 6;
        let patched_disp = (imm26_se as i64) * 4;
        assert_eq!(
            patched_disp, expected_disp,
            "BL displacement must point at stub trampoline (expected {expected_disp:#X}, got {patched_disp:#X})",
        );
    }

    /// SD-2b — the user fn now refers to a libSystem symbol but
    /// the worklist also pulls archive members; the merged
    /// effective sym table must cover both populations (member
    /// defined_syms and stub_vaddrs) so both reloc kinds resolve.
    #[test]
    fn member_and_libsystem_externs_coexist_in_effective_sym_table() {
        // _main calls archive's `_foo` AND libSystem's `_malloc`.
        let stp_pre: [u8; 4] = [0xFD, 0x7B, 0xBF, 0xA9];
        let bl_placeholder: [u8; 4] = [0x00, 0x00, 0x00, 0x94];
        let ldp_post: [u8; 4] = [0xFD, 0x7B, 0xC1, 0xA8];
        let ret_bytes: [u8; 4] = [0xC0, 0x03, 0x5F, 0xD6];
        let mut bytes = Vec::with_capacity(24);
        bytes.extend_from_slice(&stp_pre); // 0
        bytes.extend_from_slice(&bl_placeholder); // 4 — bl _foo
        bytes.extend_from_slice(&bl_placeholder); // 8 — bl _malloc
        bytes.extend_from_slice(&ldp_post); // 12
        bytes.extend_from_slice(&ret_bytes); // 16
        let main_cf = CompiledFunction {
            name: "_main".into(),
            bytes,
            relocs: vec![
                Reloc {
                    byte_offset: 4,
                    kind: RelocKind::CallSite {
                        target: CallTarget::Extern("_foo".into()),
                    },
                },
                Reloc {
                    byte_offset: 8,
                    kind: RelocKind::CallSite {
                        target: CallTarget::Extern("_malloc".into()),
                    },
                },
            ],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };

        let foo_cf = Arm64::compile_function(&make_ret_const_fn("_foo", 7));
        let archive = build_short_name_archive(
            "a.o",
            &torajs_obj::write_object(std::slice::from_ref(&foo_cf)),
        );
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main_cf],
            entry: "_main".into(),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[archive.as_slice()])
                .unwrap()
                .into(),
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
        };
        let link_bytes =
            link_to_exec_with_archives(&cfg).expect("link must succeed against mixed externs");
        // Sanity — the binary must include the __stubs section
        // (libSystem reference) AND the archive member's __text.
        let layout = compute_archive_layout(&cfg).expect("layout");
        assert_eq!(layout.member_layouts.len(), 1);
        assert!(layout.dyld_imports.contains_key("_malloc"));
        assert_eq!(link_bytes.len() as u32, layout.total_size);
    }

    /// nm sanity check: integrated member's `_foo` shows up in
    /// the binary's symbol table as a defined-extern (type `T`).
    /// macOS arm64 only (requires Xcode's `nm`).
    #[test]
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn nm_reports_integrated_member_symbol() {
        use std::process::Command;

        let foo_cf = Arm64::compile_function(&make_ret_const_fn("_foo", 7));
        let archive = build_short_name_archive(
            "a.o",
            &torajs_obj::write_object(std::slice::from_ref(&foo_cf)),
        );
        let main_cf = fn_calls_extern_then_returns("_main", "_foo");

        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main_cf],
            entry: "_main".into(),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[archive.as_slice()])
                .unwrap()
                .into(),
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
        };
        let bytes = link_to_exec_with_archives(&cfg).unwrap();

        let path = format!("/private/tmp/torajs_link_s7c4nm_{}", std::process::id());
        std::fs::write(&path, &bytes).unwrap();

        let nm_out = match Command::new("/usr/bin/nm").arg(&path).output() {
            Ok(o) => o,
            Err(e) => {
                eprintln!("skip: nm not invokable: {e}");
                let _ = std::fs::remove_file(&path);
                return;
            }
        };
        let stdout = String::from_utf8_lossy(&nm_out.stdout).into_owned();
        let _ = std::fs::remove_file(&path);
        assert!(
            stdout.contains("_main"),
            "nm did not list _main; output:\n{stdout}"
        );
        assert!(
            stdout.contains("_foo"),
            "nm did not list _foo (from archive member); output:\n{stdout}"
        );
    }
}
