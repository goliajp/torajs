//! The write side: [`Unit::write`] lays a unit out in the format the
//! crate root describes.

use alloc::vec::Vec;

use crate::codes::*;
use crate::model::{Class, ExportTarget, Function, Reloc, RelocTarget, Signature, Unit};
use crate::view::{SECTION_COUNT, Section};
use crate::{HEADER_LEN, MAGIC, NONE, VERSION};

fn u32v(n: usize) -> u32 {
    u32::try_from(n).expect("a unit stays below 4 GiB")
}

fn opt(i: Option<u32>) -> u32 {
    i.unwrap_or(NONE)
}

/// The pools and every section's rows, filled in table order.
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

    /// The rows `section` holds so far; none for the reserved
    /// zero-width section.
    fn count(&self, section: Section) -> u32 {
        let words = self.rows[section as usize].len();
        u32v(words.checked_div(section.width()).unwrap_or(0))
    }

    fn signature(&mut self, s: &Signature) {
        let start = self.count(Section::TypeLists);
        for &ty in &s.params {
            self.push(Section::TypeLists, &[ty]);
        }
        let n = u32v(s.params.len());
        self.push(
            Section::Signatures,
            &[s.func, start, n, s.ret, s.result_repr],
        );
    }

    fn class(&mut self, c: &Class) {
        let [off, len] = self.name(&c.name);
        let start = self.count(Section::Fields);
        for f in &c.fields {
            let [foff, flen] = self.name(&f.name);
            self.push(Section::Fields, &[foff, flen, f.offset, f.ty]);
        }
        let n = u32v(c.fields.len());
        let row = [off, len, opt(c.parent), c.tag, opt(c.ctor), start, n];
        self.push(Section::Classes, &row);
    }

    fn function(&mut self, f: &Function) {
        let [sym_off, sym_len] = self.name(&f.symbol);
        let [code_off, code_len] = self.bytes(&f.code);
        let loops = self.count(Section::Loops);
        for l in &f.loops {
            self.push(Section::Loops, &[l.start, l.end]);
        }
        let relocs = self.count(Section::Relocs);
        for r in &f.relocs {
            self.reloc(r);
        }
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
            u32v(f.loops.len()),
            relocs,
            u32v(f.relocs.len()),
        ];
        self.push(Section::Functions, &row);
    }

    fn reloc(&mut self, r: &Reloc) {
        let (kind, [a, b]) = match &r.target {
            RelocTarget::Func(i) => (TARGET_FUNC, [*i, 0]),
            RelocTarget::BoxedEntry(i) => (TARGET_BOXED_ENTRY, [*i, 0]),
            RelocTarget::StaticStr(i) => (TARGET_STATIC_STR, [*i, 0]),
            RelocTarget::DynStr(i) => (TARGET_DYN_STR, [*i, 0]),
            RelocTarget::Data(i) => (TARGET_DATA, [*i, 0]),
            RelocTarget::Name(n) => (TARGET_NAME, self.name(n)),
        };
        self.push(Section::Relocs, &[r.offset, r.kind.code(), kind, a, b]);
    }

    /// Every section's rows, as filled from `u`.
    fn fill(&mut self, u: &Unit) {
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
        for s in &u.signatures {
            self.signature(s);
        }
        for c in &u.classes {
            self.class(c);
        }
        for m in &u.methods {
            let [off, len] = self.name(&m.name);
            let row = [
                m.class,
                off,
                len,
                m.func,
                m.kind.code(),
                u32::from(m.is_static),
            ];
            self.push(Section::Methods, &row);
        }
        for a in &u.anon_layouts {
            let [off, len] = self.name(&a.shape);
            self.push(Section::AnonLayouts, &[off, len, a.tag]);
        }
        self.fill_code(u);
    }

    /// The sections the unit's code addresses, from `data` on.
    fn fill_code(&mut self, u: &Unit) {
        for d in &u.data {
            let [off, len] = self.name(&d.name);
            let [ioff, ilen] = self.bytes(&d.init);
            self.push(Section::Data, &[off, len, d.size, d.align, ioff, ilen]);
        }
        for s in &u.strings {
            let [off, len] = self.bytes(&s.bytes);
            let row = [off, len, u32::from(s.is_latin1), s.length];
            self.push(Section::Strings, &row);
        }
        for f in &u.fn_names {
            let [off, len] = self.name(&f.name);
            self.push(Section::FnNames, &[f.func, off, len]);
        }
        for f in &u.functions {
            self.function(f);
        }
        for s in &u.scan_facts {
            let [off, len] = self.name(&s.name);
            let [doff, dlen] = self.bytes(&s.data);
            self.push(Section::ScanFacts, &[off, len, doff, dlen]);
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
        out.fill(self);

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
            self.tag_lo,
            self.tag_hi,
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
