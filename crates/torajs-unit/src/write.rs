//! The write side: [`Unit::write`] lays a unit out in the format the
//! crate root describes. Sections are filled in table order and rows
//! in row order, so the names, byte runs and lists come out packed in
//! the order `parse` requires.

use alloc::vec::Vec;

use crate::codes::*;
use crate::model::{ExportTarget, Function, Unit};
use crate::model_reloc::{ProgramName, RelocTarget};
use crate::view::{SECTION_COUNT, Section};
use crate::{HEADER_LEN, MAGIC, NONE, VERSION};

fn u32v(n: usize) -> u32 {
    u32::try_from(n).expect("a unit stays below 4 GiB")
}

fn opt(i: Option<u32>) -> u32 {
    i.unwrap_or(NONE)
}

/// The pools and every section's rows.
struct Out {
    names: Vec<u8>,
    blob: Vec<u8>,
    rows: [Vec<u32>; SECTION_COUNT],
}

impl Out {
    fn name(&mut self, s: &str) -> [u32; 2] {
        let off = u32v(self.names.len());
        self.names.extend_from_slice(s.as_bytes());
        [off, u32v(s.len())]
    }

    fn bytes(&mut self, b: &[u8]) -> [u32; 2] {
        let off = u32v(self.blob.len());
        self.blob.extend_from_slice(b);
        [off, u32v(b.len())]
    }

    fn push(&mut self, section: Section, words: &[u32]) {
        debug_assert_eq!(words.len(), section.width());
        self.rows[section as usize].extend_from_slice(words);
    }

    /// The rows `section` holds; none for the reserved zero-width
    /// section.
    fn count(&self, section: Section) -> u32 {
        let words = self.rows[section as usize].len();
        u32v(words.checked_div(section.width()).unwrap_or(0))
    }

    /// `{ target_kind, a, b }`.
    fn target(&mut self, t: &RelocTarget) -> [u32; 3] {
        let (kind, [a, b]) = match t {
            RelocTarget::Func(i) => (TARGET_FUNC, [*i, 0]),
            RelocTarget::BoxedEntry(i) => (TARGET_BOXED_ENTRY, [*i, 0]),
            RelocTarget::StaticStr(i) => (TARGET_STATIC_STR, [*i, 0]),
            RelocTarget::DynStr(i) => (TARGET_DYN_STR, [*i, 0]),
            RelocTarget::Data(i) => (TARGET_DATA, [*i, 0]),
            RelocTarget::Runtime(name) => (TARGET_RUNTIME, self.name(name)),
            RelocTarget::Program(ProgramName::Named(name)) => {
                (TARGET_PROGRAM_NAMED, self.name(name))
            }
            RelocTarget::Program(ProgramName::Vtable(class)) => {
                (TARGET_PROGRAM_VTABLE, self.name(class))
            }
            RelocTarget::Program(ProgramName::VdDecl(name)) => {
                (TARGET_PROGRAM_VD_DECL, self.name(name))
            }
            RelocTarget::Program(ProgramName::LinkedUnit(name)) => {
                (TARGET_PROGRAM_LINKED_UNIT, self.name(name))
            }
        };
        [kind, a, b]
    }

    /// The sections up to the methods.
    fn fill_declarations(&mut self, u: &Unit) {
        for d in &u.deps {
            let n = self.name(d);
            self.push(Section::Deps, &n);
        }
        for e in &u.exports {
            let [off, len] = self.name(&e.name);
            let (kind, i) = match e.target {
                ExportTarget::Function(i) => (EXPORT_FUNCTION, i),
                ExportTarget::Class(i) => (EXPORT_CLASS, i),
                ExportTarget::Data(i) => (EXPORT_DATA, i),
                ExportTarget::Type(i) => (EXPORT_TYPE, i),
            };
            self.push(Section::Exports, &[off, len, kind, i]);
        }
        for t in &u.types {
            let n = self.name(t);
            self.push(Section::Types, &n);
        }
        let mut start = 0;
        for s in &u.signatures {
            for &ty in s.params.iter().chain(&s.ssa_params) {
                self.push(Section::TypeLists, &[ty]);
            }
            let (n, ssa_n) = (u32v(s.params.len()), u32v(s.ssa_params.len()));
            let ssa = [start + n, ssa_n, s.ssa_ret];
            let row = [
                s.func,
                start,
                n,
                s.ret,
                s.result_repr,
                ssa[0],
                ssa[1],
                ssa[2],
            ];
            self.push(Section::Signatures, &row);
            start += n + ssa_n;
        }
        let mut start = 0;
        for c in &u.classes {
            let [off, len] = self.name(&c.name);
            let n = u32v(c.fields.len());
            let (parent, ctor, drop) = (opt(c.parent), opt(c.ctor), opt(c.drop));
            let (named, generic) = (u32::from(c.is_named), u32::from(c.is_generic));
            let [s_off, s_len] = c.shown.map_or([NONE, 0], |(o, l)| [o, l]);
            let row = [off, len, parent, c.tag, ctor, drop, start, n];
            let row = [&row[..], &[named, generic, s_off, s_len]].concat();
            self.push(Section::Classes, &row);
            start += n;
        }
        for f in u.classes.iter().flat_map(|c| &c.fields) {
            let [off, len] = self.name(&f.name);
            let row = [off, len, f.offset, opt(f.ty), u32::from(f.type_tag)];
            self.push(Section::Fields, &row);
        }
        for m in &u.methods {
            let [off, len] = self.name(&m.name);
            let (kind, is_static) = (m.kind.code(), u32::from(m.is_static));
            let row = [m.class, off, len, m.func, kind, is_static];
            let rest = [m.adapter, opt(m.twin), m.flags.code()];
            self.push(Section::Methods, &[&row[..], &rest].concat());
        }
    }

