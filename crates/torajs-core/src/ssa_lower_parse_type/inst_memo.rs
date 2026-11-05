//! The generic-instantiation memo: one nominal sid per instantiation
//! key (`"Box<number>"`) for the whole of `lower()`.
//!
//! A field may instantiate its own class with a larger argument
//! (`class L<T> { next: L<T[]> | null }`), whose layers never repeat a
//! key. Such a key is reserved but its layout is left empty (deferred)
//! until something names it outside its parent's expansion; the
//! growth test is the checker's (`check_type_ann::generic`).

use std::collections::HashMap;

use crate::ast::{ExprId, GenericStructDecls, PropKey};
use crate::check;
use crate::ssa::{StructId, Type};

#[derive(Default)]
pub(crate) struct InstMemo {
    sids: HashMap<String, StructId>,
    in_flight: Vec<String>,
    deferred: HashMap<StructId, String>,
}

impl InstMemo {
    fn get(&self, key: &str) -> Option<StructId> {
        self.sids.get(key).copied()
    }

    fn insert(&mut self, key: String, sid: StructId) {
        self.sids.insert(key, sid);
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&String, &StructId)> {
        self.sids.iter()
    }

    /// Does `key` (head before `open_idx`) grow past an in-flight key
    /// of the same head ([`crate::check_type_ann::grows_from`])?
    fn grows(&self, key: &str, open_idx: usize) -> bool {
        (self.in_flight.iter()).any(|k| crate::check_type_ann::grows_from(key, open_idx, k))
    }

    pub(crate) fn is_deferred(&self, sid: StructId) -> bool {
        self.deferred.contains_key(&sid)
    }

    fn has_deferred(&self) -> bool {
        !self.deferred.is_empty()
    }

    fn deferred_key(&self, key: &str) -> bool {
        self.get(key).is_some_and(|sid| self.is_deferred(sid))
    }

    /// Reserve-first (mirror of the non-generic V3-05 phase-1
    /// reserved-sid scheme, and of the checker's in-flight ClassRef
    /// back-edge): `Ok(sid)` when `key`'s layout is to be written now
    /// into `sid`, with `key` entered in flight until [`Self::leave`];
    /// `Err(sid)` when it is written, being written (a recursive alias
    /// `type Rec<T> = { next: Rec<T> | null }` mentions its own key while
    /// its fields are parsed) or deferred. Every mention of one key shares
    /// one nominal sid for the whole `lower()` (no structural interning
    /// of instantiations, rustc-style). A key that grows past one of its
    /// own head in flight is only reserved; its layout is written the
    /// first time it is named outside that expansion.
    pub(crate) fn claim(
        &mut self,
        key: &str,
        open_idx: usize,
        struct_layouts: &mut Vec<Vec<(PropKey, Type)>>,
    ) -> Result<StructId, StructId> {
        let sid = if let Some(sid) = self.get(key) {
            if !self.is_deferred(sid) || self.grows(key, open_idx) {
                return Err(sid);
            }
            self.deferred.remove(&sid);
            sid
        } else {
            let sid = StructId(struct_layouts.len() as u32);
            struct_layouts.push(Vec::new());
            self.insert(key.to_string(), sid);
            if self.grows(key, open_idx) {
                self.deferred.insert(sid, key.to_string());
                return Err(sid);
            }
            sid
        };
        self.in_flight.push(key.to_string());
        Ok(sid)
    }

    pub(crate) fn leave(&mut self) {
        self.in_flight.pop();
    }
}

/// Write the layout of every deferred key some expression's type
/// names: those are the layers a program actually reaches. Each written
/// layout may defer its own grown field, so this repeats until no named
/// key is left deferred.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_named(
    expr_types: &HashMap<ExprId, check::Type>,
    aliases: &HashMap<String, Type>,
    arr_layouts: &mut crate::ssa::ArrLayouts,
    fn_sigs: &mut crate::ssa::FnSigs,
    generic_struct_decls: &GenericStructDecls,
    struct_layouts: &mut Vec<Vec<(PropKey, Type)>>,
    inst_memo: &mut InstMemo,
) {
    while inst_memo.has_deferred() {
        let mut keys = Vec::new();
        for ty in expr_types.values() {
            collect_deferred(ty, inst_memo, &mut keys);
        }
        if keys.is_empty() {
            return;
        }
        // sid numbering follows fill order
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            super::parse_type(
                Some(&key),
                aliases,
                arr_layouts,
                fn_sigs,
                generic_struct_decls,
                struct_layouts,
                inst_memo,
            );
        }
    }
}

fn collect_deferred(ty: &check::Type, memo: &InstMemo, out: &mut Vec<String>) {
    use check::Type as T;
    match ty {
        T::ClassRef(key) if memo.deferred_key(key) => out.push(key.clone()),
        T::Array(t) | T::Nullable(t, _) | T::Rest(t) | T::MapIter(t) => {
            collect_deferred(t, memo, out)
        }
        T::Map(k, v) => {
            collect_deferred(k, memo, out);
            collect_deferred(v, memo, out);
        }
        T::Union(ts) => ts.iter().for_each(|t| collect_deferred(t, memo, out)),
        T::Function(args, ret) => {
            args.iter().for_each(|t| collect_deferred(t, memo, out));
            collect_deferred(ret, memo, out);
        }
        T::Struct(fields) => fields
            .iter()
            .for_each(|(_, t)| collect_deferred(t, memo, out)),
        _ => {}
    }
}
