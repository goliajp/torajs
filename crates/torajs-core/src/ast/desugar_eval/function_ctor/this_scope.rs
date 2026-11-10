//! Whose `this` a dynamic function's parsed text reads. The arena tail
//! the parse appended holds every `Expr::This` of the assembled text at
//! every depth, but only the ones in the synthesized function's OWN
//! scope bind to its thisArg: a nested function declaration, function
//! expression or object-literal method binds its own (§10.2.1.2), while
//! an arrow is transparent (§8.3.4).
//!
//! The judgement is a scope walk, cross-checked against the flat scan:
//! every `this` of the tail must be reached either from the function's
//! own scope or from inside a nested owner. A `this` neither walk
//! reaches (a class field initializer, a parameter default, a node shape the walk
//! does not descend into) leaves the question unanswered, and the
//! caller keeps its loud reject.
//!
//! A dynamic function is sloppy unless its own prologue says
//! 'use strict' (§20.2.1.1 parses it as global code, so no caller's
//! strictness reaches it), and a sloppy function binds its own `this`
//! per §10.2.1.2 OrdinaryCallBindThis: an undefined or null thisArg
//! becomes the global object (step 5.a.ii), anything else goes through
//! ToObject (step 5.b). tr's substrate hands every compiled function the
//! thisArg untouched — the strict answer — so [`bind_sloppy_this`]
//! spells the sloppy steps out at each own read.
//!
//! The steps are spelled in a top-level helper, [`THIS_HELPER`], rather
//! than inline: they name `globalThis` and `Object`, and inside the
//! dynamic function its own parameters and declarations may bind either
//! name (`Function("Object", "return this")`). The helper's scope is
//! the global one, the same one the spec reads them from; only a
//! program-level binding of either name reaches it, and the caller
//! keeps its reject for that.

use std::collections::HashSet;

use super::super::super::desugar_async_sm_this::owns_this;
use super::super::super::desugar_with::walk;
use super::super::super::{Ast, Expr, ExprId, Stmt};
use super::super::source::{EvalStrictness, parse_eval_source};

/// The top-level function every own `this` read of a sloppy dynamic
/// function calls through.
const THIS_HELPER: &str = "__dynfn_this";

/// The arena slots of the `this` reads that bind the synthesized
/// function `decl`'s own thisArg (the parse appended its text to the
/// arena from `arena_before` on); empty when it reads none. `None` when
/// some `this` of the text is neither its own nor a nested function's.
pub(super) fn own_this_slots(decl: &Stmt, ast: &Ast, arena_before: usize) -> Option<Vec<usize>> {
    let Stmt::FnDecl { body, .. } = decl else {
        return None;
    };
    let mut seen = Seen::default();
    seen.stmts(body, true, ast);
    let total = ast.exprs[arena_before..]
        .iter()
        .filter(|e| matches!(e, Expr::This))
        .count();
    if total != seen.own.len() + seen.nested.len() {
        return None;
    }
    Some(seen.own)
}

/// Rewrite each own `this` read to `__dynfn_this(this)`, landing the
/// helper on first use.
pub(super) fn bind_sloppy_this(slots: &[usize], ast: &mut Ast) {
    land_this_helper(ast);
    for &k in slots {
        let callee = ast.add_expr(Expr::Ident(THIS_HELPER.into()));
        let this = ast.add_expr(Expr::This);
        ast.exprs[k] = Expr::Call {
            callee,
            args: vec![this],
        };
    }
}

/// `function __dynfn_this(t) { return t == null ? globalThis : Object(t) }`
/// as a top-level declaration, once per program.
fn land_this_helper(ast: &mut Ast) {
    let landed = ast
        .stmts
        .iter()
        .any(|s| matches!(s, Stmt::FnDecl { name, .. } if name == THIS_HELPER));
    if landed {
        return;
    }
    let src = format!("function {THIS_HELPER}(t) {{ return t == null ? globalThis : Object(t); }}");
    let Ok(mut parsed) = parse_eval_source(&src, ast, false, EvalStrictness::Sloppy) else {
        unreachable!("the helper text parses");
    };
    let Some(Stmt::FnDecl { span, .. }) = parsed.first_mut() else {
        unreachable!("the helper text is one declaration");
    };
    // synthesized decls carry the (0,0) sentinel span
    *span = crate::lexer::Span { start: 0, end: 0 };
    ast.stmts.append(&mut parsed);
}

