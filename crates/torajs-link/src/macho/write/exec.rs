//! Mach-O `MH_EXECUTE` baseline emit — takes `CompiledFunction`s,
//! computes the static layout, applies relocations, and writes the
//! byte stream. Load commands: PAGEZERO + TEXT + LINKEDIT segments,
//! LC_LOAD_DYLINKER, LC_BUILD_VERSION, LC_MAIN, LC_SYMTAB, LC_DYSYMTAB,
//! LC_CODE_SIGNATURE (ad-hoc, mandatory on macOS 14+). Apple Silicon
//! page size is 16 KiB; `__PAGEZERO` covers the low 4 GiB to trap
//! null derefs. Archive-aware path with dyld bind chain lives in
//! `archive_emit.rs` (built on top of this baseline shape).

use torajs_macho::{
    CPU_SUBTYPE_ARM64_ALL, CPU_TYPE_ARM64, MH_MAGIC_64, MachHeader64, NLIST_64_SIZE, Nlist64,
    S_ATTR_PURE_INSTRUCTIONS, S_ATTR_SOME_INSTRUCTIONS, SECTION_64_SIZE, SEGMENT_COMMAND_64_SIZE,
    SYMTAB_COMMAND_SIZE, SymtabCommand, VM_PROT_EXECUTE, VM_PROT_READ,
};
use torajs_obj::{Section64, SegmentCommand64, StringTable};

use super::lc::{
    BUILD_VERSION_CMDSIZE, LOAD_DYLINKER_CMDSIZE, write_build_version, write_code_signature,
    write_dysymtab, write_lc_main, write_load_dylinker,
};
use super::sign::{adhoc_codesign_blob_size, build_adhoc_codesign_blob};
use crate::archive_link::round_up_to;
use crate::format::{MachO, ObjectFormat};
use crate::isa_arm64::TEXT_FN_ALIGN;
use crate::link_config::LinkConfig;
use crate::resolve::apply_macho_relocs;
use crate::text_payload::{place_text, text_slot};
use torajs_macho::{
    DYSYMTAB_CMDSIZE, LINKEDIT_DATA_CMDSIZE, MAIN_CMDSIZE, MH_DYLDLINK, MH_EXECUTE, MH_NOUNDEFS,
    MH_PIE, MH_TWOLEVEL,
};

pub use super::exec_layout::ExecLayout;

/// The load commands' total size, known up front so the `__text`
/// payload's start is.
const SIZEOFCMDS: u32 = (SEGMENT_COMMAND_64_SIZE * 3) // PAGEZERO + TEXT (with 1 section) + LINKEDIT
    + SECTION_64_SIZE                          // __text section under __TEXT
    + LOAD_DYLINKER_CMDSIZE
    + BUILD_VERSION_CMDSIZE
    + MAIN_CMDSIZE
    + SYMTAB_COMMAND_SIZE
    + DYSYMTAB_CMDSIZE
    + LINKEDIT_DATA_CMDSIZE; // LC_CODE_SIGNATURE

