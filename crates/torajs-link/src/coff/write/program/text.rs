//! `.text`: the user functions, then the relative tables.

use std::collections::HashSet;

use crate::symbol::lt::RelocKind;
use torajs_pe::{IMAGE_REL_AMD64_ADDR64, IMAGE_REL_AMD64_REL32};
use torajs_target::Isa;

use super::{Place, Places, Reloc, Sec, TEXT_AT, To};
use crate::isa_ops::IsaOps;
use crate::isa_x86_64::patch_rel32;
use crate::link_config::LinkConfig;
use crate::user_vtables_layout::{
    UserVtablesLayout, build_user_vtables_payload, compute_user_vtables_layout,
};

pub(super) const FN_ALIGN: u32 = IsaOps::of(Isa::X86_64).fn_align;

/// `int3`, between functions.
const PAD: u8 = 0xcc;

pub(super) struct Text {
    /// Each function's offset, `None` for one without a body.
    pub(super) fn_offs: Vec<Option<u32>>,
    pub(super) vtables: UserVtablesLayout,
}

/// Where each function and relative table of `cfg` lands.
pub(super) fn lay<F>(cfg: &LinkConfig<F>) -> Text {
    let mut cur = 0u32;
    let fn_offs: Vec<Option<u32>> = (cfg.funcs.iter())
        .map(|f| {
            if f.bytes.is_empty() {
                return None;
            }
            let at = cur.next_multiple_of(FN_ALIGN);
            cur = at + u32::try_from(f.bytes.len()).expect("a function under 4 GiB");
            Some(at)
        })
        .collect();
    for v in &cfg.vtable_globals {
        for slot in v.slot_fids.iter().flatten() {
            let i = slot.0 as usize;
            assert!(
                fn_offs.get(i).is_some_and(Option::is_some),
                "table {} names function {i}, which has no body",
                v.sym
            );
        }
    }
    let vtables = compute_user_vtables_layout(&cfg.vtable_globals, cur, TEXT_AT + u64::from(cur));
    Text { fn_offs, vtables }
}

impl Text {
    /// Each function's address in the layouts' terms, 0 for one
    /// without a body.
    pub(super) fn fn_vaddrs(&self) -> Vec<u64> {
        (self.fn_offs.iter())
            .map(|o| o.map_or(0, |o| TEXT_AT + u64::from(o)))
            .collect()
    }

    /// The relative tables' names and offsets.
    pub(super) fn syms(&self) -> impl Iterator<Item = (&str, Sec, u32)> {
        (self.vtables.entries.iter())
            .map(|e| (e.sym.spelled(), Sec::Text, (e.vaddr - TEXT_AT) as u32))
    }

    /// The functions a runtime member reaches by name, the entry with
    /// them: the first with a body of each name.
    pub(super) fn faces<'c, F>(
        &'c self,
        cfg: &'c LinkConfig<F>,
    ) -> impl Iterator<Item = (&'c crate::symbol::Symbol, Sec, u32, bool)> {
        let mut seen = HashSet::new();
        (cfg.funcs.iter().zip(&self.fn_offs))
            .filter_map(|(f, off)| Some((f, (*off)?)))
            .filter(|(f, _)| f.exported || *f.name.symbol() == cfg.entry)
            .filter(move |(f, _)| seen.insert(f.name.spelled()))
            .map(|(f, off)| (f.name.symbol(), Sec::Text, off, true))
    }

    /// The relative tables the runtime reads by name.
    pub(super) fn table_faces(
        &self,
    ) -> impl Iterator<Item = (&crate::symbol::Symbol, Sec, u32, bool)> {
        self.vtables
            .entries
            .iter()
            .filter(|entry| entry.sym.symbol().made() == crate::symbol::Made::StandIn)
            .map(|entry| {
                (
                    entry.sym.symbol(),
                    Sec::Text,
                    (entry.vaddr - TEXT_AT) as u32,
                    false,
                )
            })
    }

    /// The section's bytes, every function's relocation into `.text`
    /// resolved, and the relocations left to the link.
    pub(super) fn bytes<F>(
        &self,
        cfg: &LinkConfig<F>,
        places: &Places<'_>,
    ) -> (Vec<u8>, Vec<Reloc>) {
        let mut out = Vec::new();
        let mut relocs = Vec::new();
        for (f, off) in cfg.funcs.iter().zip(&self.fn_offs) {
            let Some(off) = *off else { continue };
            out.resize(off as usize, PAD);
            out.extend_from_slice(&f.bytes);
            for r in &f.relocs {
                let at = off + r.byte_offset;
                relocate(&mut out, at, &r.kind, places.of(&r.kind), &mut relocs);
            }
        }
        let fn_vaddrs = self.fn_vaddrs();
        out.extend_from_slice(&build_user_vtables_payload(&self.vtables, &fn_vaddrs));
        (out, relocs)
    }
}

/// The site `at` of `code`, a relocation of `kind` to `place`: patched
/// when `place` is in `.text`, else rewritten for COFF and its
/// relocation pushed to `out`.
fn relocate(code: &mut [u8], at: u32, kind: &RelocKind, place: Place<'_>, out: &mut Vec<Reloc>) {
    let site = at as usize;
    let (kind, to) = match kind {
        RelocKind::CallSite { .. } | RelocKind::Pc32 { .. } => {
            let field: &mut [u8; 4] = (&mut code[site..site + 4])
                .try_into()
                .expect("a 4-byte field");
            let to = match place {
                Place::In(Sec::Text, off) => {
                    patch_rel32(field, u64::from(at), u64::from(off));
                    return;
                }
                Place::In(sec, off) => {
                    *field = coff_rel32(*field, off);
                    To::Sec(sec)
                }
                Place::Extern(name) => {
                    *field = coff_rel32(*field, 0);
                    To::Name(name.clone())
                }
            };
            (IMAGE_REL_AMD64_REL32, to)
        }
        RelocKind::AbsPtr64 { .. } => {
            let (to, value) = match place {
                Place::In(sec, off) => (To::Sec(sec), u64::from(off)),
                Place::Extern(name) => (To::Name(name.clone()), 0),
            };
            code[site..site + 8].copy_from_slice(&value.to_le_bytes());
            (IMAGE_REL_AMD64_ADDR64, to)
        }
        RelocKind::Page21 { .. } | RelocKind::PageOff12 { .. } => {
            unreachable!("aarch64 relocation past isa_relocs::check_relocs: {kind:?}")
        }
    };
    out.push(Reloc { at, kind, to });
}

/// A rel32 `field` holding the ELF addend `A` (`S + A - P`), as the
/// `IMAGE_REL_AMD64_REL32` field of a target `off` bytes past its
/// symbol: the link reads the field as `A + 4`, counting from the
/// field's end.
pub(super) fn coff_rel32(field: [u8; 4], off: u32) -> [u8; 4] {
    let a = i64::from(i32::from_le_bytes(field)) + 4 + i64::from(off);
    i32::try_from(a)
        .expect("a target within 2 GiB of its symbol")
        .to_le_bytes()
}