#[derive(Default)]
struct Seen {
    own: Vec<usize>,
    nested: HashSet<usize>,
}

impl Seen {
    fn stmts(&mut self, stmts: &[Stmt], own: bool, ast: &Ast) {
        for s in stmts {
            self.stmt(s, own, ast);
        }
    }

    fn stmt(&mut self, s: &Stmt, own: bool, ast: &Ast) {
        match s {
            Stmt::FnDecl { body, .. } => return self.stmts(body, false, ast),
            // a class's constructor and methods bind their own `this`;
            // its other parts (heritage, field initializers) are left to
            // the count cross-check
            Stmt::ClassDecl {
                ctor,
                methods,
                static_methods,
                ..
            } => {
                if let Some(c) = ctor {
                    self.stmts(&c.body, false, ast);
                }
                for m in methods.iter().chain(static_methods) {
                    self.stmts(&m.body, false, ast);
                }
                return;
            }
            _ => {}
        }
        for e in walk::stmt_exprs(s) {
            self.expr(e, own, ast);
        }
        for c in walk::stmt_children_ref(s) {
            self.stmt(c, own, ast);
        }
    }

    fn expr(&mut self, eid: ExprId, own: bool, ast: &Ast) {
        match ast.get_expr(eid) {
            Expr::This if own => self.own.push(eid.0 as usize),
            Expr::This => {
                self.nested.insert(eid.0 as usize);
            }
            Expr::ArrowFn { body, .. } => {
                let inner = own && !owns_this(ast, eid);
                self.stmts(body, inner, ast);
            }
            _ => {
                for c in walk::expr_children(ast, eid) {
                    self.expr(c, own, ast);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::rewrite_function_ctors;
    use crate::ast::{Ast, Expr, Stmt};
    use crate::lexer::tokenize;
    use crate::parser::parse;

    /// Run the dynamic-function desugar on `src`: whether the call
    /// resolved to a landed declaration, and how many own `this` reads
    /// were bound through the helper.
    fn land(src: &str) -> (bool, usize) {
        let tokens = tokenize(src).expect("tokenize");
        let mut ast: Ast = parse(src, &tokens).expect("parse");
        let before = ast.exprs.len();
        rewrite_function_ctors(&mut ast);
        let landed = ast
            .stmts
            .iter()
            .any(|s| matches!(s, Stmt::FnDecl { name, .. } if name == "__dynfn_0"));
        let bound = ast.exprs[before..]
            .iter()
            .filter(|e| matches!(e, Expr::Ident(n) if n == super::THIS_HELPER))
            .count();
        (landed, bound)
    }

    #[test]
    fn nested_function_this_is_not_the_dynamic_functions() {
        assert_eq!(
            land("Function(\"function f(){this.p1=1;};return f\");\n"),
            (true, 0)
        );
        let expr = "Function(\"var k = function(){ return this.w }; return k\");\n";
        assert_eq!(land(expr), (true, 0));
        assert_eq!(
            land("Function(\"return { m() { return this } }\");\n"),
            (true, 0)
        );
        let class = "Function(\"class A { m() { return this } }; return A\");\n";
        assert_eq!(land(class), (true, 0));
    }

    #[test]
    fn own_this_is_bound_at_each_read() {
        assert_eq!(land("Function(\"return this\");\n"), (true, 1));
        assert_eq!(land("Function(\"return (() => this)()\");\n"), (true, 1));
        assert_eq!(
            land("Function(\"'use strict'; return this\");\n"),
            (true, 0)
        );
        let mixed = "Function(\"function f(){ return this }; return this\");\n";
        assert_eq!(land(mixed), (true, 1));
        let expr = "Function(\"var g = function(){ return this }; return [this, g]\");\n";
        assert_eq!(land(expr), (true, 1));
    }

    #[test]
    fn own_bindings_of_the_helper_names_do_not_block_the_binding() {
        let param = "Function(\"Object\", \"return this\");\n";
        assert_eq!(land(param), (true, 1));
        let var = "Function(\"var globalThis = 0; return this\");\n";
        assert_eq!(land(var), (true, 1));
        let program = "var Object = 1;\nFunction(\"return this\");\n";
        assert_eq!(land(program), (false, 0));
    }
}
