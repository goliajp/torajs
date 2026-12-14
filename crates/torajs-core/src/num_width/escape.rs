//! W-ESC — typed-container any-escape faces (RFC
//! 20260706-typed-arr-any-escape, B1).
//!
//! A typed `Array<T>` that flows into an `any`-annotated slot
//! (`const u: any = t` / any param / any return / `any[]` element)
//! crosses into the runtime `any` world, where JS semantics allow
//! element-kind transitions (`u[0] = "s"` on a `number[]` alias) that
//! the typed tier's raw-slot loads cannot observe. The alloc site
//! itself must therefore re-intern with an Any element (NaN-box
//! slots) — decided at module level over the same container alias
//! classes W4 uses, so caller / callee / global faces never drift
//! (K.3 lesson).
//!
//! Seeds are the any-annotated slot keys themselves — the annotation
//! IS the escape sink. A container reaching such a slot shares its
//! alias class through the existing guarded-alias / container-channel
//! unions; a class no container ever reaches is simply never asked
//! about at the widen site. Conservative direction: an escaped class
//! demotes every array in it — repr cost only, never correctness
//! (same bias as the `by_name` broadcast).

use crate::ssa::id_hash::HashMap;

use super::alias::named_ref;
use super::{Analysis, Scope, SlotKeyId};
use crate::ast::type_ann::alias::alias_target;
use crate::ast::{Ast, Expr, ExprId, PropKey, Stmt};

mod sinks;
mod spellings;

pub(super) use spellings::split_inst_args;
use spellings::{
    holds_undefined_number, is_any_face, map_value_escapes, union_elem_depth, union_members,
};

/// Non-generic `type` / `interface` / class bodies by name — the
/// field faces an annotation naming one of them carries.
pub(super) type StructDecls = HashMap<String, Vec<(PropKey, String)>>;

/// How deep a struct annotation's field faces are followed. A named
/// type already on the path stops the descent too, so this only caps
/// long chains of distinct nested types.
const STRUCT_NEST_CAP: usize = 6;

/// The declared faces annotations name, and the dictionary faces the
/// walk meets (seeded after the classes join).
pub(crate) struct Faces {
    pub(super) decls: StructDecls,
    pub(super) dicts: sinks::DictFaces,
}

impl Faces {
    pub(super) fn of(ast: &Ast) -> Faces {
        let decls = collect_struct_decls(ast);
        Faces {
            decls,
            dicts: Default::default(),
        }
    }
}

fn collect_struct_decls(ast: &Ast) -> StructDecls {
    let mut out = HashMap::default();
    for stmt in &ast.stmts {
        if let Stmt::TypeDecl {
            name,
            type_params,
            fields,
            ..
        } = stmt
            && type_params.is_empty()
        {
            out.insert(name.clone(), fields.clone());
        }
    }
    out
}

impl<'a> Analysis<'a> {
    /// Record `key` as an any-escape sink when its annotation face
    /// spells a `Type::Any` source (`any` / `unknown` / `object` —
    /// the same set `parse_type` folds to Any). Depth-wrapped so
    /// `box: any[]` seeds the element point (values stored INTO the
    /// box escape) and the box point itself (a typed array handed to
    /// the box is written values of any kind through it).
    /// A struct-shaped face (`{ v: any }`, an interface, a class, an
    /// alias of one) seeds each field point whose own face is a sink:
    /// a container stored into `o.v` reaches the any world through it.
    /// `holders` is false for a face the compiler spelled (an
    /// any-widened clone's `any[]` parameter, a rest parameter): its
    /// arrays are the program's typed ones re-viewed, not handed to a
    /// slot the program declared writable with any value.
    pub(super) fn seed_any_face(&mut self, key: SlotKeyId, ann: &str, holders: bool) {
        self.seed_any_face_on_path(key, ann, &mut Vec::new(), false, holders);
    }

    /// An any face on the slot itself seeds both tables; a face found
    /// by descending a struct annotation (`field`) goes to
    /// `escape_only_seeds`: it demotes the containers held in that
    /// field, but it is not a number slot of the program's and must
    /// not seed the F64 fixpoint (a generator's `value: any` step
    /// field would otherwise widen every yielded integer).
    fn push_any_seed(&mut self, k: SlotKeyId, field: bool) {
        if field {
            self.escape_only_seeds.push(k);
        } else {
            self.any_seeds.push(k);
        }
    }

