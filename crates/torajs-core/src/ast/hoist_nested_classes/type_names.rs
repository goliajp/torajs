//! The type-position names of nested classes, settled once the hoist
//! has decided what each class is called.
//!
//! The scoped type declaration pass, which knows the scopes, spelled
//! every annotation naming a nested class as `<C>$$class<decl_id>`;
//! the type arguments it wrote in from a declaration elsewhere kept
//! the plain names they have there. The decl id is unique program-wide,
//! so this rewrite reads no scope: a class renamed on a collision takes
//! its new name, any other its source name.

use std::collections::HashMap;

use crate::ast::ann_rewrite::{AnnRewrite, rewrite_anns};
use crate::ast::type_ann::subst::ann_words;
use crate::ast::{Ast, Stmt};

const CLASS_MARK: &str = "$$class";

/// Every spelling in the program's annotations and annotation tables
/// replaced by the final name of the class it stands for.
pub(super) fn settle(ast: &mut Ast, stmts: &mut [Stmt], renamed: &HashMap<u32, String>) {
    let rw = Settle { renamed };
    rewrite_anns(ast, stmts, 0, &rw);
    let tables = (ast.call_type_args.values_mut())
        .chain(ast.class_parent_type_args.values_mut())
        .flatten()
        .chain(ast.decl_type_params.anns_mut());
    for ann in tables {
        crate::ast::ann_rewrite::sub(ann, &rw);
    }
    for precise in ast.literal_type_decls.values_mut().flatten() {
        for (_, ty) in precise.iter_mut() {
            crate::ast::ann_rewrite::sub(ty, &rw);
        }
    }
}

/// The name of the class `spelling` stands for; `None` for a word that
/// is no such spelling.
fn final_name(spelling: &str, renamed: &HashMap<u32, String>) -> Option<String> {
    let (source, id) = spelling.rsplit_once(CLASS_MARK)?;
    let id: u32 = id.parse().ok()?;
    Some(
        renamed
            .get(&id)
            .cloned()
            .unwrap_or_else(|| source.to_string()),
    )
}

struct Settle<'a> {
    renamed: &'a HashMap<u32, String>,
}

impl AnnRewrite for Settle<'_> {
    fn skips(&self, _: &[String]) -> bool {
        false
    }

    fn rewrite(&self, ann: &str) -> Option<String> {
        if !ann.contains(CLASS_MARK) {
            return None;
        }
        let mut out = String::with_capacity(ann.len());
        for (gap, word) in ann_words(ann) {
            out.push_str(gap);
            match final_name(word, self.renamed) {
                Some(name) => out.push_str(&name),
                None => out.push_str(word),
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_name_reads_the_decl_id() {
        let renamed = HashMap::from([(7, "__hc0_A".to_string())]);
        assert_eq!(final_name("A", &renamed), None);
        assert_eq!(final_name("A$$classy", &renamed), None);
        assert_eq!(
            final_name("A$$class7", &renamed).as_deref(),
            Some("__hc0_A")
        );
        assert_eq!(final_name("A$$class3", &renamed).as_deref(), Some("A"));
    }

    #[test]
    fn instance_type_of_a_local_class_follows_it() {
        let src = "class A { k = 1; }
             function f(): number {
               class A { m = 2; }
               const a: InstanceType<typeof A> = new A();
               return a.m;
             }
             console.log(f(), new A().k);";
        let toks = crate::lexer::tokenize(src).expect("lex");
        let mut ast = crate::parser::parse(src, &toks).expect("parse");
        crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        crate::ast::hoist_nested_classes::hoist_nested_classes(&mut ast);
        let local = ast.stmts.iter().find_map(|s| match s {
            Stmt::ClassDecl { name, .. } if name.starts_with("__hc") => Some(name.clone()),
            _ => None,
        });
        let local = local.expect("the local class is renamed on its collision");
        let mut anns = Vec::new();
        let mut walk = |s: &Stmt| {
            if let Stmt::LetDecl { name, type_ann, .. } = s
                && name == "a"
            {
                anns.push(type_ann.clone());
            }
        };
        for s in &ast.stmts {
            if let Stmt::FnDecl { body, .. } = s {
                body.iter().for_each(&mut walk);
            }
        }
        assert_eq!(anns, [Some(local)]);
    }

    fn spelled_after_type_decls(src: &str) -> bool {
        let toks = crate::lexer::tokenize(src).expect("lex");
        let mut ast = crate::parser::parse(src, &toks).expect("parse");
        crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        ast.local_class_spelled
    }

    #[test]
    fn top_level_classes_spell_nothing() {
        assert!(!spelled_after_type_decls(
            "class A {} const a: A = new A();"
        ));
    }

    #[test]
    fn a_nested_class_is_spelled() {
        assert!(spelled_after_type_decls(
            "class A {} function f() { class A {} const a: A = new A(); return a; }"
        ));
    }
}
