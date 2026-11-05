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
        // to rule out). The computed-member rows keyed by the source id
        // are not copied with it — a cloned class re-registers its own.
        let decl_id = self.ast.mint_class_decl_id();
        // a `declare` field is marked by its declaration, so the clone's
        // fields keep the source's marks under the new id
        let declared = &mut self.ast.field_modifiers.declared;
        let marks: Vec<_> = (declared.iter())
            .filter(|(d, _)| d == src_id)
            .map(|(_, f)| (decl_id, f.clone()))
            .collect();
        declared.extend(marks);
        // the declaration's own records are the clone's as well: its
        // type parameters, and the heritage arguments the hoist of the
        // nested classes publishes under the name each class ends up with
        let tables = &mut self.ast.decl_type_params;
        if let Some(params) = tables.classes.get(src_id).cloned() {
            tables.classes.insert(decl_id, params);
        }
        if let Some(args) = tables.heritage.get(src_id).cloned() {
            tables.heritage.insert(decl_id, args);
        }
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

#[cfg(test)]
mod tests {
    use crate::ast::Stmt;

    #[test]
    fn a_cloned_class_keeps_its_parameters_and_heritage() {
        let src = "class P<T = number> { v!: T }\n\
                   function f() { class D<U = string> extends P { w!: U } }";
        let tokens = crate::lexer::tokenize(src).expect("lex");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        let body = ast.stmts.iter().find_map(|s| match s {
            Stmt::FnDecl { name, body, .. } if name == "f" => Some(body.clone()),
            _ => None,
        });
        let body = body.expect("f");
        let cloned = super::super::BodyCloner::new(&mut ast).clone_stmts(&body);
        let id = |s: &Stmt| match s {
            Stmt::ClassDecl { decl_id, .. } => *decl_id,
            _ => panic!("not a class"),
        };
        let (src_id, clone_id) = (id(&body[0]), id(&cloned[0]));
        assert_ne!(src_id, clone_id);
        let tables = &ast.decl_type_params;
        assert_eq!(
            tables.heritage.get(&clone_id),
            Some(&vec!["number".to_string()])
        );
        assert_eq!(tables.classes.get(&clone_id), tables.classes.get(&src_id));
        assert!(tables.classes.contains_key(&clone_id));
    }
}
