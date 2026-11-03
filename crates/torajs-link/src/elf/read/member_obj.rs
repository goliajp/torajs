//! An AArch64 or x86-64 ELF64 relocatable object read out of a runtime
//! archive member: its sections, symbol table and `SHT_RELA` relocations.
//!
//! The runtime is built with `-Z tls-model=local-exec` for an ELF
//! target, so a thread-local is reached through local-exec relocations
//! only. Any other TLS model would need a relaxation this linker does
//! not do; reading one is an error that names the member.

use torajs_elf::{
    EM_AARCH64, EM_X86_64, ET_REL, Elf64Ehdr, Elf64Rela, Elf64Shdr, Elf64Sym, ParseError, SHN_ABS,
    SHN_COMMON, SHN_LORESERVE, SHN_UNDEF, SHN_XINDEX, SHT_REL, SHT_RELA, SHT_SYMTAB,
    SHT_SYMTAB_SHNDX, TlsModel, tls_model, x86_64_tls_model,
};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::member_name::MemberName;

/// Why a member is not an object this reader takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElfMemberError {
    /// The ELF header or a table record does not decode.
    Parse(ParseError),
    /// Not `ET_REL` for `EM_AARCH64` or `EM_X86_64`.
    UnsupportedObject { kind: u16, machine: u16 },
    /// A table (`what`) runs past the end of the member, or is not a
    /// whole number of its records.
    Truncated { what: &'static str },
    /// A section index that names no section header.
    NoSection { index: u32 },
    /// The object carries `SHT_REL` relocations, which have no addend
    /// field; compilers emit `SHT_RELA` on AArch64.
    RelWithoutAddend { section: u32 },
    /// A relocation of a TLS model other than local exec.
    UnsupportedTls {
        member: String,
        section: u32,
        offset: u64,
        r_type: u32,
        model: TlsModel,
    },
    /// A relocation type the link does not patch, or one whose
    /// offset does not fit a section the link lays out.
    UnsupportedReloc {
        member: String,
        section: u32,
        offset: u64,
        r_type: u32,
    },
    /// Symbol row `index` is defined in a reserved section index the
    /// link does not place.
    ReservedSymbolSection { index: u32, shndx: u16 },
}

/// The instruction set an object's relocation types are numbered for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElfMachine {
    Aarch64,
    X86_64,
}

impl ElfMachine {
    /// The `e_machine` value naming it.
    pub const fn e_machine(self) -> u16 {
        match self {
            ElfMachine::Aarch64 => EM_AARCH64,
            ElfMachine::X86_64 => EM_X86_64,
        }
    }
}

/// One section header, with its name resolved.
#[derive(Debug, Clone, Copy)]
pub struct ElfSection<'a> {
    pub index: u32,
    pub name: &'a [u8],
    pub header: Elf64Shdr,
}

/// Where a symbol is defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymSection {
    Undefined,
    Absolute,
    Common,
    /// A section index, through `SHT_SYMTAB_SHNDX` when it does not
    /// fit the row's 16 bits.
    Index(u32),
    /// Another reserved value of `st_shndx`.
    Reserved(u16),
}

/// One symbol table row with its name and defining section resolved.
#[derive(Debug, Clone, Copy)]
pub struct ElfSymbol<'a> {
    pub name: &'a [u8],
    pub sym: Elf64Sym,
    pub section: SymSection,
}

/// One relocation with the section it patches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElfReloc {
    /// Index of the section the relocation applies to.
    pub target: u32,
    pub rela: Elf64Rela,
}

/// An ELF member object, headers decoded, payloads borrowed.
#[derive(Debug)]
pub struct ElfMemberObj<'a> {
    pub name: MemberName<'a>,
    pub machine: ElfMachine,
    data: &'a [u8],
    sections: Vec<ElfSection<'a>>,
    symtab: Option<usize>,
}

impl<'a> ElfMemberObj<'a> {
    /// Decode `member`'s ELF header and section header table.
    pub fn parse(member: ArMember<'a>) -> Result<Self, ElfMemberError> {
        let data = member.data;
        let eh = Elf64Ehdr::parse(data).map_err(ElfMemberError::Parse)?;
        let machine = match (eh.kind, eh.machine) {
            (ET_REL, EM_AARCH64) => ElfMachine::Aarch64,
            (ET_REL, EM_X86_64) => ElfMachine::X86_64,
            (kind, machine) => return Err(ElfMemberError::UnsupportedObject { kind, machine }),
        };
        let shdr = |i: usize| {
            let at = (eh.shoff as usize).checked_add(i * Elf64Shdr::SIZE)?;
            Elf64Shdr::parse(data.get(at..)?).ok()
        };
        let truncated = ElfMemberError::Truncated {
            what: "section headers",
        };
        // section 0 carries the count and the name-table index when the
        // header fields cannot hold them
        let zero = shdr(0).ok_or(truncated.clone())?;
        let count = if eh.shnum == 0 {
            zero.size as usize
        } else {
            usize::from(eh.shnum)
        };
        let names_at = if eh.shstrndx == SHN_XINDEX {
            zero.link as usize
        } else {
            usize::from(eh.shstrndx)
        };
        let headers: Vec<Elf64Shdr> = (0..count)
            .map(shdr)
            .collect::<Option<_>>()
            .ok_or(truncated)?;
        let names = headers
            .get(names_at)
            .and_then(|h| payload_of(data, h))
            .ok_or(ElfMemberError::Truncated {
                what: "section names",
            })?;
        let sections = headers
            .iter()
            .enumerate()
            .map(|(i, h)| {
                Ok(ElfSection {
                    index: i as u32,
                    name: c_str_at(names, h.name, "section names")?,
                    header: *h,
                })
            })
            .collect::<Result<_, _>>()?;
        let symtab = headers.iter().position(|h| h.kind == SHT_SYMTAB);
        Ok(Self {
            name: member.name,
            machine,
            data,
            sections,
            symtab,
        })
    }

