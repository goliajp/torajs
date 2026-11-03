//! The annotation check that precedes a binding's rename.

use std::cell::RefCell;

use crate::ast::ann_rewrite::{AnnRewrite, rewrite_anns};
use crate::ast::{Ast, Stmt};
use crate::ssa_lower_generics_monomorph::substitute_in_ann;

use super::super::class_rename::type_param_shadows;

/// A same-named type parameter is the one shape the annotation
/// rewrite cannot always place: the statement walk leaves a decl
/// declaring it alone, but an arena annotation (an arrow's params, an
/// `as`, a `new` type argument) carries no enclosing decl, and a
/// skipped decl may still name the value through `typeof`. Either
/// spelling could be the binding or the parameter, so the program is
/// refused rather than retyped silently.
pub(super) fn ambiguous_ann(
    ast: &mut Ast,
    lib_section: &mut [Stmt],
    lib_expr_offset: usize,
    binding: &str,
) -> Option<String> {
    if !type_param_shadows(lib_section, binding) {
        return None;
    }
    let in_arena = Mentions::new(binding, false);
    rewrite_anns(ast, &mut [], lib_expr_offset, &in_arena);
    let via_typeof = Mentions::new(binding, true);
    let end = ast.exprs.len();
    rewrite_anns(ast, lib_section, end, &via_typeof);
    in_arena.hit.into_inner().or(via_typeof.hit.into_inner())
}

/// A read-only annotation walk over every decl: the first annotation
/// naming `word` (only through `typeof` when `typeof_only`).
struct Mentions<'a> {
    word: &'a str,
    typeof_only: bool,
    hit: RefCell<Option<String>>,
}

impl<'a> Mentions<'a> {
    fn new(word: &'a str, typeof_only: bool) -> Self {
        Mentions {
            word,
            typeof_only,
            hit: RefCell::new(None),
        }
    }
}

impl AnnRewrite for Mentions<'_> {
    fn skips(&self, _type_params: &[String]) -> bool {
        false
    }

    fn rewrite(&self, ann: &str) -> Option<String> {
        let subst = [(self.word.to_string(), format!("{}_", self.word))];
        let names = substitute_in_ann(ann, &subst) != ann;
        if names && (!self.typeof_only || ann.contains("typeof")) {
            self.hit.borrow_mut().get_or_insert_with(|| ann.to_string());
        }
        None
    }
}