/// Compute the file + virtual layout for a `LinkConfig` ahead of
/// any bytes being emitted. Pure function; trivial to unit-test
/// against expected layout values.
pub fn compute_layout<F: ObjectFormat>(cfg: &LinkConfig<F>) -> ExecLayout {
    let n_funcs = cfg.funcs.len() as u32;
    let header_plus_lc = (MachHeader64::SIZE as u32) + SIZEOFCMDS;

    // `__text` packs right after the load commands, fetch-line aligned —
    // the whole `__TEXT` segment maps r-x, header included, so a
    // page boundary here only wasted file bytes (r498; mirrors the
    // archive path in `archive_layout_text.rs`).
    let text_file_offset = round_up_to(u64::from(header_plus_lc), u64::from(TEXT_FN_ALIGN)) as u32;

    // Each fn's section-relative offset for the vaddr table.
    let placement = place_text(
        cfg.funcs.iter().map(text_slot),
        &[],
        0,
        (text_file_offset, &cfg.user_loops),
    );
    let (fn_offsets_in_text, text_size) = (placement.user, placement.size);

    // `__TEXT` segment vmsize is page-aligned and covers
    // mach_header + load commands + __text payload + slack to
    // the next page boundary.
    let text_segment_filesize_unrounded = u64::from(text_file_offset) + u64::from(text_size);
    let text_vmsize = round_up_to(text_segment_filesize_unrounded, F::PAGE);

    // `__LINKEDIT` follows directly after `__TEXT` in vmaddr and
    // file order. symtab + strtab live inside.
    let linkedit_file_offset = text_vmsize as u32;
    let linkedit_vmaddr = F::IMAGE_BASE + text_vmsize;

    let symoff = linkedit_file_offset;
    let nlist_size = n_funcs * NLIST_64_SIZE;
    let stroff = symoff + nlist_size;

    // String table: "\0" sentinel + every defined-function name
    // NUL-terminated.
    let mut strsize: u32 = 1;
    for f in &cfg.funcs {
        strsize += f.name.len() as u32 + 1;
    }
    // Codesign blob sits after symtab + strtab inside __LINKEDIT.
    // `code_limit` covers every byte up to (but not including) the
    // signature blob itself — that's the offset we hash.
    let codesign_dataoff = stroff + strsize;
    let codesign_datasize = adhoc_codesign_blob_size(codesign_dataoff, &cfg.codesign_ident);

    let linkedit_data_size = nlist_size + strsize + codesign_datasize;
    let linkedit_vmsize = round_up_to(u64::from(linkedit_data_size), F::PAGE);
    let total_size = linkedit_file_offset + linkedit_data_size;

    // Each function's final vaddr = text_vmaddr + section start
    // within __TEXT (file offset relative to segment start, which
    // is also the in-segment vmaddr offset because fileoff and
    // vmaddr both originate at 0 for __TEXT).
    let text_vmaddr = F::IMAGE_BASE;
    let fn_vaddrs: Vec<u64> = fn_offsets_in_text
        .iter()
        .map(|off| text_vmaddr + u64::from(text_file_offset) + u64::from(*off))
        .collect();

    // Entry point file offset — find the entry symbol in funcs.
    let entry_idx = cfg
        .funcs
        .iter()
        .position(|f| f.name == cfg.entry)
        .unwrap_or_else(|| panic!("entry symbol {:?} not in LinkConfig.funcs", cfg.entry));
    let entry_file_offset = text_file_offset + fn_offsets_in_text[entry_idx];

    ExecLayout {
        text_file_offset,
        text_size,
        text_vmaddr,
        text_vmsize,
        linkedit_file_offset,
        linkedit_vmaddr,
        linkedit_vmsize,
        symoff,
        stroff,
        total_size,
        nsyms: n_funcs,
        strsize,
        entry_file_offset,
        fn_vaddrs,
        codesign_dataoff,
        codesign_datasize,
    }
}

