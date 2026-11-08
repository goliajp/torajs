//! The Mach-O `MH_EXECUTE` a link of no archives writes, emitted
//! straight from [`compute_layout`]: the baseline the archive-aware
//! link must match byte for byte when it is handed no archives.

use torajs_macho::{
    MH_DYLDLINK, MH_EXECUTE, MH_MAGIC_64, MH_NOUNDEFS, MH_PIE, MH_TWOLEVEL, MachHeader64,
    NLIST_64_SIZE, Nlist64, S_ATTR_PURE_INSTRUCTIONS, S_ATTR_SOME_INSTRUCTIONS, SymtabCommand,
    VM_PROT_EXECUTE, VM_PROT_READ,
};
use torajs_obj::{Section64, SegmentCommand64, StringTable};

use super::archive_emit::pad_to;
use super::exec::{SIZEOFCMDS, compute_layout};
use super::lc::{
    write_build_version, write_code_signature, write_dysymtab, write_lc_main, write_load_dylinker,
};
use super::sign::build_adhoc_codesign_blob;
use crate::format::{MachO, ObjectFormat};
use crate::isa_ops::IsaOps;
use crate::isa_relocs::{ForeignReloc, check_relocs};
use crate::link_config::LinkConfig;
use crate::resolve::apply_macho_relocs;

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
pub(crate) fn link_to_exec(cfg: &LinkConfig<MachO>) -> Result<Vec<u8>, ForeignReloc> {
    check_relocs(cfg.format.isa(), &cfg.funcs)?;
    let layout = compute_layout(cfg);
    let isa = IsaOps::of(cfg.format.isa());
    let resolved = apply_macho_relocs(&isa, &cfg.funcs, &layout.fn_vaddrs, &cfg.sym_table);

    // Build the load commands.
    let header = MachHeader64 {
        magic: MH_MAGIC_64,
        cputype: cfg.format.cpu.cputype(),
        cpusubtype: cfg.format.cpu.cpusubtype(),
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
        align_log2: isa.fn_align.trailing_zeros(),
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

    Ok(buf)
}
