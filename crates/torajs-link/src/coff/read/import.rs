//! A short import member of a `.lib`: one export of one DLL, the
//! symbols a link resolves through it, and the name or ordinal the
//! import table asks the loader for.

use torajs_pe::{
    IMAGE_FILE_MACHINE_AMD64, IMPORT_OBJECT_CODE, IMPORT_OBJECT_CONST, IMPORT_OBJECT_DATA,
    IMPORT_OBJECT_NAME, IMPORT_OBJECT_NAME_EXPORTAS, IMPORT_OBJECT_NAME_NOPREFIX,
    IMPORT_OBJECT_NAME_UNDECORATE, IMPORT_OBJECT_ORDINAL, ImportObjectHeader, ParseError,
};

/// The prefix of the symbol naming an import's address table slot.
pub const IMP_PREFIX: &[u8] = b"__imp_";

/// Why a member is not a short import this reader takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoffImportError {
    Parse(ParseError),
    /// `Version` is not 0: a `/bigobj` object, not an import.
    NotImport {
        version: u16,
    },
    /// `SizeOfData` runs past the member, or the names in it are not
    /// NUL-terminated.
    BadNames,
    /// A `Type` or `NameType` the specification does not define.
    BadFlags {
        flags: u16,
    },
}

/// How the loader finds the export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportBy<'a> {
    Ordinal(u16),
    /// By name, `hint` the index in the DLL's name table to try first.
    Name {
        name: &'a [u8],
        hint: u16,
    },
}

/// A short import member, decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortImport<'a> {
    pub header: ImportObjectHeader,
    /// The public symbol name the importing code refers to.
    pub symbol: &'a [u8],
    /// The DLL that exports it.
    pub dll: &'a [u8],
    /// The name in the DLL, for `IMPORT_OBJECT_NAME_EXPORTAS`.
    export_as: Option<&'a [u8]>,
}

/// The NUL-terminated string at the start of `b` and what follows it.
fn c_str(b: &[u8]) -> Result<(&[u8], &[u8]), CoffImportError> {
    let end = b
        .iter()
        .position(|&c| c == 0)
        .ok_or(CoffImportError::BadNames)?;
    Ok((&b[..end], &b[end + 1..]))
}

/// `name` without one leading `?`, `@` or `_`.
fn ltrim1(name: &[u8]) -> &[u8] {
    match name {
        [b'?' | b'@' | b'_', rest @ ..] => rest,
        _ => name,
    }
}

impl<'a> ShortImport<'a> {
    /// Decode a member's `data`, header and names.
    pub fn parse(data: &'a [u8]) -> Result<Self, CoffImportError> {
        let header = ImportObjectHeader::parse(data).map_err(CoffImportError::Parse)?;
        if header.version != 0 {
            return Err(CoffImportError::NotImport {
                version: header.version,
            });
        }
        let kind_ok = header.kind() <= IMPORT_OBJECT_CONST;
        let name_ok = header.name_type() <= IMPORT_OBJECT_NAME_EXPORTAS;
        if !kind_ok || !name_ok || header.flags >> 5 != 0 {
            return Err(CoffImportError::BadFlags {
                flags: header.flags,
            });
        }
        let names = data
            .get(ImportObjectHeader::SIZE..)
            .and_then(|r| r.get(..header.size_of_data as usize))
            .ok_or(CoffImportError::BadNames)?;
        let (symbol, rest) = c_str(names)?;
        let (dll, rest) = c_str(rest)?;
        let export_as = if header.name_type() == IMPORT_OBJECT_NAME_EXPORTAS {
            Some(c_str(rest)?.0)
        } else {
            None
        };
        Ok(Self {
            header,
            symbol,
            dll,
            export_as,
        })
    }

    /// The import of code `symbol` from `dll` by the same name, as an
    /// import library would hold it.
    pub fn by_name(symbol: &'a [u8], dll: &'a [u8]) -> Self {
        let header = ImportObjectHeader {
            version: 0,
            machine: IMAGE_FILE_MACHINE_AMD64,
            time_date_stamp: 0,
            size_of_data: (symbol.len() + dll.len() + 2) as u32,
            ordinal_or_hint: 0,
            flags: ImportObjectHeader::flags_of(IMPORT_OBJECT_CODE, IMPORT_OBJECT_NAME),
        };
        Self {
            header,
            symbol,
            dll,
            export_as: None,
        }
    }

    /// `__imp_` and the symbol: the address table slot's name.
    pub fn slot_symbol(&self) -> Vec<u8> {
        [IMP_PREFIX, self.symbol].concat()
    }

    /// The symbols the member defines: the slot always, and the symbol
    /// itself unless the export is data (code reaches it through a
    /// thunk that jumps through the slot).
    pub fn defined_symbols(&self) -> Vec<Vec<u8>> {
        let mut out = vec![self.slot_symbol()];
        if self.header.kind() != IMPORT_OBJECT_DATA {
            out.push(self.symbol.to_vec());
        }
        out
    }

    /// What the import table asks the loader for.
    pub fn import_by(&self) -> ImportBy<'a> {
        let hint = self.header.ordinal_or_hint;
        let name = match self.header.name_type() {
            IMPORT_OBJECT_ORDINAL => return ImportBy::Ordinal(hint),
            IMPORT_OBJECT_NAME => self.symbol,
            IMPORT_OBJECT_NAME_NOPREFIX => ltrim1(self.symbol),
            IMPORT_OBJECT_NAME_UNDECORATE => {
                let n = ltrim1(self.symbol);
                n.split(|&c| c == b'@').next().unwrap_or(n)
            }
            // IMPORT_OBJECT_NAME_EXPORTAS, the only other type parse takes
            _ => self.export_as.expect("parse reads the export name"),
        };
        ImportBy::Name { name, hint }
    }
}
