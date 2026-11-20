//! The import-options half of §13.3.10 EvaluateImportCall (steps
//! 10-11): the dispatcher calls this helper after ToString(specifier),
//! inside the same try whose catch turns every throw into the promise
//! reject (IfAbruptRejectPromise).

use crate::ast::type_ann::kw;
use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};

const OPTIONS_HELPER: &str = "__torajs_dyn_import_options";

/// The dispatcher local holding the module type the options asked for:
/// `""` for none, else `"json"`, `"text"` or `"bytes"`.
pub(super) const KIND: &str = "__kind";

// EnumerableOwnProperties(key+value) spelled out: [[OwnPropertyKeys]],
// then per String key one [[GetOwnProperty]] and, when enumerable, one
// [[Get]] — a proxy's traps see exactly that sequence. `type` with
// "json", "text" or "bytes" is the one attribute the host supports, as
// in the static `with` clause (AllImportAttributesSupported); any other
// entry rejects once
// every value has been read and checked. `type` itself is a supported
// key, so another value of it is a module type the host cannot load —
// a failure of the load that comes after the key check, so an
// unsupported key is the one reported when both are present.
const HELPER_SRC: &str = r#"
function __torajs_dyn_import_options(__opts: any): string {
  if (__opts === undefined) return "";
  if (__opts === null || (typeof __opts !== "object" && typeof __opts !== "function")) {
    throw new TypeError("the options argument of import() must be an object");
  }
  const __with: any = __opts.with;
  if (__with === undefined) return "";
  if (__with === null || (typeof __with !== "object" && typeof __with !== "function")) {
    throw new TypeError("the 'with' option of import() must be an object");
  }
  const __keys: any = Reflect.ownKeys(__with);
  let __first: any = undefined;
  let __type: any = undefined;
  let __kind: string = "";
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
    } else if (__v === "json" || __v === "text" || __v === "bytes") {
      __kind = __v;
    } else {
      __type = "module type '" + __v + "'";
    }
  }
  if (__first === undefined) __first = __type;
  if (__first !== undefined) {
    throw new TypeError(__first + " is not supported");
  }
  return __kind;
}
"#;

/// The helper FnDecl the dispatcher splices next to itself, and the
/// dispatcher's `const __kind: any = __torajs_dyn_import_options(__opts);`.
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
        name: KIND.to_string(),
        type_ann: Some(kw::any()),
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
    let err = ast.add_intrinsic_new("SyntaxError", vec![msg]);
    body.push(Stmt::If {
        cond,
        then_branch: Box::new(Stmt::Throw(err)),
        else_branch: None,
    });
}

/// `if (__s === "<lit>" && __kind === "json") throw new SyntaxError(…)` — a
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
    let json = kind_is(ast, "json");
    let cond = ast.add_expr(Expr::BinOp {
        op: BinOp::LAnd,
        left: same,
        right: json,
    });
    let reason = format!("module '{lit}' is not a JSON module");
    push_syntax_error_arm(ast, body, cond, reason);
}

/// `__kind === "<kind>"`.
pub(super) fn kind_is(ast: &mut Ast, kind: &str) -> ExprId {
    let k = ast.add_expr(Expr::Ident(KIND.to_string()));
    let lit = ast.add_expr(Expr::String(kind.to_string().into()));
    ast.add_expr(Expr::BinOp {
        op: BinOp::Eq,
        left: k,
        right: lit,
    })
}

/// `if (__kind === "text" || __kind === "bytes") throw new TypeError(…)`:
/// a text or bytes module the build read ahead answered its arm above,
/// so one asked for here was not read (its options are not literal, or
/// its file was not found), and the load fails.
pub(super) fn push_unread_synthetic_arm(ast: &mut Ast, body: &mut Vec<Stmt>) {
    let text = kind_is(ast, "text");
    let bytes = kind_is(ast, "bytes");
    let cond = ast.add_expr(Expr::BinOp {
        op: BinOp::LOr,
        left: text,
        right: bytes,
    });
    let head = ast.add_expr(Expr::String("module type '".to_string().into()));
    let k = ast.add_expr(Expr::Ident(KIND.to_string()));
    let tail = ast.add_expr(Expr::String("' is not supported".to_string().into()));
    let left = ast.add_expr(Expr::BinOp {
        op: BinOp::Add,
        left: head,
        right: k,
    });
    let msg = ast.add_expr(Expr::BinOp {
        op: BinOp::Add,
        left,
        right: tail,
    });
    let err = ast.add_intrinsic_new("TypeError", vec![msg]);
    body.push(Stmt::If {
        cond,
        then_branch: Box::new(Stmt::Throw(err)),
        else_branch: None,
    });
}

/// Parse the helper into `ast`'s arena and answer its FnDecl.
fn synth_options_helper(ast: &mut Ast) -> Vec<Stmt> {
    crate::parser::entry::synth::parse_synth_source(ast, HELPER_SRC)
        .expect("import-options helper parse")
}