/// Link a `LinkConfig` into a Mach-O `MH_EXECUTE` byte stream
/// signed with an in-house ad-hoc code signature.
///
/// Caller responsibility:
///   * `cfg.entry` must match one of `cfg.funcs[i].name`.
///   * Function names that the codegen will reference via
///     `CallTarget::Extern` / `Page21` / etc. that aren't defined
///     functions must be supplied in `cfg.sym_table` with their
///     final virtual addresses.
///
/// Output: a complete runnable Mach-O `MH_EXECUTE` image. 9 load
/// commands (3 LC_SEGMENT_64 + LC_LOAD_DYLINKER + LC_BUILD_VERSION +
/// LC_MAIN + LC_SYMTAB + LC_DYSYMTAB + LC_CODE_SIGNATURE).
/// macOS 14+ kernel + dyld accept the binary directly — no
/// external `codesign` tool needed.
pub fn link_to_exec<F: ObjectFormat>(cfg: &LinkConfig<F>) -> Vec<u8> {
    let layout = compute_layout(cfg);

    // Resolve relocations now that we know every function's final
    // virtual address. `apply_relocs` clones the input bytes and
    // patches them in place against `fn_vaddrs`.
    let resolved = apply_macho_relocs(&cfg.funcs, &layout.fn_vaddrs, &cfg.sym_table);

    // Build the load commands.
    let header = MachHeader64 {
        magic: MH_MAGIC_64,
        cputype: CPU_TYPE_ARM64,
        cpusubtype: CPU_SUBTYPE_ARM64_ALL,
        filetype: MH_EXECUTE,
        ncmds: 9,
        sizeofcmds: SIZEOFCMDS,
        flags: MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE,
        reserved: 0,
    };

    let pagezero = SegmentCommand64 {
        segname: "__PAGEZERO".into(),
        vmaddr: 0,
        vmsize: MachO::PAGEZERO_VMSIZE,
        fileoff: 0,
        filesize: 0,
        maxprot: 0,
        initprot: 0,
        flags: 0,
        sections: Vec::new(),
    };

    let text_section = Section64 {
        sectname: "__text".into(),
        segname: "__TEXT".into(),
        addr: layout.text_vmaddr + u64::from(layout.text_file_offset),
        size: u64::from(layout.text_size),
        offset: layout.text_file_offset,
        align_log2: TEXT_FN_ALIGN.trailing_zeros(),
        reloff: 0,
        nreloc: 0,
        flags: S_ATTR_PURE_INSTRUCTIONS | S_ATTR_SOME_INSTRUCTIONS,
        reserved1: 0,
        reserved2: 0,
        reserved3: 0,
    };
    let text_segment = SegmentCommand64 {
        segname: "__TEXT".into(),
        vmaddr: layout.text_vmaddr,
        vmsize: layout.text_vmsize,
        fileoff: 0,
        filesize: layout.text_vmsize,
        maxprot: VM_PROT_READ | VM_PROT_EXECUTE,
        initprot: VM_PROT_READ | VM_PROT_EXECUTE,
        flags: 0,
        sections: vec![text_section],
    };

    let linkedit_data_size = u64::from(layout.nsyms) * u64::from(NLIST_64_SIZE)
        + u64::from(layout.strsize)
        + u64::from(layout.codesign_datasize);
    let linkedit_segment = SegmentCommand64 {
        segname: "__LINKEDIT".into(),
        vmaddr: layout.linkedit_vmaddr,
        vmsize: layout.linkedit_vmsize,
        fileoff: u64::from(layout.linkedit_file_offset),
        filesize: linkedit_data_size,
        maxprot: VM_PROT_READ,
        initprot: VM_PROT_READ,
        flags: 0,
        sections: Vec::new(),
    };

    let symtab_cmd = SymtabCommand {
        symoff: layout.symoff,
        nsyms: layout.nsyms,
        stroff: layout.stroff,
        strsize: layout.strsize,
    };

    // Allocate the output buffer and emit each region in order.
    let mut buf: Vec<u8> = Vec::with_capacity(layout.total_size as usize);

    buf.extend_from_slice(&header.to_bytes());

    pagezero.write_to(&mut buf);
    text_segment.write_to(&mut buf);
    linkedit_segment.write_to(&mut buf);
    write_load_dylinker(&mut buf);
    write_build_version(&mut buf);
    write_lc_main(&mut buf, u64::from(layout.entry_file_offset));
    buf.extend_from_slice(&symtab_cmd.to_bytes());
    write_dysymtab(&mut buf, 0, layout.nsyms);
    write_code_signature(&mut buf, layout.codesign_dataoff, layout.codesign_datasize);

    debug_assert_eq!(
        (buf.len() as u32) - (MachHeader64::SIZE as u32),
        header.sizeofcmds,
        "emitted load commands must match sizeofcmds"
    );

    // Pad to first page boundary.
    pad_to(&mut buf, layout.text_file_offset as usize);

    // `__text` payload — concat the resolved (patched) bytes.
    for (r, &vaddr) in resolved.iter().zip(&layout.fn_vaddrs) {
        pad_to(&mut buf, (vaddr - layout.text_vmaddr) as usize);
        buf.extend_from_slice(&r.bytes);
    }

    // Pad to __LINKEDIT page boundary.
    pad_to(&mut buf, layout.linkedit_file_offset as usize);

    // nlist + strtab. `n_value` carries the final virtual
    // address of the defined symbol so dyld + `nm` can both
    // resolve symbol → address without walking the section
    // table.
    let mut strtab = StringTable::new();
    let mut strx_per_fn: Vec<u32> = Vec::with_capacity(cfg.funcs.len());
    for f in &cfg.funcs {
        strx_per_fn.push(strtab.add(&f.name));
    }
    for (i, _f) in cfg.funcs.iter().enumerate() {
        let nlist = Nlist64::defined_extern(strx_per_fn[i], 1, layout.fn_vaddrs[i]);
        buf.extend_from_slice(&nlist.to_bytes());
    }
    buf.extend_from_slice(strtab.as_bytes());

    // At this point `buf` covers every byte of the binary up to —
    // but not including — the codesign blob. That's exactly the
    // `code_limit` region the SHA-256 page hashes cover.
    debug_assert_eq!(buf.len() as u32, layout.codesign_dataoff);
    let blob = build_adhoc_codesign_blob(&buf, &cfg.codesign_ident);
    debug_assert_eq!(blob.len() as u32, layout.codesign_datasize);
    buf.extend_from_slice(&blob);

    debug_assert_eq!(
        buf.len() as u32,
        layout.total_size,
        "emitted file size must match computed layout total"
    );

    buf
}

