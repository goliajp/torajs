//! A group that answers no deferred namespace (`helper`): a CommonJS
//! `require` of an ES module (`cjs::require_esm`) binds the module's
//! status record instead, `{ m, ns, run, eager }`: its memo, its
//! namespace object, its evaluation function, and whether the module
//! graph evaluates it in place (a unit with no waiting body that no
//! `import()` candidate holds the body of). `__torajs_require_esm`
//! answers the namespace of a module that evaluated, and evaluates a
//! waiting one that is ready first. Any other throws Node's
//! `ERR_REQUIRE_CYCLE_MODULE` error: a module evaluating (the require
//! runs below it), one with a module it reaches evaluating, and one the
//! module graph evaluates in place and has not reached. Node evaluates
//! that last one at the require; tr runs a module the graph reaches at
//! its own place only.

use crate::ast::{Ast, Expr, ExprId, Stmt};

use super::land::{body_name, ident, memo_name};

/// The binding a require of an ES module reads.
pub(super) fn is_require(alias: &str) -> bool {
    alias.starts_with("__cjs_esm")
}

/// `{ m: <memo>, ns: <src>, run: <body>, eager }` for unit `u`.
pub(super) fn require_record(ast: &mut Ast, u: usize, src: &str, eager: bool) -> ExprId {
    let fields = vec![
        ("m".into(), ident(ast, &memo_name(u))),
        ("ns".into(), ident(ast, src)),
        ("run".into(), ident(ast, &body_name(u))),
        ("eager".into(), ast.add_expr(Expr::Bool(eager))),
    ];
    ast.add_expr(Expr::ObjectLit { fields })
}

/// The helper a program whose code requires an ES module needs.
pub(super) fn parse_helpers(ast: &mut Ast, require: bool) -> Vec<Stmt> {
    if !require {
        return Vec::new();
    }
    crate::parser::entry::synth::parse_synth_source(ast, REQUIRE_SRC)
        .expect("require of an ES module helper parse")
}

const REQUIRE_SRC: &str = r#"
function __torajs_require_esm(__r: any, __p: string, __from: string): any {
  const __m: any = __r.m;
  if (__m.state === 3) {
    throw __m.err;
  }
  if (__m.state !== 2) {
    if (__r.eager || __m.state === 1 || !__torajs_defer_ready(__m)) {
      const __x: any = new Error(
        "Cannot require() ES Module " + __p + " in a cycle. (from " + __from +
          ") A cycle involving require(esm) is not allowed to maintain invariants mandated " +
          "by the ECMAScript specification. Try making at least part of the dependency in " +
          "the graph lazily loaded.",
      );
      __x.code = "ERR_REQUIRE_CYCLE_MODULE";
      throw __x;
    }
    __torajs_defer_eval(__m, __r.run, false);
  }
  return __r.ns;
}
"#;