    /// Every section, section 0 included, in header order.
    pub fn sections(&self) -> &[ElfSection<'a>] {
        &self.sections
    }

    /// The file bytes of section `index`; empty for one without any
    /// (`SHT_NOBITS`, `SHT_NULL`).
    pub fn payload(&self, index: u32) -> Result<&'a [u8], ElfMemberError> {
        let s = self
            .sections
            .get(index as usize)
            .ok_or(ElfMemberError::NoSection { index })?;
        payload_of(self.data, &s.header).ok_or(ElfMemberError::Truncated {
            what: "section payload",
        })
    }

    /// Every symbol table row after the null row at index 0, in table
    /// order; empty when the object has no symbol table.
    pub fn symbols(&self) -> Result<Vec<ElfSymbol<'a>>, ElfMemberError> {
        let Some(at) = self.symtab else {
            return Ok(Vec::new());
        };
        let table = &self.sections[at];
        let strings = self.payload(table.header.link)?;
        let shndx = self
            .sections
            .iter()
            .find(|s| s.header.kind == SHT_SYMTAB_SHNDX && s.header.link == table.index)
            .map(|s| self.payload(s.index))
            .transpose()?;
        let truncated = ElfMemberError::Truncated {
            what: "symbol table",
        };
        let (rows, rest) = self.payload(table.index)?.as_chunks::<{ Elf64Sym::SIZE }>();
        if !rest.is_empty() {
            return Err(truncated);
        }
        (1..rows.len())
            .map(|i| {
                let sym = Elf64Sym::parse(&rows[i]).map_err(ElfMemberError::Parse)?;
                let section = match sym.shndx {
                    SHN_UNDEF => SymSection::Undefined,
                    SHN_ABS => SymSection::Absolute,
                    SHN_COMMON => SymSection::Common,
                    SHN_XINDEX => {
                        let x = shndx
                            .and_then(|x| x.get(i * 4..i * 4 + 4))
                            .ok_or(truncated.clone())?;
                        SymSection::Index(u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
                    }
                    r if r >= SHN_LORESERVE => SymSection::Reserved(r),
                    i => SymSection::Index(u32::from(i)),
                };
                Ok(ElfSymbol {
                    name: c_str_at(strings, sym.name, "symbol names")?,
                    sym,
                    section,
                })
            })
            .collect()
    }

    /// Every relocation of every `SHT_RELA` section, in section then
    /// table order. A TLS relocation outside local exec is refused.
    pub fn relocs(&self) -> Result<Vec<ElfReloc>, ElfMemberError> {
        self.relocs_where(|_| true)
    }

    /// The relocations that patch section `target`, in table order.
    pub fn relocs_of(&self, target: u32) -> Result<Vec<ElfReloc>, ElfMemberError> {
        self.relocs_where(|s| s.header.info == target)
    }

    fn relocs_where(
        &self,
        take: impl Fn(&ElfSection<'a>) -> bool,
    ) -> Result<Vec<ElfReloc>, ElfMemberError> {
        let mut out = Vec::new();
        for s in &self.sections {
            match s.header.kind {
                SHT_REL => return Err(ElfMemberError::RelWithoutAddend { section: s.index }),
                SHT_RELA if take(s) => {}
                _ => continue,
            }
            let (rows, rest) = self.payload(s.index)?.as_chunks::<{ Elf64Rela::SIZE }>();
            if !rest.is_empty() {
                return Err(ElfMemberError::Truncated {
                    what: "relocations",
                });
            }
            for row in rows {
                let rela = Elf64Rela::parse(row).map_err(ElfMemberError::Parse)?;
                let model = match self.machine {
                    ElfMachine::Aarch64 => tls_model(rela.r_type()),
                    ElfMachine::X86_64 => x86_64_tls_model(rela.r_type()),
                };
                if let Some(model) = model.filter(|m| *m != TlsModel::LocalExec) {
                    return Err(ElfMemberError::UnsupportedTls {
                        member: self.name.to_string(),
                        section: s.header.info,
                        offset: rela.offset,
                        r_type: rela.r_type(),
                        model,
                    });
                }
                out.push(ElfReloc {
                    target: s.header.info,
                    rela,
                });
            }
        }
        Ok(out)
    }
}

fn payload_of<'a>(data: &'a [u8], h: &Elf64Shdr) -> Option<&'a [u8]> {
    if !h.has_file_bytes() {
        return Some(&[]);
    }
    let from = h.offset as usize;
    data.get(from..from.checked_add(h.size as usize)?)
}

/// The NUL-terminated name at offset `at` of string table `table`.
fn c_str_at<'a>(table: &'a [u8], at: u32, what: &'static str) -> Result<&'a [u8], ElfMemberError> {
    let rest = table.get(at as usize..).unwrap_or_default();
    let end = rest
        .iter()
        .position(|&b| b == 0)
        .ok_or(ElfMemberError::Truncated { what })?;
    Ok(&rest[..end])
}
