//! Where each section of a PE32+ executable lands, before any of its
//! bytes exist: the caller's sections in order, one page apart, then
//! the tables the link synthesizes (`.idata`), then the base
//! relocations (`.reloc`), whose size is known only once the caller
//! has patched its sections, which is why it comes last. The addresses code
//! needs while it is being patched (an IAT slot, the TLS index slot, a
//! section's start) are read from here; [`super::image::write_pe`]
//! then writes the bytes at those same addresses.

use torajs_pe::{
    ImportDll, ImportTables, OptionalHeader64, TlsDirectory64, WriteError, align_up, headers_len,
};

/// The preferred base of a 64-bit executable, above 4 GiB as Microsoft's
/// linker places one.
pub const IMAGE_BASE: u64 = 0x1_4000_0000;
/// Sections start on pages.
pub const SECTION_ALIGNMENT: u32 = 0x1000;
/// Section bytes start on sectors in the file.
pub const FILE_ALIGNMENT: u32 = 0x200;
/// The main thread's stack: twice the 8 MiB a Linux or macOS main
/// thread has, since a Win64 frame is about 1.5 times its SysV one.
pub const STACK_RESERVE: u64 = 16 << 20;
/// The section holding the import and TLS tables the link writes.
pub const TABLES_SECTION: &str = ".idata";
/// The section holding the base relocations.
pub const RELOC_SECTION: &str = ".reloc";

/// One section the caller lays out: its name, its initialised bytes
/// (0 for `.bss`), the bytes it spans in memory, and its
/// `IMAGE_SCN_*` flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionShape {
    pub name: &'static str,
    pub file_size: u32,
    pub virtual_size: u32,
    pub characteristics: u32,
}

/// The functions imported by name from one DLL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeImport {
    pub dll: String,
    pub symbols: Vec<String>,
}

/// The thread-local template: section `section`'s initialised bytes,
/// then zeros to its virtual size, aligned to `align`; and the
/// null-terminated array of TLS callbacks the loader calls, at an
/// offset in a section, or an empty one the tables section holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TlsShape {
    pub section: usize,
    pub align: u32,
    pub callbacks: Option<(usize, u32)>,
}

/// Everything that fixes the addresses of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeShape {
    pub sections: Vec<SectionShape>,
    pub imports: Vec<PeImport>,
    pub tls: Option<TlsShape>,
    /// The section holding the `RUNTIME_FUNCTION` table (`.pdata`).
    pub exception: Option<usize>,
    /// Whether the sections hold 64-bit addresses the loader moves with
    /// the image, the sites [`super::image::write_pe`] is given.
    pub base_relocs: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeImageError {
    /// Section `index`'s name does not fit eight bytes.
    BadName { index: usize },
    /// Section `index` spans no memory, has more file bytes than it
    /// spans, or is uninitialised data with file bytes.
    BadSize { index: usize },
    /// The TLS, TLS callback or exception section index names no
    /// section, or the TLS alignment is not a power of two up to 8192.
    BadIndex,
    /// An address or size passes 32 bits.
    TooLarge,
    /// The stone crate refused to write the headers or the import
    /// tables (an import names an empty or NUL-holding DLL or
    /// function).
    Write(WriteError),
    /// Section `index`'s bytes are not its shape's `file_size`.
    WrongBytes { index: usize },
    /// The entry point lies in no code section.
    BadEntry,
    /// A base relocation site whose 8 bytes are not inside one
    /// section's initialised bytes.
    BadRelocSite { rva: u32 },
    /// Base relocation sites given for a shape without
    /// `base_relocs`, or none for one with it.
    BaseRelocs,
}

/// Offsets inside the tables section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TablesLayout {
    pub(super) size: u32,
    pub(super) import_size: u32,
    pub(super) tls_dir: u32,
}

/// The addresses of an image of shape `shape`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeLayout {
    pub shape: PeShape,
    /// Each section's RVA, then the tables section's.
    pub(super) rvas: Vec<u32>,
    pub(super) tables: TablesLayout,
    pub(super) size_of_headers: u32,
    /// Where `.reloc` starts, when the image has one: past the tables,
    /// so also the size of the image without it.
    pub(super) reloc_rva: Option<u32>,
    pub(super) size_of_image: u32,
    /// Each import's IAT slot, by DLL then function.
    slots: Vec<Vec<u32>>,
}

/// Bytes after the TLS directory: the callback array (one null entry)
/// and the index slot the loader fills, padded to 8.
const TLS_TAIL: u32 = 8 + 8;

impl PeLayout {
    pub fn new(shape: PeShape) -> Result<PeLayout, PeImageError> {
        check_sections(&shape)?;
        let import_size = if shape.imports.is_empty() {
            0
        } else {
            let size = with_tables(&shape.imports, |t| t.size());
            u32::try_from(size).map_err(|_| PeImageError::TooLarge)?
        };
        let tls_dir = import_size
            .checked_next_multiple_of(8)
            .ok_or(PeImageError::TooLarge)?;
        let size = match shape.tls {
            Some(_) => tls_dir
                .checked_add(TlsDirectory64::SIZE as u32 + TLS_TAIL)
                .ok_or(PeImageError::TooLarge)?,
            None => import_size,
        };
        let tables = TablesLayout {
            size,
            import_size,
            tls_dir,
        };
        // the TLS directory holds four addresses
        let has_reloc = shape.base_relocs || shape.tls.is_some();
        let count = shape.sections.len() + usize::from(size > 0) + usize::from(has_reloc);
        let headers = headers_len(OptionalHeader64::SIZE, count)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(PeImageError::TooLarge)?;
        let size_of_headers = align_up(headers, FILE_ALIGNMENT).ok_or(PeImageError::TooLarge)?;
        let spans = shape.sections.iter().map(|s| s.virtual_size);
        let mut rvas = Vec::with_capacity(count);
        let mut rva = align_up(size_of_headers, SECTION_ALIGNMENT).ok_or(PeImageError::TooLarge)?;
        for span in spans.chain((size > 0).then_some(size)) {
            rvas.push(rva);
            let end = rva.checked_add(span).ok_or(PeImageError::TooLarge)?;
            rva = align_up(end, SECTION_ALIGNMENT).ok_or(PeImageError::TooLarge)?;
        }
        let tables_rva = *rvas.last().unwrap_or(&0);
        let slots = import_slots(&shape.imports, tables_rva)?;
        Ok(PeLayout {
            shape,
            rvas,
            tables,
            size_of_headers,
            reloc_rva: has_reloc.then_some(rva),
            size_of_image: rva,
            slots,
        })
    }

