//! The names the program's annotations read, for the sweep: the
//! binding a type query reads (`typeof a.b`, spelled `__typeof(a.b)` in
//! an annotation, reads `a`), and a candidate class an annotation names.
//! A class named by the annotations of one top-level statement is read
//! by that statement; one named anywhere else (a cast, an arrow
//! function, a type argument list) stays whatever goes.

use crate::ast::Ast;
use crate::ast::ann_rewrite::{AnnRewrite, rewrite_anns};
use crate::ast::scoped_type_decls::type_query::TYPE_QUERY;
use std::cell::RefCell;
use std::collections::HashSet;

pub(super) struct AnnRefs {
    /// The type queries, and the classes named outside the top-level
    /// statements.
    pub(super) global: HashSet<String>,
    /// The classes each top-level statement's own annotations name.
    pub(super) per_stmt: Vec<Vec<String>>,
}

/// The annotation reads of `ast`; `classes` are the candidate classes.
pub(super) fn ann_refs(ast: &mut Ast, classes: &HashSet<String>) -> AnnRefs {
    let c = Collect {
        classes,
        global: RefCell::new(HashSet::new()),
        named: RefCell::new(Vec::new()),
    };
    let mut stmts = std::mem::take(&mut ast.stmts);
    let end = ast.exprs.len();
    let mut per_stmt = Vec::with_capacity(stmts.len());
    for i in 0..stmts.len() {
        rewrite_anns(ast, &mut stmts[i..=i], end, &c);
        per_stmt.push(c.named.take());
    }
    ast.stmts = stmts;
    rewrite_anns(ast, &mut [], 0, &c);
    let lists = (ast.call_type_args.values()).chain(ast.class_parent_type_args.values());
    for a in lists.flatten() {
        c.rewrite(a);
    }
    for a in ast.decl_type_params.anns_mut() {
        c.rewrite(a);
    }
    // a declared list's defaults are filled into the annotations that
    // omit them, and its constraints are read, after this sweep
    let tparams = &ast.decl_type_params;
    let lists = (tparams.types.values().flatten()).chain(tparams.classes.values());
    for p in lists.flatten() {
        for a in p.default.iter().chain(&p.constraint) {
            c.rewrite(a);
        }
    }
    let mut global = c.global.into_inner();
    global.extend(c.named.into_inner());
    AnnRefs { global, per_stmt }
}

/// A read-only annotation walk: type queries go to `global`, candidate
/// classes to `named`.
struct Collect<'a> {
    classes: &'a HashSet<String>,
    global: RefCell<HashSet<String>>,
    named: RefCell<Vec<String>>,
}

impl AnnRewrite for Collect<'_> {
    fn skips(&self, _type_params: &[String]) -> bool {
        false
    }

    fn rewrite(&self, ann: &str) -> Option<String> {
        for (i, _) in ann.match_indices(TYPE_QUERY) {
            let path = &ann[i + TYPE_QUERY.len()..];
            let end = path.find(['.', ')']).unwrap_or(path.len());
            self.global.borrow_mut().insert(path[..end].to_string());
        }
        if !self.classes.is_empty() {
            let words =
                ann.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '%'));
            for w in words.filter(|w| self.classes.contains(*w)) {
                self.named.borrow_mut().push(w.to_string());
            }
        }
        None
    }
}
