//! A COFF relocatable object for x64 written from sections, symbols and
//! relocations held in memory, so the link reads it as it reads a
//! compiler's object. Symbols are written definitions first, in the
//! order defined, then the names relocations reach that nothing here
//! defines, as undefined externals.
//!
//! A section with more than 65535 relocations is written the way the
//! PE/COFF specification extends the 16-bit count: the header's count
//! is 0xFFFF, `IMAGE_SCN_LNK_NRELOC_OVFL` is set, and a first record
//! whose `VirtualAddress` holds the real count, itself included,
//! precedes the real records.

use std::collections::HashMap;

use torajs_pe::{
    CoffFileHeader, CoffRelocation, CoffSymbol, IMAGE_FILE_MACHINE_AMD64, IMAGE_REL_AMD64_ABSOLUTE,
    IMAGE_REL_AMD64_ADDR32NB, IMAGE_SCN_CNT_CODE, IMAGE_SCN_CNT_INITIALIZED_DATA,
    IMAGE_SCN_CNT_UNINITIALIZED_DATA, IMAGE_SCN_LNK_NRELOC_OVFL, IMAGE_SCN_MEM_EXECUTE,
    IMAGE_SCN_MEM_READ, IMAGE_SCN_MEM_WRITE, IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_CLASS_STATIC,
    IMAGE_SYM_DTYPE_FUNCTION, N_BTSHFT, SectionHeader, alignment_characteristics,
};

use crate::coff::unwind::FunctionTable;

pub(crate) const TEXT: u32 = IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ;
pub(crate) const RDATA: u32 = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ;
pub(crate) const DATA: u32 = RDATA | IMAGE_SCN_MEM_WRITE;
pub(crate) const BSS: u32 =
    IMAGE_SCN_CNT_UNINITIALIZED_DATA | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_WRITE;

/// The most relocations a section header counts itself.
const RELOC_COUNT_MAX: usize = 0xffff;

struct Section {
    name: &'static str,
    flags: u32,
    /// Empty for uninitialised data, whose size is `zero`.
    bytes: Vec<u8>,
    zero: u32,
    relocs: Vec<(u32, u16, Target)>,
}

use crate::symbol::{LinkerOwn, RowName};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RelocName(String);

/// What a relocation reaches: a symbol of this object by its row, or
/// a name, defined here or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Row(u32),
    Name(RelocName),
}

impl Target {
    pub(crate) fn named(name: RowName<'_>) -> Self {
        Self::Name(RelocName(name.spelled().to_owned()))
    }
}

struct Symbol {
    name: String,
    /// 1-based.
    section: u16,
    value: u32,
    external: bool,
    function: bool,
}

#[derive(Default)]
pub(crate) struct Object {
    sections: Vec<Section>,
    symbols: Vec<Symbol>,
}

impl Object {
    /// Add a section of `bytes` aligned to `align`; answers its
    /// 1-based number.
    pub(crate) fn section(
        &mut self,
        name: &'static str,
        flags: u32,
        align: u32,
        bytes: Vec<u8>,
    ) -> u16 {
        let align = alignment_characteristics(align).expect("a power of two up to 8192");
        self.sections.push(Section {
            name,
            flags: flags | align,
            bytes,
            zero: 0,
            relocs: Vec::new(),
        });
        // a symbol's section number is signed 16-bit
        i16::try_from(self.sections.len()).expect("at most 32767 sections") as u16
    }

    /// Add `size` bytes of uninitialised data aligned to `align`.
    pub(crate) fn bss(&mut self, name: &'static str, align: u32, size: u32) -> u16 {
        let s = self.section(name, BSS, align, Vec::new());
        self.sections[s as usize - 1].zero = size;
        s
    }

    /// Define `name` at `value` in section `section`, visible to other
    /// members when `external`; answers its row.
    pub(crate) fn define(
        &mut self,
        name: RowName<'_>,
        section: u16,
        value: u32,
        external: bool,
        function: bool,
    ) -> u32 {
        self.symbols.push(Symbol {
            name: name.spelled().to_owned(),
            section,
            value,
            external,
            function,
        });
        self.symbols.len() as u32 - 1
    }

    /// A relocation of type `kind` at `at` in `section` to `target`,
    /// whose field already holds the addend.
    pub(crate) fn reloc(&mut self, section: u16, at: u32, kind: u16, target: Target) {
        self.sections[section as usize - 1]
            .relocs
            .push((at, kind, target));
    }

    /// `t` as a `.xdata` section and a `.pdata` section relocated to
    /// it and to the symbols its entries count from.
    pub(crate) fn function_table(&mut self, t: FunctionTable) {
        let xdata = self.section(".xdata", RDATA, 4, t.xdata);
        let xdata = self.define(
            RowName::Linker(LinkerOwn::CoffXdata),
            xdata,
            0,
            false,
            false,
        );
        let pdata: Vec<u8> = (t.entries.iter())
            .flat_map(|e| [e.begin, e.end, e.xdata])
            .flat_map(u32::to_le_bytes)
            .collect();
        let pdata = self.section(".pdata", RDATA, 4, pdata);
        for (k, e) in (0..).zip(&t.entries) {
            self.reloc(pdata, 12 * k, IMAGE_REL_AMD64_ADDR32NB, e.func.clone());
            self.reloc(pdata, 12 * k + 4, IMAGE_REL_AMD64_ADDR32NB, e.func.clone());
            self.reloc(
                pdata,
                12 * k + 8,
                IMAGE_REL_AMD64_ADDR32NB,
                Target::Row(xdata),
            );
        }
    }

