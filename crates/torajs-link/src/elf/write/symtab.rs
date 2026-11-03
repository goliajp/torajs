//! The static symbol table of a written executable (`.symtab` with its
//! `.strtab`), for a debugger and for turning a backtrace's addresses
//! into names. The kernel never reads it; an image without symbols
//! gets neither section.

use torajs_elf::{
    Elf64Shdr, Elf64Sym, SHF_ALLOC, SHF_TLS, SHN_ABS, STB_GLOBAL, STB_LOCAL, STT_TLS,
};

use super::image::TlsTemplate;

/// One row of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfSym {
    pub name: Vec<u8>,
    /// Where it lives; for a thread-local, where its initial value
    /// lies in the template.
    pub vaddr: u64,
    pub size: u64,
    /// `STT_FUNC`, `STT_OBJECT`, `STT_TLS`.
    pub kind: u8,
    pub global: bool,
}

/// The table's rows and its string table; the null row first, then
/// every local, then every global, as `sh_info` (the first global's
/// row) requires. A row's section is the allocated section header in
/// `shdrs` that holds its address, the thread-local ones for a
/// thread-local; `SHN_ABS` when none does.
pub(super) fn encode(
    syms: &[ElfSym],
    shdrs: &[Elf64Shdr],
    tls: Option<TlsTemplate>,
) -> (Vec<u8>, Vec<u8>, u32) {
    let mut strings = vec![0u8];
    let mut rows = Elf64Sym {
        name: 0,
        info: 0,
        other: 0,
        shndx: 0,
        value: 0,
        size: 0,
    }
    .to_bytes()
    .to_vec();
    let locals = syms.iter().filter(|s| !s.global);
    let globals = syms.iter().filter(|s| s.global);
    let n_locals = 1 + locals.clone().count() as u32;
    for s in locals.chain(globals) {
        let is_tls = s.kind == STT_TLS;
        let shndx = shdrs
            .iter()
            .position(|h| {
                h.flags & SHF_ALLOC != 0
                    && (h.flags & SHF_TLS != 0) == is_tls
                    && h.addr <= s.vaddr
                    && s.vaddr < h.addr + h.size.max(1)
            })
            .map_or(SHN_ABS, |i| i as u16);
        let value = match (is_tls, tls) {
            (true, Some(t)) => s.vaddr - t.vaddr,
            _ => s.vaddr,
        };
        let name = strings.len() as u32;
        strings.extend_from_slice(&s.name);
        strings.push(0);
        let bind = if s.global { STB_GLOBAL } else { STB_LOCAL };
        let row = Elf64Sym {
            name,
            info: Elf64Sym::info_of(bind, s.kind),
            other: 0,
            shndx,
            value,
            size: s.size,
        };
        rows.extend_from_slice(&row.to_bytes());
    }
    (rows, strings, n_locals)
}

#[cfg(test)]
mod tests {
    use torajs_elf::{
        Elf64Ehdr, Elf64Shdr, Elf64Sym, PF_R, PF_W, PF_X, SHT_SYMTAB, STB_GLOBAL, STB_LOCAL,
        STT_FUNC, STT_OBJECT, STT_TLS,
    };

    use super::ElfSym;
    use crate::elf::write::image::{ElfImage, Segment, TlsTemplate, write_elf};
    use crate::format::{Elf64, ObjectFormat};

    fn sym(name: &str, vaddr: u64, kind: u8, global: bool) -> ElfSym {
        ElfSym {
            name: name.as_bytes().to_vec(),
            vaddr,
            size: 4,
            kind,
            global,
        }
    }

    #[test]
    fn rows_name_their_section_locals_first() {
        let base = Elf64::IMAGE_BASE;
        let data = base + Elf64::PAGE + 0x200;
        let image = ElfImage {
            machine: torajs_elf::EM_AARCH64,
            entry: base + 0x1f0,
            segments: vec![
                Segment {
                    name: ".text",
                    vaddr: base,
                    bytes: vec![0; 0x200],
                    memsz: 0x200,
                    flags: PF_R | PF_X,
                },
                Segment {
                    name: ".data",
                    vaddr: data,
                    bytes: vec![0; 0x40],
                    memsz: 0x100,
                    flags: PF_R | PF_W,
                },
            ],
            tls: Some(TlsTemplate {
                vaddr: data + 0x10,
                filesz: 0x10,
                memsz: 0x30,
                align: 8,
            }),
            symbols: vec![
                sym("main", base + 0x1f0, STT_FUNC, true),
                sym("helper", base + 0x1f8, STT_FUNC, false),
                sym("table", data + 0x80, STT_OBJECT, true),
                sym("slot", data + 0x18, STT_TLS, false),
            ],
        };
        let bytes = write_elf(&image).unwrap();
        let eh = Elf64Ehdr::parse(&bytes).unwrap();
        let shdrs: Vec<Elf64Shdr> = (0..usize::from(eh.shnum))
            .map(|i| Elf64Shdr::parse(&bytes[eh.shoff as usize + i * 64..]).unwrap())
            .collect();
        let table = shdrs.iter().find(|h| h.kind == SHT_SYMTAB).unwrap();
        let strings = &shdrs[table.link as usize];
        assert_eq!((table.entsize, table.info, table.size), (24, 3, 5 * 24));
        let row = |i: usize| Elf64Sym::parse(&bytes[table.offset as usize + i * 24..]).unwrap();
        let name = |s: Elf64Sym| {
            let at = (strings.offset + u64::from(s.name)) as usize;
            let end = bytes[at..].iter().position(|&b| b == 0).unwrap();
            String::from_utf8(bytes[at..at + end].to_vec()).unwrap()
        };
        let got: Vec<(String, u8, u8, u16, u64)> = (1..5)
            .map(|i| {
                let s = row(i);
                (name(s), s.bind(), s.kind(), s.shndx, s.value)
            })
            .collect();
        // sections: null, .text, .data, .bss, .tdata, .tbss, ...
        assert_eq!(
            got,
            [
                ("helper".into(), STB_LOCAL, STT_FUNC, 1, base + 0x1f8),
                ("slot".into(), STB_LOCAL, STT_TLS, 4, 8),
                ("main".into(), STB_GLOBAL, STT_FUNC, 1, base + 0x1f0),
                ("table".into(), STB_GLOBAL, STT_OBJECT, 3, data + 0x80),
            ]
        );
    }
}
