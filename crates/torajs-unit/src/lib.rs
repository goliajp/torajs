//! The export data of a precompiled builtin unit: one module's machine
//! code, function by function, and what a user program's front end
//! and linker need from it.
//!
//! [`Unit`] is the owned form a builder fills in; [`Unit::write`] lays
//! it out as bytes and [`UnitView::parse`] reads them back as a view
//! whose accessors are slice reads. `parse` checks the header, every
//! extent and every row once (indices, enum codes, UTF-8), so a view
//! never hands out a row that points outside the unit.
//!
//! Layout (little-endian, offsets absolute within the unit):
//!
//! ```text
//!   header    MAGIC(8) version isa format tag_lo tag_hi init
//!             name_off name_len facts_off facts_len
//!             names_off names_len blob_off blob_len n_sections
//!             source_hash(32)
//!   sections  n_sections × { rows_off, n_rows }               (u32 ×2)
//!   rows      each section's rows, fixed width per section    (u32 ×w)
//!   names     every name and annotation, no terminators
//!   blob      machine code, literal string bytes, data
//!             initialisers, scan fact payloads, target facts
//! ```
//!
//! A name is `{ off, len }` into `names`, a byte run `{ off, len }`
//! into `blob`, a list `{ start, count }` into another section's rows,
//! an optional index `u32::MAX` when absent. The sections and their
//! row widths in words, in table order:
//!
//! ```text
//!   deps          2   name
//!   exports       4   name kind index
//!   types         2   annotation
//!   type_lists    1   type
//!   signatures    5   func params(start count) ret result_repr
//!   classes       7   name parent tag ctor fields(start count)
//!   fields        4   name offset type
//!   methods       6   class name func kind is_static
//!   anon_layouts  3   shape tag
//!   data          6   name size align init(bytes)
//!   strings       4   bytes is_latin1 length
//!   fn_names      3   func name
//!   functions    16   symbol code(bytes) frame(8) loops(start count)
//!                     relocs(start count)
//!   loops         2   start end
//!   relocs        5   offset kind target_kind a b
//!   scan_facts    4   name data(bytes)
//!   judgments     0   (reserved, always empty)
//! ```
//!
//! A relocation's target is `a` = an index for the kinds naming a row
//! of the unit and `b` = 0, or `{ a, b }` = a name for a symbol outside
//! it.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod check;
mod codes;
mod error;
mod model;
mod row;
mod rows;
mod to_owned;
mod view;
mod write;

pub use error::UnitError;
pub use model::{
    AnonLayout, Class, DataGlobal, Export, ExportTarget, Field, FnName, Format, Frame, Function,
    Isa, LitString, Loop, Method, MethodKind, Reloc, RelocKind, RelocTarget, ScanFact, Signature,
    Unit,
};
pub use row::{Row, Rows};
pub use rows::{
    AnonLayoutRow, ClassRow, DataRow, DepRow, ExportRow, FieldRow, FnNameRow, FunctionRow,
    MethodRow, RelocRow, RelocTargetRef, ScanFactRow, SignatureRow, StringRow, TypeListRow,
    TypeRow,
};
pub use view::{Section, UnitView};

const MAGIC: &[u8; 8] = b"TRUNIT\0\0";
const VERSION: u32 = 1;
/// The `u32` fields between the magic and the source hash.
const HEADER_WORDS: usize = 15;
const HEADER_LEN: usize = 8 + 4 * HEADER_WORDS + 32;
/// An absent optional index.
const NONE: u32 = u32::MAX;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_reject;
