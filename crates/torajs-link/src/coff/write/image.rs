//! The bytes of a PE32+ console executable for x64, from a
//! [`PeLayout`] and each section's bytes.
//!
//! The image has no base relocations, so the file header says
//! `IMAGE_FILE_RELOCS_STRIPPED` and the optional header leaves
//! `DYNAMIC_BASE` (ASLR) off: the loader maps it at [`IMAGE_BASE`] and
//! every absolute address the link wrote (TLS directory, import
//! thunks' targets, data pointers) is final. A system that forces
//! relocation of every image (mandatory ASLR, off by default) refuses
//! to load it. `CheckSum` is 0, which the loader checks only for
//! drivers and boot images.

use torajs_pe::{
    CoffFileHeader, DataDirectory, IMAGE_DIRECTORY_ENTRY_EXCEPTION, IMAGE_DIRECTORY_ENTRY_IAT,
    IMAGE_DIRECTORY_ENTRY_IMPORT, IMAGE_DIRECTORY_ENTRY_TLS, IMAGE_DLLCHARACTERISTICS_NX_COMPAT,
    IMAGE_DLLCHARACTERISTICS_TERMINAL_SERVER_AWARE, IMAGE_FILE_EXECUTABLE_IMAGE,
    IMAGE_FILE_LARGE_ADDRESS_AWARE, IMAGE_FILE_MACHINE_AMD64, IMAGE_FILE_RELOCS_STRIPPED,
    IMAGE_NT_OPTIONAL_HDR64_MAGIC, IMAGE_NUMBEROF_DIRECTORY_ENTRIES, IMAGE_SCN_CNT_CODE,
    IMAGE_SCN_CNT_INITIALIZED_DATA, IMAGE_SCN_CNT_UNINITIALIZED_DATA, IMAGE_SCN_MEM_READ,
    IMAGE_SCN_MEM_WRITE, IMAGE_SUBSYSTEM_WINDOWS_CUI, OptionalHeader64, SectionHeader,
    TlsDirectory64, align_up, alignment_characteristics, write_headers,
};

use super::layout::{
    FILE_ALIGNMENT, IMAGE_BASE, PeImageError, PeLayout, SECTION_ALIGNMENT, STACK_RESERVE,
    TABLES_SECTION, with_tables,
};

const TABLES_FLAGS: u32 = IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ | IMAGE_SCN_MEM_WRITE;

/// Write the executable `layout` describes, section `i` holding
/// `bytes[i]`, starting at `entry_va`.
pub fn write_pe(
    layout: &PeLayout,
    bytes: &[&[u8]],
    entry_va: u64,
) -> Result<Vec<u8>, PeImageError> {
    let shape = &layout.shape;
    for (index, s) in shape.sections.iter().enumerate() {
        if bytes.get(index).map(|b| b.len()) != Some(s.file_size as usize) {
            return Err(PeImageError::WrongBytes { index });
        }
    }
    if bytes.len() != shape.sections.len() {
        return Err(PeImageError::WrongBytes { index: bytes.len() });
    }
    let entry = entry_rva(layout, entry_va)?;
    let tables = tables_bytes(layout)?;
    let mut contents: Vec<&[u8]> = bytes.to_vec();
    if layout.tables.size > 0 {
        contents.push(&tables);
    }
    let headers = section_headers(layout, &contents)?;
    let end = headers
        .iter()
        .map(|h| h.pointer_to_raw_data + h.size_of_raw_data)
        .max()
        .unwrap_or(0)
        .max(layout.size_of_headers);
    let mut out = vec![0u8; end as usize];
    let file = file_header(headers.len());
    let optional = optional_header(layout, &headers, entry);
    write_headers(&mut out, &file, &optional, &headers).ok_or(PeImageError::TooLarge)?;
    for (h, b) in headers.iter().zip(&contents) {
        let at = h.pointer_to_raw_data as usize;
        out[at..at + b.len()].copy_from_slice(b);
    }
    Ok(out)
}

