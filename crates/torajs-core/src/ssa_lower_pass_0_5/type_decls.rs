//! The declared types of pass 0.5, resolved in two phases: every
//! generic declaration first, then a placeholder sid (or, for a bare
//! alias, the underlying type) for each plain declaration, then each
//! placeholder's layout parsed and interned.

use std::collections::{HashMap, HashSet};

use crate::ast::type_ann::{alias::alias_target, fnsig::has_rest};
use crate::ast::{Ast, GenericStructDecls, PropKey, Stmt};
use crate::ssa::{self, Type};
use crate::ssa_lower_parse_type::{parse_struct_field_type, parse_type};

pub(super) struct TypeDecls {
    pub(super) aliases: HashMap<String, Type>,
    pub(super) arr_layouts: ssa::ArrLayouts,
    pub(super) fn_sigs: ssa::FnSigs,
    pub(super) generic_struct_decls: GenericStructDecls,
    pub(super) struct_layouts: Vec<Vec<(PropKey, Type)>>,
    pub(super) inst_memo: crate::ssa_lower_parse_type::InstMemo,
}

type Fields = [(PropKey, String)];

impl TypeDecls {
    pub(super) fn resolve(
        ast: &Ast,
        widths: &crate::num_width::WidthTable,
        struct_layouts: Vec<Vec<(PropKey, Type)>>,
    ) -> Self {
        let mut d = TypeDecls {
            aliases: HashMap::new(),
            arr_layouts: ssa::ArrLayouts::default(),
            fn_sigs: ssa::FnSigs::default(),
            generic_struct_decls: generic_decls(ast),
            struct_layouts,
            inst_memo: Default::default(),
        };
        let class_sids = d.reserve(ast);
        // Reserved sids whose layout has not been written yet — excluded
        // from the intern candidates (an aliased class's slot stays
        // pending forever: it is empty and nothing references it).
        let mut pending_reserved: HashSet<u32> = class_sids.values().map(|s| s.0).collect();
        for (name, fields) in plain_decls(ast) {
            // already handled in the placeholder pass for bare aliases;
            // skip here to avoid accidentally finalizing a struct layout
            if is_bare_alias(fields) {
                continue;
            }
            let layout = d.layout(ast, widths, name, fields);
            let layouts = &mut d.struct_layouts;
            let sid = class_sids[name];
            intern_or_finalize(
                name,
                layout,
                sid,
                layouts,
                &mut d.aliases,
                &mut pending_reserved,
            );
        }
        d
    }

    /// A placeholder sid for each plain declaration; a bare alias
    /// resolves to its underlying type instead.
    fn reserve(&mut self, ast: &Ast) -> HashMap<String, ssa::StructId> {
        let mut class_sids = HashMap::new();
        for (name, fields) in plain_decls(ast) {
            if is_bare_alias(fields) {
                // a variadic fn-type alias has no SSA shape yet: skip
                // registration so a declared-but-unused alias stays
                // inert while any use keeps the loud unknown-type reject
                if has_rest(&fields[0].1) {
                    continue;
                }
                let ty = parse_type(
                    Some(fields[0].1.as_str()),
                    &self.aliases,
                    &mut self.arr_layouts,
                    &mut self.fn_sigs,
                    &self.generic_struct_decls,
                    &mut self.struct_layouts,
                    &mut self.inst_memo,
                );
                self.aliases.insert(name.clone(), ty);
                continue;
            }
            let sid = ssa::StructId(self.struct_layouts.len() as u32);
            self.struct_layouts.push(Vec::new());
            class_sids.insert(name.clone(), sid);
            self.aliases.insert(name.clone(), Type::Obj(sid));
        }
        class_sids
    }