    /// The object's bytes.
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let rows = self.rows();
        let headers_end = CoffFileHeader::SIZE + SectionHeader::SIZE * self.sections.len();
        let (headers, body) = self.section_bytes(&rows, headers_end);
        let (symtab, strings) = self.symbol_table(&rows.undefined);
        let file = CoffFileHeader {
            machine: IMAGE_FILE_MACHINE_AMD64,
            number_of_sections: self.sections.len() as u16,
            time_date_stamp: 0,
            pointer_to_symbol_table: (headers_end + body.len()) as u32,
            number_of_symbols: (self.symbols.len() + rows.undefined.len()) as u32,
            size_of_optional_header: 0,
            characteristics: 0,
        };
        let mut out = file.to_bytes().to_vec();
        for h in &headers {
            out.extend_from_slice(&h.to_bytes());
        }
        out.extend_from_slice(&body);
        out.extend_from_slice(&symtab);
        out.extend_from_slice(&(4 + strings.len() as u32).to_le_bytes());
        out.extend_from_slice(&strings);
        out
    }

    /// The row each name a relocation reaches is written at: the first
    /// external definition of it, else its undefined row, those rows
    /// following the definitions, first reached first.
    fn rows(&self) -> Rows<'_> {
        let mut by_name: HashMap<&str, u32> = HashMap::new();
        for (row, s) in (0..).zip(&self.symbols) {
            if s.external {
                by_name.entry(s.name.as_str()).or_insert(row);
            }
        }
        let mut undefined = Vec::new();
        for (_, _, t) in self.sections.iter().flat_map(|s| &s.relocs) {
            if let Target::Name(n) = t {
                let next = (self.symbols.len() + undefined.len()) as u32;
                by_name.entry(n.0.as_str()).or_insert_with(|| {
                    undefined.push(n.0.as_str());
                    next
                });
            }
        }
        Rows { by_name, undefined }
    }

    /// The section headers, and each section's bytes and relocations,
    /// the first at `at` in the file.
    fn section_bytes(&self, rows: &Rows<'_>, at: usize) -> (Vec<SectionHeader>, Vec<u8>) {
        let row = |t: &Target| match t {
            Target::Row(r) => *r,
            Target::Name(n) => rows.by_name[n.0.as_str()],
        };
        let mut body = Vec::new();
        let mut headers = Vec::new();
        for s in &self.sections {
            let data_at = (at + body.len()) as u32;
            body.extend_from_slice(&s.bytes);
            let relocs_at = (at + body.len()) as u32;
            let overflow = s.relocs.len() > RELOC_COUNT_MAX;
            if overflow {
                let count = CoffRelocation {
                    virtual_address: u32::try_from(s.relocs.len() + 1)
                        .expect("a relocation count that fits 32 bits"),
                    symbol_table_index: 0,
                    kind: IMAGE_REL_AMD64_ABSOLUTE,
                };
                body.extend_from_slice(&count.to_bytes());
            }
            for (site, kind, target) in &s.relocs {
                let r = CoffRelocation {
                    virtual_address: *site,
                    symbol_table_index: row(target),
                    kind: *kind,
                };
                body.extend_from_slice(&r.to_bytes());
            }
            let raw = s.bytes.len() as u32;
            headers.push(SectionHeader {
                name: SectionHeader::short_name(s.name.as_bytes()).expect("a short section name"),
                virtual_size: 0,
                virtual_address: 0,
                size_of_raw_data: raw + s.zero,
                pointer_to_raw_data: if raw == 0 { 0 } else { data_at },
                pointer_to_relocations: if s.relocs.is_empty() { 0 } else { relocs_at },
                pointer_to_linenumbers: 0,
                number_of_relocations: s.relocs.len().min(RELOC_COUNT_MAX) as u16,
                number_of_linenumbers: 0,
                characteristics: if overflow {
                    s.flags | IMAGE_SCN_LNK_NRELOC_OVFL
                } else {
                    s.flags
                },
            });
        }
        (headers, body)
    }

    /// The symbol table, definitions then `undefined`, and the strings
    /// of the names past eight bytes.
    fn symbol_table(&self, undefined: &[&str]) -> (Vec<u8>, Vec<u8>) {
        let mut strings = Vec::new();
        let mut symtab = Vec::new();
        let rows = self.symbols.iter().map(|s| (s.name.as_str(), Some(s)));
        for (name, def) in rows.chain(undefined.iter().map(|&n| (n, None))) {
            let field = CoffSymbol::short_name(name.as_bytes()).unwrap_or_else(|| {
                let at = 4 + strings.len() as u32;
                strings.extend_from_slice(name.as_bytes());
                strings.push(0);
                CoffSymbol::long_name(at)
            });
            let function = def.is_some_and(|d| d.function);
            let sym = CoffSymbol {
                name: field,
                value: def.map_or(0, |d| d.value),
                section_number: def.map_or(0, |d| d.section as i16),
                kind: if function {
                    IMAGE_SYM_DTYPE_FUNCTION << N_BTSHFT
                } else {
                    0
                },
                storage_class: if def.is_none_or(|d| d.external) {
                    IMAGE_SYM_CLASS_EXTERNAL
                } else {
                    IMAGE_SYM_CLASS_STATIC
                },
                number_of_aux_symbols: 0,
            };
            symtab.extend_from_slice(&sym.to_bytes());
        }
        (symtab, strings)
    }
}

/// Where the names relocations reach are written.
struct Rows<'o> {
    by_name: HashMap<&'o str, u32>,
    /// The names nothing here defines, in row order.
    undefined: Vec<&'o str>,
}
