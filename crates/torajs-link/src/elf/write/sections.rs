//! The section headers of a written executable: one per segment, the
//! thread-local template's, and the name table's. Only tools read
//! them; the kernel loads by program header.

use torajs_elf::{
    Elf64Shdr, PF_W, PF_X, SHF_ALLOC, SHF_EXECINSTR, SHF_TLS, SHF_WRITE, SHT_NOBITS, SHT_PROGBITS,
};

use super::image::ElfImage;

/// `n` appended to the section name table `names`; its offset there.
pub(super) fn name_in(names: &mut Vec<u8>, n: &str) -> u32 {
    let at = names.len() as u32;
    names.extend_from_slice(n.as_bytes());
    names.push(0);
    at
}

/// One section header per segment (its file bytes, then a `.bss`-like
/// `SHT_NOBITS` tail when `memsz` is larger) and `.tdata` / `.tbss` for
/// the TLS template at file offset `tls_off`, with the section name
/// table so far; the caller adds the sections that follow the segments
/// in the file and `.shstrtab` last.
pub(super) fn section_headers(
    image: &ElfImage,
    offsets: &[u64],
    tls_off: Option<u64>,
) -> (Vec<Elf64Shdr>, Vec<u8>) {
    let mut names = vec![0u8];
    let mut name = |n: &str| name_in(&mut names, n);
    let header = |name, kind, flags, addr, offset, size, addralign| Elf64Shdr {
        name,
        kind,
        flags,
        addr,
        offset,
        size,
        link: 0,
        info: 0,
        addralign,
        entsize: 0,
    };
    let mut out = vec![header(0, 0, 0, 0, 0, 0, 0)];
    for (s, &off) in image.segments.iter().zip(offsets) {
        let flags = SHF_ALLOC
            | if s.flags & PF_W != 0 { SHF_WRITE } else { 0 }
            | if s.flags & PF_X != 0 {
                SHF_EXECINSTR
            } else {
                0
            };
        let filesz = s.bytes.len() as u64;
        if filesz > 0 {
            out.push(header(
                name(s.name),
                SHT_PROGBITS,
                flags,
                s.vaddr,
                off,
                filesz,
                16,
            ));
        }
        if s.memsz > filesz {
            let n = name(if filesz > 0 { ".bss" } else { s.name });
            let (addr, size) = (s.vaddr + filesz, s.memsz - filesz);
            out.push(header(n, SHT_NOBITS, flags, addr, off + filesz, size, 16));
        }
    }
    if let (Some(t), Some(off)) = (image.tls, tls_off) {
        let flags = SHF_ALLOC | SHF_WRITE | SHF_TLS;
        if t.filesz > 0 {
            out.push(header(
                name(".tdata"),
                SHT_PROGBITS,
                flags,
                t.vaddr,
                off,
                t.filesz,
                t.align,
            ));
        }
        if t.memsz > t.filesz {
            let (addr, size) = (t.vaddr + t.filesz, t.memsz - t.filesz);
            out.push(header(
                name(".tbss"),
                SHT_NOBITS,
                flags,
                addr,
                off + t.filesz,
                size,
                t.align,
            ));
        }
    }
    (out, names)
}

/// A header of a section that is not loaded: `kind` at file `offset`.
pub(super) fn file_only(name: u32, kind: u32, offset: usize, size: usize, align: u64) -> Elf64Shdr {
    Elf64Shdr {
        name,
        kind,
        flags: 0,
        addr: 0,
        offset: offset as u64,
        size: size as u64,
        link: 0,
        info: 0,
        addralign: align,
        entsize: 0,
    }
}