fn pad_to(buf: &mut Vec<u8>, target_len: usize) {
    if buf.len() < target_len {
        buf.resize(target_len, 0);
    }
    debug_assert_eq!(buf.len(), target_len, "buf grew past target_len");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolve::SymTable;
    use torajs_codegen::compile_function;
    use torajs_codegen::isa::Arm64;
    use torajs_core::ssa::{
        BinOp, Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId,
        ValueInfo,
    };

    /// `fn _main() -> i64 { 42 + 0 }` — the canonical S6
    /// acceptance fixture, used here as a layout / emit driver.
    /// Compiles to a 4-instruction sequence = 16 bytes.
    fn build_main_returns_42() -> Function {
        let v0 = ValueId(0);
        Function {
            name: "_main".into(),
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
                    kind: InstKind::BinOp(BinOp::Add, Operand::ConstI64(42), Operand::ConstI64(0)),
                    origin: None,
                }],
                term: Terminator::Ret(Some(Operand::Value(v0))),
            }],
            current_origin: None,
        }
    }

    #[test]
    fn compute_layout_pin_known_offsets() {
        let main = compile_function::<Arm64>(&build_main_returns_42());
        let cfg = LinkConfig {
            format: crate::format::MachO,
            user_loops: Default::default(),
            funcs: vec![main],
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
        let layout = compute_layout(&cfg);

        // header (32) + 3 LC_SEGMENT_64 (72*3 = 216) + 1 section (80) +
        // LC_LOAD_DYLINKER (32) + LC_BUILD_VERSION (24) + LC_MAIN (24) +
        // LC_SYMTAB (24) + LC_DYSYMTAB (80) + LC_CODE_SIGNATURE (16) = 528.
        // `__text` packs right after, on the next 64-byte boundary.
        assert_eq!(layout.text_file_offset, 576);

        // __text payload = the compiled `_main` body. Pinning a byte
        // count here couples this layout test to codegen instruction
        // selection (it broke when const-folding shortened `42 + 0`
        // from 16 to 12 bytes) — pin the layout invariant instead.
        assert_eq!(layout.text_size, cfg.funcs[0].bytes.len() as u32);

        // __TEXT vmsize = round_up(576 + text_size, 0x4000) = 0x4000
        // (payload is a handful of instructions, far below one page).
        assert_eq!(layout.text_vmsize, 0x4000);

        // __LINKEDIT lands at the first page boundary.
        assert_eq!(layout.linkedit_file_offset, 0x4000);
        assert_eq!(layout.linkedit_vmaddr, MachO::IMAGE_BASE + 0x4000);

        // 1 sym × 16 byte + strtab ("\0" + "_main\0" = 7 byte) = 23 byte
        // → __LINKEDIT vmsize page-rounded = 0x4000.
        assert_eq!(layout.nsyms, 1);
        assert_eq!(layout.strsize, 7);
        assert_eq!(layout.linkedit_vmsize, 0x4000);

        // _main vaddr = MachO::IMAGE_BASE + 576 (text starts on the
        // first 64-byte boundary past the load commands).
        assert_eq!(layout.fn_vaddrs.len(), 1);
        assert_eq!(layout.fn_vaddrs[0], MachO::IMAGE_BASE + 576);
        assert_eq!(layout.entry_file_offset, 576);

        // Total file size = linkedit_file_offset + nlist + strtab +
        // codesign blob. Codesign blob = SB(12) + index(8) + CD
        // header(48) + ident "tora\0"(5) + ceil(code_limit/4096)
        // *32. code_limit = stroff + strsize = 0x4010 + 7 = 0x4017
        // = 16407 → 5 code slots → blob 73 + 160 = 233.
        assert_eq!(layout.codesign_dataoff, 0x4000 + 16 + 7);
        assert_eq!(layout.codesign_datasize, 233);
        assert_eq!(layout.total_size, 0x4000 + 16 + 7 + 233);
    }

    #[test]
    fn link_to_exec_produces_expected_total_size() {
        let main = compile_function::<Arm64>(&build_main_returns_42());
        let cfg = LinkConfig {
            format: crate::format::MachO,
            user_loops: Default::default(),
            funcs: vec![main],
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
        let bytes = link_to_exec(&cfg);
        let layout = compute_layout(&cfg);
        assert_eq!(bytes.len() as u32, layout.total_size);
    }

    #[test]
    fn link_to_exec_header_filetype_is_execute() {
        let main = compile_function::<Arm64>(&build_main_returns_42());
        let cfg = LinkConfig {
            format: crate::format::MachO,
            user_loops: Default::default(),
            funcs: vec![main],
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
        let bytes = link_to_exec(&cfg);
        // mach_header_64.filetype @ offset 12..16
        let filetype = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        assert_eq!(filetype, MH_EXECUTE);

        // ncmds @ 16..20 = 9 (8 + LC_CODE_SIGNATURE)
        let ncmds = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
        assert_eq!(ncmds, 9);

        // flags @ 24..28 = MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE
        let flags = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
        assert_eq!(flags, MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL | MH_PIE);
    }

    #[test]
    fn link_to_exec_text_payload_lands_at_text_file_offset() {
        let main = compile_function::<Arm64>(&build_main_returns_42());
        let cfg = LinkConfig {
            format: crate::format::MachO,
            user_loops: Default::default(),
            funcs: vec![main.clone()],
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
        let bytes = link_to_exec(&cfg);
        let layout = compute_layout(&cfg);
        // The bytes at text_file_offset should match the compiled
        // `_main` body (length follows codegen output).
        let off = layout.text_file_offset as usize;
        assert_eq!(&bytes[off..off + main.bytes.len()], &main.bytes[..]);
    }

    /// Host `otool -hlv` must accept the emitted binary and
    /// report the layout we computed. Gated to macOS arm64 hosts
    /// since `otool` is Xcode-bundled.
    #[test]
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn otool_accepts_emitted_minimal_executable() {
        use std::process::Command;

        let main = compile_function::<Arm64>(&build_main_returns_42());
        let cfg = LinkConfig {
            format: crate::format::MachO,
            user_loops: Default::default(),
            funcs: vec![main],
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
        let bytes = link_to_exec(&cfg);

        let path = format!("/private/tmp/torajs_link_s3_{}", std::process::id());
        std::fs::write(&path, &bytes).expect("write exec");

        let output = match Command::new("/usr/bin/otool")
            .args(["-hlv", &path])
            .output()
        {
            Ok(o) => o,
            Err(e) => {
                eprintln!("skip: otool not invokable: {e}");
                let _ = std::fs::remove_file(&path);
                return;
            }
        };
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let _ = std::fs::remove_file(&path);

        assert!(
            output.status.success(),
            "otool failed (exit {:?})\n--- stderr ---\n{stderr}\n--- stdout ---\n{stdout}",
            output.status.code()
        );

        // `otool -hlv` prints header + load command structure but
        // not the contents of LC_SYMTAB. Verify the structural
        // markers here; symbol-table contents go through `nm`
        // below.
        for needle in [
            "MH_MAGIC_64",
            "ARM64",
            "EXECUTE",
            "__PAGEZERO",
            "__TEXT",
            "__text",
            "__LINKEDIT",
            "LC_LOAD_DYLINKER",
            "/usr/lib/dyld",
            "LC_BUILD_VERSION",
            "LC_MAIN",
            "LC_SYMTAB",
            "LC_DYSYMTAB",
            "minos 14.0",
        ] {
            assert!(
                stdout.contains(needle),
                "otool output missing {needle:?}; full output:\n{stdout}"
            );
        }

        // Re-write the file (the previous `remove_file` ran) so
        // `nm` can read it.
        std::fs::write(&path, &bytes).expect("rewrite exec");
        let nm_out = match Command::new("/usr/bin/nm").arg(&path).output() {
            Ok(o) => o,
            Err(e) => {
                eprintln!("skip: nm not invokable: {e}");
                let _ = std::fs::remove_file(&path);
                return;
            }
        };
        let nm_stdout = String::from_utf8_lossy(&nm_out.stdout).into_owned();
        let _ = std::fs::remove_file(&path);

        assert!(
            nm_out.status.success(),
            "nm failed: {}",
            String::from_utf8_lossy(&nm_out.stderr)
        );
        // `_main` is a defined external symbol — `nm` prints it
        // with type `T` (text segment, external).
        assert!(
            nm_stdout.contains("_main"),
            "nm did not list _main; output:\n{nm_stdout}"
        );
        assert!(
            nm_stdout.contains(" T "),
            "_main expected type T (text/external); nm output:\n{nm_stdout}"
        );
    }

    /// S6 end-to-end acceptance — emit the binary for
    /// `fn _main() -> i64 { 42 }` *with the in-house ad-hoc
    /// codesignature already embedded by `link_to_exec`*, chmod
    /// +x, exec it, and verify the process exits with status 42.
    ///
    /// macOS 14+ refuses to load unsigned arm64 binaries: an
    /// unsigned image is killed by SIGKILL before `main` even
    /// runs (exit code 137). This test catches both flavors of
    /// failure — wrong layout (kernel/dyld refuses the load
    /// command set or vmaddr layout) and wrong signature (kernel
    /// kills before main runs because the page hashes don't
    /// match). The fact that the test passes means torajs-link's
    /// in-house SHA-256 + CodeDirectory blob writer produces a
    /// signature byte-compatible with macOS's kernel codesign
    /// verifier.
    ///
    /// No external `codesign` invocation — the entire ad-hoc CMS
    /// signature blob is computed by `sign::build_adhoc_codesign_blob`
    /// at link time. The torajs build pipeline now has zero
    /// external toolchain dependencies.
    ///
    /// Gated to macOS arm64; non-Apple-Silicon hosts skip.
    #[test]
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    fn end_to_end_run_returns_42_with_self_research_codesign() {
        use std::os::unix::fs::PermissionsExt;
        use std::process::Command;

        let main = compile_function::<Arm64>(&build_main_returns_42());
        let cfg = LinkConfig {
            format: crate::format::MachO,
            user_loops: Default::default(),
            funcs: vec![main],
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
        let bytes = link_to_exec(&cfg);

        let path = format!("/private/tmp/torajs_link_e2e_{}", std::process::id());
        std::fs::write(&path, &bytes).expect("write binary");
        let mut perms = std::fs::metadata(&path).expect("stat").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).expect("chmod +x");

        let run = Command::new(&path).output().expect("exec emitted binary");
        let exit = run.status.code();
        let _ = std::fs::remove_file(&path);

        assert_eq!(
            exit,
            Some(42),
            "binary did not exit 42 — stdout={:?} stderr={:?}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
    }
}