    fn seed_any_face_on_path(
        &mut self,
        key: SlotKeyId,
        ann: &str,
        path: &mut Vec<String>,
        field: bool,
        holders: bool,
    ) {
        if holds_undefined_number(ann) {
            self.seeds.push(key);
            return;
        }
        if map_value_escapes(ann) {
            self.push_any_seed(key, field);
            return;
        }
        if let Some(face) = sinks::new_face(ann) {
            self.seed_new_sink(key, (ann, face), path, holders);
            return;
        }
        if let Some(fields) = crate::ast_collect_fn_closure_init::parse_inlobj_field_anns(ann) {
            let fields: Vec<(PropKey, String)> = fields
                .into_iter()
                .map(|(f, a)| (PropKey::from(f), a))
                .collect();
            self.seed_field_faces(key, &fields, path, holders);
            return;
        }
        // A union slot holds whichever member's value it is handed, so
        // every member's faces apply to it (`xs: (string | number)[] |
        // any[]` writes values of any kind through the `any[]` member).
        if let Some(members) = union_members(ann) {
            for m in members {
                self.seed_any_face_on_path(key, m, path, field, holders);
            }
            return;
        }
        // An array whose element face is a union (`(string | number)[]`)
        // is written values of more than one kind: a typed array handed
        // to it takes the other kinds through it, as through `any[]`.
        if let Some(depth) = union_elem_depth(ann) {
            if holders {
                let mut h = key;
                for _ in 1..depth {
                    h = self.keys.elem(h);
                }
                self.escape_only_seeds.push(h);
            }
            return;
        }
        let Some((base, depth)) = named_ref(ann) else {
            return;
        };
        let mut k = key;
        let mut holder = None;
        for _ in 0..depth {
            holder = Some(k);
            k = self.keys.elem(k);
        }
        if is_any_face(base) {
            self.push_any_seed(k, field);
            // the array whose elements the face spells `any` is written
            // values of any kind (`xs.push("s")` through `xs: any[]`),
            // so a typed array reaching that slot escapes as it would
            // through `any`; it is no number slot of the program's
            if let Some(h) = holder.filter(|_| holders) {
                self.escape_only_seeds.push(h);
            }
            return;
        }
        // A type already on the path has its fields seeded by the outer
        // visit (the cyclic ones join nominally through `Class`).
        if path.iter().any(|p| p == base) {
            return;
        }
        // A desugar-spelled class (a generator state class with its
        // hoisted locals as `any` fields) is a compiler slot, not a
        // face the program hands to the any world.
        if base.starts_with("__") {
            return;
        }
        let Some(fields) = self.struct_fields(base) else {
            return;
        };
        // Too deep to follow field by field: demote the whole struct
        // point instead; propagation then reaches every field under it.
        if path.len() >= STRUCT_NEST_CAP {
            self.push_any_seed(k, field);
            return;
        }
        path.push(base.to_string());
        match alias_target(&fields) {
            Some(target) => self.seed_any_face_on_path(k, target, path, field, holders),
            None => self.seed_field_faces(k, &fields, path, holders),
        }
        path.pop();
    }

    fn seed_field_faces(
        &mut self,
        key: SlotKeyId,
        fields: &[(PropKey, String)],
        path: &mut Vec<String>,
        holders: bool,
    ) {
        for (f, fann) in fields {
            let fk = self.keys.field(key, f);
            self.seed_any_face_on_path(fk, fann, path, true, holders);
        }
    }

    /// Class and nominal-alias field faces, seeded once on the type's
    /// own aggregation point: every instance joins `Class(C)`, so an
    /// unannotated `new C()` whose `v: any` field receives a
    /// container is covered without any slot naming `C`.
    pub(super) fn seed_nominal_field_faces(&mut self) {
        let mut names: Vec<String> = self.classes.clone();
        names.extend(self.nominal_aliases.iter().cloned());
        names.sort();
        names.dedup();
        for n in names {
            if n.starts_with("__") {
                continue;
            }
            if let Some(fields) = self.faces.decls.get(&n).cloned() {
                let mut path = vec![n.clone()];
                self.seed_field_faces(self.keys.class(&n), &fields, &mut path, true);
            }
        }
    }

    /// Fields of a non-generic declaration, or of a generic one
    /// instantiated by `base` (`Box<number>`) with its arguments
    /// substituted.
    fn struct_fields(&self, base: &str) -> Option<Vec<(PropKey, String)>> {
        if let Some(f) = self.faces.decls.get(base) {
            return Some(f.clone());
        }
        let open = base.find('<')?;
        let (params, fields, _) = self.generic_decls.get(&base[..open])?;
        let args = split_inst_args(base[open + 1..].strip_suffix('>')?);
        if args.len() != params.len() {
            return None;
        }
        let subst: Vec<(String, String)> = params
            .iter()
            .cloned()
            .zip(args.iter().map(|a| a.to_string()))
            .collect();
        Some(
            fields
                .iter()
                .map(|(f, a)| {
                    (
                        f.clone(),
                        crate::ast::type_ann::subst::substitute_in_ann(a, &subst),
                    )
                })
                .collect(),
        )
    }

    /// `e as T` re-views `e`'s own value as `T`, so `T`'s any faces
    /// apply to `e`'s container class the way an annotated slot's do —
    /// with one difference: an any-typed array target (`xs as any[]`)
    /// re-views `xs` itself, not its elements. Only the outermost
    /// target counts: `xs as unknown as number[]` hands the value back
    /// to the typed world, and the inner casts are walked through.
    pub(super) fn walk_cast(&mut self, operand: ExprId, ann: &str, scope: &Scope) {
        let mut inner = operand;
        while let Expr::As { expr, .. } = self.ast.get_expr(inner) {
            inner = *expr;
        }
        let any_target = named_ref(ann).is_some_and(|(b, _)| is_any_face(b));
        let struct_target = !any_target
            && (crate::ast_collect_fn_closure_init::parse_inlobj_field_anns(ann).is_some()
                || named_ref(ann).is_some_and(|(b, _)| self.struct_fields(b).is_some())
                || sinks::new_face(ann).is_some());
        // A cast reads the value; it writes nothing back into the
        // operand's own slot, so a scalar operand keeps its width (the
        // generator desugar yields through `v as any`, and the F64
        // seed widened every yielded integer). Escape only.
        if (any_target || struct_target)
            && let Some(k) = self.container_key_of(inner, scope)
        {
            if any_target {
                self.escape_only_seeds.push(k);
            } else {
                self.seed_any_face_on_path(k, ann, &mut Vec::new(), true, true);
            }
        }
        self.walk_expr(inner, scope);
    }
}

#[cfg(test)]
#[path = "escape_tests.rs"]
mod tests;