    /// The parsed layout of one plain declaration.
    fn layout(
        &mut self,
        ast: &Ast,
        widths: &crate::num_width::WidthTable,
        name: &String,
        fields: &Fields,
    ) -> Vec<(PropKey, Type)> {
        // W4 — class field widths join over all instances through
        // the nominal Class key. D5 — cyclic plain aliases take
        // the same nominal widths (their reserved sid closes the
        // recursion right here; see num_width/alias.rs). F3 —
        // generator `__step_*` aliases too, so the state machine's
        // value slot width joins over every yielded expression.
        // Other plain aliases widen per consuming slot instead.
        let class_key = (ast.class_parents.contains_key(name) || widths.is_nominal_alias(name))
            .then(|| crate::num_width::SlotKey::Class(name.clone()));
        let mut layout = Vec::with_capacity(fields.len());
        for (fname, fty_ann) in fields {
            let plain_optional = ast.optional_members.plain_at(name, fname);
            let mut ty = parse_struct_field_type(
                fty_ann.as_str(),
                plain_optional,
                &self.aliases,
                &mut self.arr_layouts,
                &mut self.fn_sigs,
                &self.generic_struct_decls,
                &mut self.struct_layouts,
                &mut self.inst_memo,
            );
            if let Some(ck) = &class_key {
                ty = super::class_field_width::widen_class_field(
                    ty,
                    ck,
                    fname,
                    fty_ann,
                    widths,
                    &mut self.arr_layouts,
                    &mut self.struct_layouts,
                    &mut self.fn_sigs,
                );
            }
            layout.push((fname.clone(), ty));
        }
        layout
    }
}

/// Every generic declaration: a bare alias may instantiate one
/// (`type R = Box<number>`) wherever it is declared.
fn generic_decls(ast: &Ast) -> GenericStructDecls {
    let mut decls: GenericStructDecls = HashMap::new();
    for stmt in &ast.stmts {
        if let Stmt::TypeDecl {
            name,
            type_params,
            fields,
            ..
        } = stmt
            && !type_params.is_empty()
        {
            decls.insert(
                name.clone(),
                ast.generic_struct_decl(name, type_params, fields),
            );
        }
    }
    decls
}

/// The declarations without type parameters, in source order.
fn plain_decls(ast: &Ast) -> impl Iterator<Item = (&String, &Fields)> {
    ast.stmts.iter().filter_map(|stmt| match stmt {
        Stmt::TypeDecl {
            name,
            type_params,
            fields,
            ..
        } if type_params.is_empty() => Some((name, fields.as_slice())),
        _ => None,
    })
}

/// A bare type alias (`type ID = number`), as the parser encodes it.
fn is_bare_alias(fields: &Fields) -> bool {
    alias_target(fields).is_some()
}

/// Settle a declared class's freshly parsed layout: intern onto an
/// existing FINALIZED layout that matches (alias `name` to that sid and
/// leave the reserved slot empty — harmless, nothing references it), or
/// write it into the reserved slot.
///
/// A reserved slot that has not been finalized yet is an empty `Vec`
/// indistinguishable from a genuinely empty layout, so a zero-field
/// class declared ahead of any other class used to intern onto its
/// NEIGHBOUR's still-empty slot — which the neighbour then filled with
/// its own fields. `class A {}` + `class B { v = 7 }` gave `A`
/// instances B's layout: `new A()` printed `v: 0`, and the runtime drop
/// walked B's child offsets over A's smaller block (rotation 497 — the
/// iterator-helpers SIGBUS and the inspect `v: 0` drift behind the
/// injection-reachability gate were both this; the injected Error
/// family had merely kept user classes off the last-declared position
/// where the collision cannot happen). `pending_reserved` is the set
/// of reserved sids not yet written; an aliased class's slot stays in
/// it forever (empty, unreferenced) and never becomes a candidate.
fn intern_or_finalize(
    name: &str,
    layout: Vec<(PropKey, Type)>,
    reserved_sid: ssa::StructId,
    struct_layouts: &mut [Vec<(PropKey, Type)>],
    aliases: &mut HashMap<String, Type>,
    pending_reserved: &mut HashSet<u32>,
) {
    let found = struct_layouts.iter().enumerate().find_map(|(i, ex)| {
        let i = i as u32;
        (i != reserved_sid.0 && !pending_reserved.contains(&i) && *ex == layout)
            .then_some(ssa::StructId(i))
    });
    if let Some(canonical) = found {
        aliases.insert(name.to_string(), Type::Obj(canonical));
    } else {
        struct_layouts[reserved_sid.0 as usize] = layout;
        pending_reserved.remove(&reserved_sid.0);
    }
}
