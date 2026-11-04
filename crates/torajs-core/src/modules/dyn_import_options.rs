//! The import-options half of §13.3.10 EvaluateImportCall (steps
//! 10-11): the dispatcher calls this helper after ToString(specifier),
//! inside the same try whose catch turns every throw into the promise
//! reject (IfAbruptRejectPromise).

use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};

const OPTIONS_HELPER: &str = "__torajs_dyn_import_options";

/// The dispatcher local holding whether the options asked for a JSON
/// module (`with: { type: "json" }`).
const JSON_FLAG: &str = "__json";

// EnumerableOwnProperties(key+value) spelled out: [[OwnPropertyKeys]],
// then per String key one [[GetOwnProperty]] and, when enumerable, one
// [[Get]] — a proxy's traps see exactly that sequence. `type: "json"`
// is the one attribute the host supports, as in the static `with`
// clause (AllImportAttributesSupported); any other entry rejects once
// every value has been read and checked. `type` itself is a supported
// key, so another value of it is a module type the host cannot load —
// a failure of the load that comes after the key check, so an
// unsupported key is the one reported when both are present.
const HELPER_SRC: &str = r#"
function __torajs_dyn_import_options(__opts: any): boolean {
  if (__opts === undefined) return false;
  if (__opts === null || (typeof __opts !== "object" && typeof __opts !== "function")) {
    throw new TypeError("the options argument of import() must be an object");
  }
  const __with: any = __opts.with;
  if (__with === undefined) return false;
  if (__with === null || (typeof __with !== "object" && typeof __with !== "function")) {
    throw new TypeError("the 'with' option of import() must be an object");
  }
  const __keys: any = Reflect.ownKeys(__with);
  let __first: any = undefined;
  let __type: any = undefined;
  let __json: boolean = false;
  for (let __i: number = 0; __i < __keys.length; __i++) {
    const __k: any = __keys[__i];
    if (typeof __k !== "string") continue;
    const __d: any = Object.getOwnPropertyDescriptor(__with, __k);
    if (__d === undefined || !__d.enumerable) continue;
    const __v: any = __with[__k];
    if (typeof __v !== "string") {
      throw new TypeError("import attribute '" + __k + "' must be a string");
    }
    if (__k !== "type") {
      if (__first === undefined) __first = "import attribute '" + __k + "'";
    } else if (__v === "json") {
      __json = true;
    } else {
      __type = "module type '" + __v + "'";
    }
  }
  if (__first === undefined) __first = __type;
  if (__first !== undefined) {
    throw new TypeError(__first + " is not supported");
  }
  return __json;
}
"#;

/// The helper FnDecl the dispatcher splices next to itself, and the
/// dispatcher's `const __json: any = __torajs_dyn_import_options(__opts);`.
pub(super) fn synth_options_check(ast: &mut Ast) -> (Vec<Stmt>, Stmt) {
    let helper_fn = synth_options_helper(ast);
    let helper = ast.add_expr(Expr::Ident(OPTIONS_HELPER.to_string()));
    let opts_ident = ast.add_expr(Expr::Ident("__opts".to_string()));
    let init = ast.add_expr(Expr::Call {
        callee: helper,
        args: vec![opts_ident],
    });
    let check = Stmt::LetDecl {
        mutable: false,
        name: JSON_FLAG.to_string(),
        type_ann: Some("any".to_string()),
        init,
        is_var: false,
    };
    (helper_fn, check)
}

/// `if (<cond>) throw new SyntaxError(<reason>)` — the dispatcher's
/// catch turns it into the §16.2.1.5 promise reject.
pub(super) fn push_syntax_error_arm(
    ast: &mut Ast,
    body: &mut Vec<Stmt>,
    cond: ExprId,
    reason: String,
) {
    let msg = ast.add_expr(Expr::String(reason.into()));
    let err = ast.add_expr(Expr::New {
        class_name: "SyntaxError".to_string(),
        args: vec![msg],
        type_args: Vec::new(),
    });
    body.push(Stmt::If {
        cond,
        then_branch: Box::new(Stmt::Throw(err)),
        else_branch: None,
    });
}

/// `if (__s === "<lit>" && __json) throw new SyntaxError(…)` — a
/// source module's candidate asked for as a JSON module, which tr
/// reads only from a `.json` file (as the static `with` clause).
pub(super) fn push_json_request_arm(ast: &mut Ast, body: &mut Vec<Stmt>, lit: &str) {
    let s_ref = ast.add_expr(Expr::Ident("__s".to_string()));
    let lit_expr = ast.add_expr(Expr::String(lit.to_string().into()));
    let same = ast.add_expr(Expr::BinOp {
        op: BinOp::Eq,
        left: s_ref,
        right: lit_expr,
    });
    let json = ast.add_expr(Expr::Ident(JSON_FLAG.to_string()));
    let cond = ast.add_expr(Expr::BinOp {
        op: BinOp::LAnd,
        left: same,
        right: json,
    });
    let reason = format!("module '{lit}' is not a JSON module");
    push_syntax_error_arm(ast, body, cond, reason);
}

/// Parse the helper into `ast`'s arena and answer its FnDecl.
fn synth_options_helper(ast: &mut Ast) -> Vec<Stmt> {
    let tokens = crate::lexer::tokenize(HELPER_SRC).expect("import-options helper lex");
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let offset =
        crate::parser::parse_into(HELPER_SRC, &tokens, ast).expect("import-options helper parse");
    // the parsed spans index the helper source, not the program's
    let sentinel = crate::lexer::Span { start: 0, end: 0 };
    for sp in ast.type_ann_spans.iter_mut().skip(type_ann_base) {
        *sp = sentinel;
    }
    for sp in ast.expr_spans.iter_mut().skip(expr_base) {
        *sp = sentinel;
    }
    let mut stmts = ast.stmts.split_off(offset);
    for s in &mut stmts {
        super::splice::clear_injected_spans(s);
    }
    stmts
}
