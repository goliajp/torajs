//! A COFF object for x64 written from sections, symbols and
//! relocations held in memory: the form every synthesized member takes,
//! so the link reads it as it reads a compiler's object. Symbols are
//! written definitions first, in the order defined, then the names
//! relocations reach that nothing here defines, as undefined externals.

use torajs_pe::{
    CoffFileHeader, CoffRelocation, CoffSymbol, IMAGE_FILE_MACHINE_AMD64, IMAGE_REL_AMD64_ADDR32NB,
    IMAGE_SCN_CNT_INITIALIZED_DATA, IMAGE_SCN_CNT_UNINITIALIZED_DATA, IMAGE_SCN_MEM_READ,
    IMAGE_SCN_MEM_WRITE, IMAGE_SYM_CLASS_EXTERNAL, IMAGE_SYM_CLASS_STATIC,
    IMAGE_SYM_DTYPE_FUNCTION, N_BTSHFT, SectionHeader, alignment_characteristics,
};

use crate::coff::unwind::FunctionTable;
use torajs_codegen::unwind::{Prologue, Step};

pub(super) const RDATA: u32 = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ;
pub(super) const DATA: u32 = RDATA | IMAGE_SCN_MEM_WRITE;
pub(super) const BSS: u32 =
    IMAGE_SCN_CNT_UNINITIALIZED_DATA | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_WRITE;

struct Section {
    name: &'static str,
    flags: u32,
    /// Empty for uninitialised data, whose size is `zero`.
    bytes: Vec<u8>,
    zero: u32,
    relocs: Vec<(u32, u16, To)>,
}

/// What a relocation reaches: a symbol of this object by its row, or
/// a name, defined here or not.
#[derive(Clone)]
pub(super) enum To {
    Row(u32),
    Name(String),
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
pub(super) struct Obj {
    sections: Vec<Section>,
    symbols: Vec<Symbol>,
}

impl Obj {
    /// Add a section of `bytes` aligned to `align`; answers its
    /// 1-based number.
    pub(super) fn section(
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
        self.sections.len() as u16
    }

    /// Add `size` bytes of uninitialised data aligned to `align`.
    pub(super) fn bss(&mut self, name: &'static str, align: u32, size: u32) -> u16 {
        let s = self.section(name, BSS, align, Vec::new());
        self.sections[s as usize - 1].zero = size;
        s
    }

    /// Define `name` at `value` in section `section`, visible to other
    /// members when `external`; answers its row.
    pub(super) fn define(
        &mut self,
        name: &str,
        section: u16,
        value: u32,
        external: bool,
        function: bool,
    ) -> u32 {
        self.symbols.push(Symbol {
            name: name.to_string(),
            section,
            value,
            external,
            function,
        });
        self.symbols.len() as u32 - 1
    }

    /// A relocation of type `kind` at `at` in `section` to `target`,
    /// whose field already holds the addend.
    pub(super) fn reloc(&mut self, section: u16, at: u32, kind: u16, target: To) {
        self.sections[section as usize - 1]
            .relocs
            .push((at, kind, target));
    }

    /// The `RUNTIME_FUNCTION` and `UNWIND_INFO` of function `func`,
    /// defined here and `len` bytes long, whose prologue pushes the
    /// registers numbered `pushes`, in order, then subtracts `alloc`
    /// from rsp.
    pub(super) fn unwind(&mut self, func: &str, len: u32, pushes: &[u8], alloc: u8) {
        let mut steps = Vec::new();
        let mut end = 0u32;
        for &reg in pushes {
            // `push r8`..`push r15` take a REX prefix
            end += if reg < 8 { 1 } else { 2 };
            steps.push((end, Step::Push(reg)));
        }
        // `sub rsp, imm8`
        end += 4;
        steps.push((end, Step::Alloc(u32::from(alloc))));
        let p = Prologue {
            begin: 0,
            end: len,
            len: end,
            steps,
        };
        let mut t = FunctionTable::default();
        t.add(func, &[p]);
        self.function_table(t);
    }

    /// `t` as a `.xdata` section and a `.pdata` section relocated to
    /// it and to the functions.
    pub(super) fn function_table(&mut self, t: FunctionTable) {
        let xdata = self.section(".xdata", RDATA, 4, t.xdata);
        let xdata = self.define(".xdata", xdata, 0, false, false);
        let pdata: Vec<u8> = (t.entries.iter())
            .flat_map(|e| [e.begin, e.end, e.xdata])
            .flat_map(u32::to_le_bytes)
            .collect();
        let pdata = self.section(".pdata", RDATA, 4, pdata);
        for (k, e) in (0..).zip(&t.entries) {
            let func = To::Name(e.func.clone());
            self.reloc(pdata, 12 * k, IMAGE_REL_AMD64_ADDR32NB, func.clone());
            self.reloc(pdata, 12 * k + 4, IMAGE_REL_AMD64_ADDR32NB, func);
            self.reloc(pdata, 12 * k + 8, IMAGE_REL_AMD64_ADDR32NB, To::Row(xdata));
        }
    }

    /// The object's bytes.
    pub(super) fn bytes(&self) -> Vec<u8> {
        let undefined = self.undefined();
        let headers_end = CoffFileHeader::SIZE + SectionHeader::SIZE * self.sections.len();
        let (headers, body) = self.section_bytes(&undefined, headers_end);
        let (symtab, strings) = self.symbol_table(&undefined);
        let file = CoffFileHeader {
            machine: IMAGE_FILE_MACHINE_AMD64,
            number_of_sections: self.sections.len() as u16,
            time_date_stamp: 0,
            pointer_to_symbol_table: (headers_end + body.len()) as u32,
            number_of_symbols: (self.symbols.len() + undefined.len()) as u32,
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

    /// The row of the external definition of `name`.
    fn external(&self, name: &str) -> Option<usize> {
        self.symbols
            .iter()
            .position(|s| s.external && s.name == name)
    }

    /// The names relocations reach that nothing here defines, first
    /// reached first.
    fn undefined(&self) -> Vec<&str> {
        let mut undefined: Vec<&str> = Vec::new();
        for (_, _, t) in self.sections.iter().flat_map(|s| &s.relocs) {
            if let To::Name(n) = t
                && self.external(n).is_none()
                && !undefined.contains(&n.as_str())
            {
                undefined.push(n);
            }
        }
        undefined
    }

    /// The section headers, and each section's bytes and relocations,
    /// the first at `at` in the file.
    fn section_bytes(&self, undefined: &[&str], at: usize) -> (Vec<SectionHeader>, Vec<u8>) {
        let row = |t: &To| match t {
            To::Row(r) => *r,
            To::Name(n) => self.external(n).unwrap_or_else(|| {
                self.symbols.len() + undefined.iter().position(|u| u == n).unwrap()
            }) as u32,
        };
        let mut body = Vec::new();
        let mut headers = Vec::new();
        for s in &self.sections {
            let data_at = (at + body.len()) as u32;
            body.extend_from_slice(&s.bytes);
            let relocs_at = (at + body.len()) as u32;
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
                number_of_relocations: s.relocs.len() as u16,
                number_of_linenumbers: 0,
                characteristics: s.flags,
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
