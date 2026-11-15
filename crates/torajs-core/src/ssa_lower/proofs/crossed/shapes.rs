//! Which receivers of an object type read a field by name because the
//! checker noted a cell of another representation behind the field
//! (`Ast::struct_crossings`, `check_assignable::class_crossing`'s
//! `struct_shape`). A receiver whose fields lead a noted sequence may
//! hold a cell noted under it, so it reads the noted fields by name.

use crate::ast::{ExprId, PropKey};
use crate::check_assignable::class_crossing::{Crossed, StructCrossings};
use crate::ssa::{StructId, Type};
use crate::ssa_lower::LowerCtx;

use super::Cross;

impl LowerCtx<'_> {
    /// [`Cross::struct_recv`].
    pub(crate) fn struct_recv(&self, recv: ExprId, name: &str) -> bool {
        self.cross().struct_recv(recv, name)
    }

    /// [`Cross::shape_recv`].
    pub(crate) fn shape_recv(&self, recv: ExprId, name: &str) -> bool {
        self.cross().shape_recv(recv, name)
    }
}

impl Cross<'_> {
    /// Whether a receiver laid out as `fields` reads its field `name`
    /// (some field, for `None`) by name.
    pub(crate) fn struct_crossed(&self, fields: &[&PropKey], name: Option<&str>) -> bool {
        if name.is_some_and(|n| !fields.iter().any(|k| **k == *n)) {
            return false;
        }
        noted_over(&self.ast.struct_crossings, fields).any(|c| match (c, name) {
            (Crossed::All, _) => true,
            (Crossed::Fields(f), Some(n)) => f.iter().any(|k| *k == *n),
            (Crossed::Fields(f), None) => fields.iter().any(|k| f.contains(*k)),
        })
    }

    /// Whether the receiver `recv`, of an object type, reads its field
    /// `name` by name for a note of [`Self::struct_crossed`].
    pub(crate) fn struct_recv(&self, recv: ExprId, name: &str) -> bool {
        self.recv_fields(recv)
            .is_some_and(|fields| self.struct_crossed(&fields, Some(name)))
    }

    /// Whether the field `name` the receiver `recv`, of an object type,
    /// reads by name may hold a cell of a noted shape: a note of
    /// [`Self::struct_crossed`], or a spread literal the run-time walk
    /// built from such a source, whose fields are the source's cells.
    pub(crate) fn shape_recv(&self, recv: ExprId, name: &str) -> bool {
        self.recv_fields(recv).is_some_and(|fields| {
            self.struct_crossed(&fields, Some(name)) || self.open_leads(&fields, Some(name))
        })
    }

    /// The fields of the receiver `recv` in a program with a note, when
    /// it is of an object type laid out by name.
    fn recv_fields(&self, recv: ExprId) -> Option<Vec<&PropKey>> {
        if self.ast.struct_crossings.is_empty() {
            return None;
        }
        let mut ty = self.expr_types.get(&recv);
        while let Some(crate::check::Type::Nullable(t, _)) = ty {
            ty = Some(t);
        }
        let fields: Vec<&PropKey> = match ty {
            Some(crate::check::Type::Struct(fs)) => fs.iter().map(|(k, _)| k).collect(),
            Some(crate::check::Type::ClassRef(i))
                if !self.ast.class_parents.contains_key(i)
                    && !self.ast.iface_slots.witnesses.contains_key(i) =>
            {
                self.layout_of(i)?.iter().map(|(k, _)| k).collect()
            }
            _ => return None,
        };
        Some(fields)
    }

    /// [`Self::struct_crossed`] of the layout `sid`, some field.
    pub(crate) fn struct_crossed_sid(&self, sid: StructId) -> bool {
        if self.ast.struct_crossings.is_empty() {
            return false;
        }
        let Some(own) = self.struct_layouts.get(sid.0 as usize) else {
            return false;
        };
        let fields: Vec<&PropKey> = own.iter().map(|(k, _)| k).collect();
        self.struct_crossed(&fields, None)
    }
}

/// The notes of every sequence of `crossings` that `fields` lead.
fn noted_over<'s>(
    crossings: &'s StructCrossings,
    fields: &'s [&PropKey],
) -> impl Iterator<Item = &'s Crossed> + 's {
    let leads =
        |k: &Vec<PropKey>| k.len() >= fields.len() && fields.iter().zip(k).all(|(f, k)| *f == k);
    (crossings.iter())
        .filter(move |(k, _)| leads(k))
        .map(|(_, c)| c)
}

/// Whether every field of `layout` is read by name: a receiver laid out
/// so reads nothing at an offset, and may hold an object of any layout
/// that has its fields.
pub(crate) fn whole_layout(crossings: &StructCrossings, layout: &[(PropKey, Type)]) -> bool {
    let fields: Vec<&PropKey> = layout.iter().map(|(k, _)| k).collect();
    let notes: Vec<&Crossed> = noted_over(crossings, &fields).collect();
    let by_name =
        |f: &&PropKey| (notes.iter()).any(|c| matches!(c, Crossed::Fields(n) if n.contains(*f)));
    notes.contains(&&Crossed::All) || (!fields.is_empty() && fields.iter().all(by_name))
}
