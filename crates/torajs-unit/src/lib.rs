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
//! Layout (little-endian, offsets absolute within the unit). Every
//! region follows the one before it with no gap, so a unit has exactly
//! one byte form and writing [`UnitView::to_unit`] gives back the
//! parsed bytes:
//!
//! ```text
//!   header    MAGIC(8) version isa format tag_start tag_end init
//!             name_off name_len facts_off facts_len
//!             names_off names_len blob_off blob_len n_sections
//!             source_hash(32)
//!   sections  n_sections × { rows_off, n_rows }               (u32 ×2)
//!   rows      each section's rows, fixed width per section    (u32 ×w)
//!   names     the unit name, then every row name in row order
//!   blob      target facts, then every row byte run in row order
//! ```
//!
//! A name is `{ off, len }` into `names`, a byte run `{ off, len }`
//! into `blob`, a list `{ start, count }` into another section's rows,
//! an optional index `u32::MAX` when absent. Names and byte runs are
//! laid out in section order, row order, each starting where the one
//! before ended; a list starts where the owner's previous list ended,
//! and a section's lists together cover all its target's rows. The
//! sections and their row widths in words, in table order:
//!
//! ```text
//!   deps          2   name
//!   exports       4   name kind index
//!   types         2   annotation
//!   type_lists    1   type
//!   signatures    8   func params(start count) ret result_repr
//!                     ssa_params(start count) ssa_ret
//!   classes      12   name parent tag ctor drop fields(start count)
//!                     is_named is_generic shown(off len)
//!   fields        5   name offset type type_tag
//!   methods       9   class name func kind is_static adapter twin
//!                     flags
//!   anon_layouts  3   shape tag
//!   data          7   name size align init(bytes) type
//!   strings       4   bytes is_latin1 length
//!   fn_names      5   func name arity source
//!   functions    16   symbol code(bytes) frame(8) loops(start count)
//!                     relocs(start count)
//!   loops         2   start end
//!   relocs        5   offset kind target_kind a b
//!   data_relocs   6   data offset kind target_kind a b
//!   scan_facts    4   name data(bytes)
//!   judgments     0   (reserved, always empty)
//! ```
//!
//! A relocation's target is `a` = an index for the kinds naming a row
//! of the unit and `b` = 0, or `{ a, b }` = a name for a symbol outside
//! it. The unit's class tags are `tag_start..tag_end`, empty when the
//! two are equal. A signature's two lists follow one another in the
//! type lists, the SSA spellings after the annotations; a class's
//! `shown` is a byte range of its name, `off` = `u32::MAX` and
//! `len` = 0 when absent; a method's `flags` are bit 0 this-free,
//! bit 1 twin-primary, bit 2 declared-here, bit 3 touches-private.
//!
//! # Changes
//!
//! A unit of another version does not parse; each version changes the
//! public model with the layout, and the model's structs keep every
//! field public so that a builder outside this crate can fill them in.
//!
//! - 4: [`FnName`] and [`FnNameRow`] gain `arity` and `source`; a
//!   `fn_names` row is 5 words wide.
//! - 6: a [`Signature`]'s `params` and `ret` are what the declaration
//!   its function compiled from writes: one per parameter of it, the
//!   hidden ones (receiver, `new.target`, argument vector) included,
//!   an empty string for one it writes none for. The layout is the
//!   same, but a reader of the earlier meaning would count other
//!   parameters, so a version 5 unit does not parse.
//! - 7: external relocation targets carry a logical runtime name or
//!   a program name with its source. Version 6 units do not parse.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod check;
mod codes;
mod error;
mod model;
mod model_reloc;
mod row;
mod rows;
mod rows_reloc;
mod to_owned;
mod view;
mod write;

pub use error::UnitError;
pub use model::{
    AnonLayout, Class, DataGlobal, DataReloc, Export, ExportTarget, Field, FnName, Format, Frame,
    Function, Isa, LitString, Loop, Method, MethodFlags, MethodKind, ScanFact, Signature, Unit,
};
pub use model_reloc::{ProgramName, Reloc, RelocKind, RelocTarget};
pub use row::{Row, Rows};
pub use rows::{
    AnonLayoutRow, ClassRow, DataRow, DepRow, ExportRow, FieldRow, FnNameRow, FunctionRow,
    MethodRow, ScanFactRow, SignatureRow, StringRow, TypeListRow, TypeRow,
};
pub use rows_reloc::{DataRelocRow, RelocRow, RelocTargetRef};
pub use view::{Section, UnitView, header_source_hash};

const MAGIC: &[u8; 8] = b"TRUNIT\0\0";
const VERSION: u32 = 7;
/// The `u32` fields between the magic and the source hash.
const HEADER_WORDS: usize = 15;
const HEADER_LEN: usize = 8 + 4 * HEADER_WORDS + 32;
/// An absent optional index.
const NONE: u32 = u32::MAX;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_layout;
#[cfg(test)]
mod tests_reject;
