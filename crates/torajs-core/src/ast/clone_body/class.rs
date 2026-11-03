//! Class-declaration clone: a cloned `ClassDecl` mints its own decl id
//! and registers itself as a second owner of the source's computed-member
//! sentinels.

use super::BodyCloner;
use crate::ast::{ClassCtor, ClassMethod, StaticField, StaticInit, Stmt};

impl BodyCloner<'_> {
    pub(super) fn clone_class_decl(&mut self, s: &Stmt) -> Stmt {
        let Stmt::ClassDecl {
            name,
            decl_id: src_id,
            type_params,
            parent,
            is_abstract,
            fields,
            static_init,
            ctor,
            methods,
            static_methods,
        } = s
        else {
            unreachable!("caller matched ClassDecl");
        };
        // RFC 20260921 — MINT, never copy: the clone is a second
        // declaration, and sharing the source's id would trade a name
        // collision for an id collision (the very thing the id exists
        // to rule out). The side-table rows keyed by the source id are
        // not copied with it — a cloned class re-registers its own.
        let decl_id = self.ast.mint_class_decl_id();
        // a `declare` field is marked by its declaration, so the clone's
        // fields keep the source's marks under the new id
        let declared = &mut self.ast.field_modifiers.declared;
        let marks: Vec<_> = (declared.iter())
            .filter(|(d, _)| d == src_id)
            .map(|(_, f)| (decl_id, f.clone()))
            .collect();
        declared.extend(marks);
        // The body was copied verbatim, member names included, so this
        // clone declares the SAME `__ccm_<n>__` sentinels the source
        // did — register it as a second owner of each, or pass 3 would
        // emit the computed members for neither.
        let src_sentinels: Vec<String> = self
            .ast
            .class_computed_keys
            .keys()
            .filter(|(c, _)| c == name)
            .map(|(_, sent)| sent.clone())
            .collect();
        for sent in src_sentinels {
            self.ast
                .class_computed_owner
                .entry(sent)
                .or_default()
                .push(decl_id);
        }
        Stmt::ClassDecl {
            name: name.clone(),
            decl_id,
            type_params: type_params.clone(),
            // The heritage is an arena expression (RFC 20260815);
            // a plain id copy would SHARE the node between the two
            // bodies, so a later rename in one would leak into the
            // other. Deep-clone like every other ExprId field.
            parent: parent.map(|p| self.clone_expr(p)),
            is_abstract: *is_abstract,
            fields: fields.clone(),
            static_init: static_init
                .iter()
                .map(|si| match si {
                    StaticInit::Field(f) => StaticInit::Field(StaticField {
                        name: f.name.clone(),
                        type_ann: f.type_ann.clone(),
                        init: self.clone_expr(f.init),
                    }),
                    StaticInit::Block(b) => StaticInit::Block(self.clone_stmts(b)),
                })
                .collect(),
            ctor: ctor.as_ref().map(|c| ClassCtor {
                params: self.clone_params(c.params.clone()),
                body: self.clone_stmts(&c.body),
            }),
            methods: methods.iter().map(|m| self.clone_class_method(m)).collect(),
            static_methods: static_methods
                .iter()
                .map(|m| self.clone_class_method(m))
                .collect(),
        }
    }

    fn clone_class_method(&mut self, m: &ClassMethod) -> ClassMethod {
        ClassMethod {
            name: m.name.clone(),
            type_params: m.type_params.clone(),
            params: self.clone_params(m.params.clone()),
            return_type: m.return_type.clone(),
            body: self.clone_stmts(&m.body),
            is_abstract: m.is_abstract,
            visibility: m.visibility,
            accessor_kind: m.accessor_kind,
            span: m.span,
        }
    }
}