fn entry_rva(layout: &PeLayout, entry_va: u64) -> Result<u32, PeImageError> {
    let in_code = layout.shape.sections.iter().enumerate().any(|(i, s)| {
        let start = layout.section_va(i);
        s.characteristics & IMAGE_SCN_CNT_CODE != 0
            && (start..start + u64::from(s.file_size)).contains(&entry_va)
    });
    if !in_code {
        return Err(PeImageError::BadEntry);
    }
    Ok((entry_va - IMAGE_BASE) as u32)
}

/// The import tables, then the TLS directory, its callback array and
/// the index slot.
fn tables_bytes(layout: &PeLayout) -> Result<Vec<u8>, PeImageError> {
    let t = layout.tables;
    let mut out = vec![0u8; t.size as usize];
    if t.import_size > 0 {
        let rva = layout.rvas[layout.shape.sections.len()];
        with_tables(&layout.shape.imports, |tables| tables.write(&mut out, rva))?
            .ok_or(PeImageError::BadImport)?;
    }
    if let Some(tls) = layout.shape.tls {
        let template = layout.shape.sections[tls.section];
        let start = layout.section_va(tls.section);
        let callbacks = layout.tables_va() + u64::from(t.tls_dir) + TlsDirectory64::SIZE as u64;
        let dir = TlsDirectory64 {
            start_address_of_raw_data: start,
            end_address_of_raw_data: start + u64::from(template.file_size),
            address_of_index: callbacks + 8,
            address_of_call_backs: callbacks,
            size_of_zero_fill: template.virtual_size - template.file_size,
            characteristics: alignment_characteristics(tls.align).ok_or(PeImageError::BadIndex)?,
        };
        let at = t.tls_dir as usize;
        out[at..at + TlsDirectory64::SIZE].copy_from_slice(&dir.to_bytes());
    }
    Ok(out)
}

/// One header per section, the tables section last, each section's
/// bytes at the next sector of the file.
fn section_headers(
    layout: &PeLayout,
    contents: &[&[u8]],
) -> Result<Vec<SectionHeader>, PeImageError> {
    let shapes = layout
        .shape
        .sections
        .iter()
        .map(|s| (s.name, s.virtual_size, s.characteristics));
    let tables = (TABLES_SECTION, layout.tables.size, TABLES_FLAGS);
    let mut at = layout.size_of_headers;
    let mut headers = Vec::with_capacity(contents.len());
    for (i, ((name, virtual_size, characteristics), b)) in
        shapes.chain([tables]).zip(contents).enumerate()
    {
        let raw = align_up(b.len() as u32, FILE_ALIGNMENT).ok_or(PeImageError::TooLarge)?;
        let pointer = if raw == 0 { 0 } else { at };
        at = at.checked_add(raw).ok_or(PeImageError::TooLarge)?;
        headers.push(SectionHeader {
            name: SectionHeader::short_name(name.as_bytes())
                .ok_or(PeImageError::BadName { index: i })?,
            virtual_size,
            virtual_address: layout.rvas[i],
            size_of_raw_data: raw,
            pointer_to_raw_data: pointer,
            pointer_to_relocations: 0,
            pointer_to_linenumbers: 0,
            number_of_relocations: 0,
            number_of_linenumbers: 0,
            characteristics,
        });
    }
    Ok(headers)
}

fn file_header(sections: usize) -> CoffFileHeader {
    CoffFileHeader {
        machine: IMAGE_FILE_MACHINE_AMD64,
        number_of_sections: sections as u16,
        time_date_stamp: 0,
        pointer_to_symbol_table: 0,
        number_of_symbols: 0,
        size_of_optional_header: OptionalHeader64::SIZE as u16,
        characteristics: IMAGE_FILE_EXECUTABLE_IMAGE
            | IMAGE_FILE_LARGE_ADDRESS_AWARE
            | IMAGE_FILE_RELOCS_STRIPPED,
    }
}

