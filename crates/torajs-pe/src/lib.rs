//! PE32+ / COFF format vocabulary.
//!
//! The constants and fixed-size records of the Microsoft "PE Format"
//! specification that a 64-bit object reader and image writer meet:
//! the MS-DOS header and stub, the COFF file header, the PE32+
//! optional header and its data directories, section headers, COFF
//! symbols with their section definition and weak external records,
//! the string table, COFF relocations with the x64 types, the import
//! directory, the TLS directory, base relocations, the x64 function
//! table (`RUNTIME_FUNCTION`, `UNWIND_INFO`), and the members of a
//! COFF archive (`.lib`) including import objects. Records are
//! spelled field-for-field so code using them can be audited against
//! `<winnt.h>`; they decode from (`parse`) and encode to (`to_bytes`)
//! their little-endian on-disk form, every `parse` failing with the
//! same [`ParseError`]. Two pieces of an image writer are spelled
//! out too, both pure layout: [`write_headers`] puts the headers and
//! section table at the start of an image, and [`ImportTables`] lays
//! out and encodes the import directory, lookup and address tables
//! and names as one block; both fail with [`WriteError`]. Nothing
//! here knows about any particular
//! reader, writer or linker.
//!
//! `no_std` without `alloc`, no dependencies, no `unsafe`.
//!
//! ```
//! use torajs_pe::{CoffRelocation, CoffSymbol, IMAGE_REL_AMD64_REL32, Name};
//!
//! let r = CoffRelocation { virtual_address: 0x1c, symbol_table_index: 9, kind: IMAGE_REL_AMD64_REL32 };
//! assert_eq!(CoffRelocation::parse(&r.to_bytes()), Ok(r));
//!
//! let sym = CoffSymbol::parse(&[0; CoffSymbol::SIZE]).unwrap();
//! assert_eq!(sym.name(), Name::Long(0));
//! ```

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs, missing_debug_implementations)]

pub mod archive;
pub mod auxiliary;
pub mod basereloc;
pub mod directory;
pub mod dos;
mod error;
pub mod file_header;
pub mod image;
pub mod import;
pub mod import_table;
pub mod optional;
pub mod reloc;
pub mod section;
pub mod strtab;
pub mod symbol;
pub mod tls;
pub mod unwind;

mod le;

pub use archive::*;
pub use auxiliary::*;
pub use basereloc::*;
pub use directory::*;
pub use dos::*;
pub use error::{ParseError, WriteError};
pub use file_header::*;
pub use image::*;
pub use import::*;
pub use import_table::*;
pub use optional::*;
pub use reloc::*;
pub use section::*;
pub use strtab::{Name, StringTable};
pub use symbol::*;
pub use tls::*;
pub use unwind::*;