    /// The sections from the anonymous layouts on.
    fn fill_code(&mut self, u: &Unit) {
        for a in &u.anon_layouts {
            let [off, len] = self.name(&a.shape);
            self.push(Section::AnonLayouts, &[off, len, a.tag]);
        }
        for d in &u.data {
            let [off, len] = self.name(&d.name);
            let [ioff, ilen] = self.bytes(&d.init);
            let row = [off, len, d.size, d.align, ioff, ilen, opt(d.ty)];
            self.push(Section::Data, &row);
        }
        for s in &u.strings {
            let [off, len] = self.bytes(&s.bytes);
            let row = [off, len, u32::from(s.is_latin1), s.length];
            self.push(Section::Strings, &row);
        }
        for f in &u.fn_names {
            let [off, len] = self.name(&f.name);
            self.push(
                Section::FnNames,
                &[f.func, off, len, f.arity, opt(f.source)],
            );
        }
        self.functions(&u.functions);
        for r in &u.data_relocs {
            let [kind, a, b] = self.target(&r.target);
            let row = [r.data, r.offset, r.kind.code(), kind, a, b];
            self.push(Section::DataRelocs, &row);
        }
        for s in &u.scan_facts {
            let [off, len] = self.name(&s.name);
            let [doff, dlen] = self.bytes(&s.data);
            self.push(Section::ScanFacts, &[off, len, doff, dlen]);
        }
    }

    /// The functions, then all their loops, then all their relocations.
    fn functions(&mut self, functions: &[Function]) {
        let (mut loops, mut relocs) = (0, 0);
        for f in functions {
            let [sym_off, sym_len] = self.name(&f.symbol);
            let [code_off, code_len] = self.bytes(&f.code);
            let (n_loops, n_relocs) = (u32v(f.loops.len()), u32v(f.relocs.len()));
            let fr = &f.frame;
            let row = [
                sym_off,
                sym_len,
                code_off,
                code_len,
                fr.alloca_bytes,
                fr.callee_saved_gpr_mask,
                fr.callee_saved_fpr_mask,
                fr.fpr_save_bytes,
                u32::from(fr.uses_calls),
                opt(fr.zeroed),
                fr.in_slots,
                fr.pops,
                loops,
                n_loops,
                relocs,
                n_relocs,
            ];
            self.push(Section::Functions, &row);
            (loops, relocs) = (loops + n_loops, relocs + n_relocs);
        }
        for l in functions.iter().flat_map(|f| &f.loops) {
            self.push(Section::Loops, &[l.start, l.end]);
        }
        for r in functions.iter().flat_map(|f| &f.relocs) {
            let [kind, a, b] = self.target(&r.target);
            self.push(Section::Relocs, &[r.offset, r.kind.code(), kind, a, b]);
        }
    }
}

impl Unit {
    /// The unit's bytes. Indices are written as given; [`UnitView::parse`]
    /// is what checks them.
    ///
    /// # Panics
    ///
    /// When the unit does not fit the format's 32-bit offsets.
    ///
    /// [`UnitView::parse`]: crate::UnitView::parse
    pub fn write(&self) -> Vec<u8> {
        let mut out = Out {
            names: Vec::new(),
            blob: Vec::new(),
            rows: core::array::from_fn(|_| Vec::new()),
        };
        let [name_off, name_len] = out.name(&self.name);
        let [facts_off, facts_len] = out.bytes(&self.target_facts);
        out.fill_declarations(self);
        out.fill_code(self);

        let mut table = Vec::with_capacity(SECTION_COUNT * 2);
        let mut at = HEADER_LEN + SECTION_COUNT * 8;
        for s in Section::ALL {
            table.extend_from_slice(&[u32v(at), out.count(s)]);
            at += out.rows[s as usize].len() * 4;
        }
        let names_off = u32v(at);
        let blob_off = u32v(at + out.names.len());
        let header = [
            VERSION,
            self.isa.code(),
            self.format.code(),
            self.tags.start,
            self.tags.end,
            self.init,
            name_off,
            name_len,
            facts_off,
            facts_len,
            names_off,
            u32v(out.names.len()),
            blob_off,
            u32v(out.blob.len()),
            u32v(SECTION_COUNT),
        ];

        let mut bytes = Vec::with_capacity(at + out.names.len() + out.blob.len());
        bytes.extend_from_slice(MAGIC);
        for w in header {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        bytes.extend_from_slice(&self.source_hash);
        for w in table.iter().chain(out.rows.iter().flatten()) {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        bytes.extend_from_slice(&out.names);
        bytes.extend_from_slice(&out.blob);
        bytes
    }
}