    /// The address section `index` starts at; `None` when the shape
    /// has no section `index`.
    pub fn section_va(&self, index: usize) -> Option<u64> {
        (index < self.shape.sections.len()).then(|| self.va(index))
    }

    /// The address of section `index`, the tables section counted.
    pub(super) fn va(&self, index: usize) -> u64 {
        IMAGE_BASE + u64::from(self.rvas[index])
    }

    /// The address of the IAT slot the loader stores function `symbol`
    /// of import `dll` in.
    pub fn iat_slot_va(&self, dll: usize, symbol: usize) -> Option<u64> {
        let rva = *self.slots.get(dll)?.get(symbol)?;
        Some(IMAGE_BASE + u64::from(rva))
    }

    /// The address of the 4-byte slot the loader stores the image's
    /// TLS index in (`_tls_index`), when the image has a TLS template.
    pub fn tls_index_va(&self) -> Option<u64> {
        self.shape.tls?;
        let at = self.tables.tls_dir + TlsDirectory64::SIZE as u32 + 8;
        Some(self.tables_va() + u64::from(at))
    }

    /// The RVA of `entry_va`, which must lie in a code section's bytes.
    pub(super) fn entry_rva(&self, entry_va: u64) -> Result<u32, PeImageError> {
        let in_code = self.shape.sections.iter().enumerate().any(|(i, s)| {
            let start = self.va(i);
            s.characteristics & torajs_pe::IMAGE_SCN_CNT_CODE != 0
                && (start..start + u64::from(s.file_size)).contains(&entry_va)
        });
        if !in_code {
            return Err(PeImageError::BadEntry);
        }
        Ok((entry_va - IMAGE_BASE) as u32)
    }

    /// The address of the tables section.
    pub(super) fn tables_va(&self) -> u64 {
        self.va(self.shape.sections.len())
    }

    /// Append one import stub per imported function, in DLL then
    /// function order, the first at `at_va`: `write_stub` is the
    /// instruction set's `jmp` through a slot, `stub_size` bytes long.
    /// Returns each stub's address in the same order.
    pub fn write_import_stubs(
        &self,
        buf: &mut Vec<u8>,
        write_stub: fn(&mut Vec<u8>, u64, u64),
        stub_size: u64,
        at_va: u64,
    ) -> Vec<u64> {
        let mut stubs = Vec::new();
        for slot in self.slots.iter().flatten() {
            let va = at_va + stub_size * stubs.len() as u64;
            write_stub(buf, va, IMAGE_BASE + u64::from(*slot));
            stubs.push(va);
        }
        stubs
    }
}

fn check_sections(shape: &PeShape) -> Result<(), PeImageError> {
    for (index, s) in shape.sections.iter().enumerate() {
        if torajs_pe::SectionHeader::short_name(s.name.as_bytes()).is_none() {
            return Err(PeImageError::BadName { index });
        }
        let bss = s.characteristics & torajs_pe::IMAGE_SCN_CNT_UNINITIALIZED_DATA != 0;
        if s.virtual_size == 0 || s.file_size > s.virtual_size || (bss && s.file_size > 0) {
            return Err(PeImageError::BadSize { index });
        }
    }
    let n = shape.sections.len();
    let tls_ok = shape.tls.is_none_or(|t| {
        t.section < n
            && t.callbacks.is_none_or(|(s, _)| s < n)
            && torajs_pe::alignment_characteristics(t.align).is_some()
    });
    if !tls_ok || shape.exception.is_some_and(|e| e >= n) {
        return Err(PeImageError::BadIndex);
    }
    Ok(())
}

/// `f` of the stone crate's view of `imports`.
pub(super) fn with_tables<T>(imports: &[PeImport], f: impl FnOnce(&ImportTables<'_>) -> T) -> T {
    let names: Vec<Vec<&[u8]>> = imports
        .iter()
        .map(|i| i.symbols.iter().map(|s| s.as_bytes()).collect())
        .collect();
    let dlls: Vec<ImportDll<'_>> = imports
        .iter()
        .zip(&names)
        .map(|(i, symbols)| ImportDll::new(i.dll.as_bytes(), symbols))
        .collect();
    f(&ImportTables::new(&dlls))
}

fn import_slots(imports: &[PeImport], tables_rva: u32) -> Result<Vec<Vec<u32>>, PeImageError> {
    with_tables(imports, |t| {
        let slot = |d: usize, s: usize| {
            let off = u32::try_from(t.slot_offset(d, s)?).ok()?;
            tables_rva.checked_add(off)
        };
        imports
            .iter()
            .enumerate()
            .map(|(d, i)| (0..i.symbols.len()).map(|s| slot(d, s)).collect())
            .collect::<Option<Vec<Vec<u32>>>>()
            .ok_or(PeImageError::TooLarge)
    })
}