/// The sum of `size(h)` over the headers whose flags include `kind`.
fn sum_of(headers: &[SectionHeader], kind: u32, size: fn(&SectionHeader) -> u32) -> u32 {
    let of = headers.iter().filter(|h| h.characteristics & kind != 0);
    of.map(size).sum()
}

fn optional_header(layout: &PeLayout, headers: &[SectionHeader], entry: u32) -> OptionalHeader64 {
    let bss_size = |h: &SectionHeader| h.virtual_size.next_multiple_of(FILE_ALIGNMENT);
    let base_of_code = headers
        .iter()
        .find(|h| h.characteristics & IMAGE_SCN_CNT_CODE != 0)
        .map_or(0, |h| h.virtual_address);
    OptionalHeader64 {
        magic: IMAGE_NT_OPTIONAL_HDR64_MAGIC,
        major_linker_version: 14,
        minor_linker_version: 0,
        size_of_code: sum_of(headers, IMAGE_SCN_CNT_CODE, |h| h.size_of_raw_data),
        size_of_initialized_data: sum_of(headers, IMAGE_SCN_CNT_INITIALIZED_DATA, |h| {
            h.size_of_raw_data
        }),
        size_of_uninitialized_data: sum_of(headers, IMAGE_SCN_CNT_UNINITIALIZED_DATA, bss_size),
        address_of_entry_point: entry,
        base_of_code,
        image_base: IMAGE_BASE,
        section_alignment: SECTION_ALIGNMENT,
        file_alignment: FILE_ALIGNMENT,
        major_operating_system_version: 6,
        minor_operating_system_version: 0,
        major_image_version: 0,
        minor_image_version: 0,
        major_subsystem_version: 6,
        minor_subsystem_version: 0,
        win32_version_value: 0,
        size_of_image: layout.size_of_image,
        size_of_headers: layout.size_of_headers,
        check_sum: 0,
        subsystem: IMAGE_SUBSYSTEM_WINDOWS_CUI,
        dll_characteristics: IMAGE_DLLCHARACTERISTICS_NX_COMPAT
            | IMAGE_DLLCHARACTERISTICS_TERMINAL_SERVER_AWARE,
        size_of_stack_reserve: STACK_RESERVE,
        size_of_stack_commit: 0x1000,
        size_of_heap_reserve: 0x10_0000,
        size_of_heap_commit: 0x1000,
        loader_flags: 0,
        number_of_rva_and_sizes: IMAGE_NUMBEROF_DIRECTORY_ENTRIES as u32,
        data_directories: directories(layout),
    }
}

fn directories(layout: &PeLayout) -> [DataDirectory; IMAGE_NUMBEROF_DIRECTORY_ENTRIES] {
    let mut d = [DataDirectory::default(); IMAGE_NUMBEROF_DIRECTORY_ENTRIES];
    let n = layout.shape.sections.len();
    let tables_rva = layout.rvas.get(n).copied().unwrap_or(0);
    let t = layout.tables;
    if t.import_size > 0 {
        let (dir, iat, iat_size) = with_tables(&layout.shape.imports, |x| {
            (x.directory_size(), x.iat_offset(), x.iat_size())
        })
        .expect("the layout sized these tables");
        d[IMAGE_DIRECTORY_ENTRY_IMPORT] = entry(tables_rva, dir);
        d[IMAGE_DIRECTORY_ENTRY_IAT] = entry(tables_rva + iat as u32, iat_size);
    }
    if layout.shape.tls.is_some() {
        d[IMAGE_DIRECTORY_ENTRY_TLS] = entry(tables_rva + t.tls_dir, TlsDirectory64::SIZE);
    }
    if let Some(e) = layout.shape.exception {
        d[IMAGE_DIRECTORY_ENTRY_EXCEPTION] =
            entry(layout.rvas[e], layout.shape.sections[e].file_size as usize);
    }
    d
}

fn entry(virtual_address: u32, size: usize) -> DataDirectory {
    DataDirectory {
        virtual_address,
        size: size as u32,
    }
}
