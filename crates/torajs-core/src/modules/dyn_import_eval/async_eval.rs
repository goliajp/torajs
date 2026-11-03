//! The evaluation of a module only an `import()` reaches that is
//! asynchronous (§16.2.1.5.3): it holds a top-level `await` or `for
//! await` itself, or one of the modules it requests, transitively, is
//! such a module. Its record is the memo of a synchronous one plus the
//! promise of its evaluation (`[[TopLevelCapability]]` for a candidate,
//! the `[[AsyncEvaluation]]` a waiting ancestor joins otherwise):
//!
//! ```ts
//! const __dyn_memo_<s>: any = { state: 0, err: undefined, promise: undefined };
//! async function __dyn_run_<s>(): Promise<void> { <the module's statements> }
//! function __dyn_eval_<s>(): any {
//!   return __torajs_dyn_eval(__dyn_memo_<s>, () => { <dependency evaluations> },
//!     [<the memos of the asynchronous modules below>], () => __dyn_run_<s>(), true);
//! }
//! ```
//!
//! State 4 is evaluating-async. The body is an async function, so it
//! runs synchronously up to its first suspension, as ExecuteAsyncModule
//! does; one with no top-level await of its own (`false` above) runs
//! as a plain function once the modules it waits for have settled. A
//! rejection is the evaluation error of the module and of every module
//! waiting for it (AsyncModuleExecutionRejected), and a later import
//! rejects with that same value.

use crate::ast::{Ast, Expr, ExprId, Stmt};

mod plan;
pub(in crate::modules) use plan::{AsyncPlan, plan, plan_off};

const HELPER_SRC: &str = r#"
function __torajs_dyn_eval(__m: any, __deps: any, __wait: any[], __run: any, __tla: boolean): any {
  if (__m.state === 0) {
    __m.state = 1;
    try {
      __deps();
    } catch (__e) {
      __m.state = 2;
      __m.err = __e;
    }
    if (__m.state === 1) {
      const __ps: any[] = [];
      for (let __i = 0; __i < __wait.length; __i++) {
        const __d: any = __wait[__i];
        if (__d.state === 4) {
          __ps.push(__d.promise);
        } else if (__d.state === 2) {
          __m.state = 2;
          __m.err = __d.err;
        }
      }
      if (__m.state === 1) {
        __torajs_dyn_start(__m, __ps, __run, __tla);
      }
    }
  }
  if (__m.state === 2) {
    throw __m.err;
  }
  return __m;
}

function __torajs_dyn_start(__m: any, __ps: any[], __run: any, __tla: boolean): void {
  if (__ps.length === 0 && !__tla) {
    try {
      __run();
      __m.state = 3;
    } catch (__e) {
      __m.state = 2;
      __m.err = __e;
    }
    return;
  }
  __m.state = 4;
  const __go: any = __ps.length === 0 ? __run() : Promise.all(__ps).then((): any => __run());
  __m.promise = __go.then(
    (): void => {
      __m.state = 3;
    },
    (__e: any): void => {
      __m.state = 2;
      __m.err = __e;
      throw __e;
    },
  );
  // only an import()'s promise is tracked for rejection; a module's
  // evaluation may have no reaction left (its importer already failed)
  __m.promise.then(undefined, (): void => {});
}

function __torajs_dyn_settle(__m: any, __ns: any): any {
  if (__m.promise === undefined) {
    return __ns;
  }
  return __m.promise.then((): any => __ns);
}
"#;

/// The helpers every program with an asynchronous module evaluation
/// carries, parsed into the program's arena.
pub(in crate::modules) fn parse_helpers(ast: &mut Ast) -> Vec<Stmt> {
    parse_helper_src(ast, HELPER_SRC)
}

/// Helper source the resolver writes, parsed into the program's arena.
pub(in crate::modules) fn parse_helper_src(ast: &mut Ast, src: &str) -> Vec<Stmt> {
    let tokens = crate::lexer::tokenize(src).expect("module helper lex");
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let offset = crate::parser::parse_into(src, &tokens, ast).expect("module helper parse");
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
        crate::modules::splice::clear_injected_spans(s);
    }
    stmts
}

/// How one asynchronous module evaluates: whether its own body
/// suspends, and the memos of the asynchronous modules below it it
/// waits for.
pub(in crate::modules) struct AsyncEval {
    pub(in crate::modules) tla: bool,
    pub(in crate::modules) wait: Vec<String>,
}

/// The run function and the evaluation function of one asynchronous
/// module (module doc), `deps` the dependency evaluations it starts
/// first.
pub(in crate::modules) fn synth(
    ast: &mut Ast,
    out: &mut Vec<Stmt>,
    suffix: &str,
    deps: Vec<Stmt>,
    body: Vec<Stmt>,
    how: &AsyncEval,
) {
    let run = format!("__dyn_run_{suffix}");
    let ret = if how.tla { "Promise<void>" } else { "void" };
    if how.tla {
        ast.async_fns.insert(run.clone());
    }
    out.push(fn_decl(run.clone(), ret, body));
    let callee = ident(ast, "__torajs_dyn_eval");
    let memo = ident(ast, &format!("__dyn_memo_{suffix}"));
    let deps = arrow(ast, deps);
    let wait = how.wait.iter().map(|m| ident(ast, m)).collect();
    let wait = ast.add_expr(Expr::Array(wait));
    let run_callee = ident(ast, &run);
    let run_call = ast.add_expr(Expr::Call {
        callee: run_callee,
        args: Vec::new(),
    });
    let run = ast.add_expr(Expr::ArrowFn {
        params: Vec::new(),
        return_type: Some("any".to_string()),
        body: vec![Stmt::Return(Some(run_call))],
    });
    let tla = ast.add_expr(Expr::Bool(how.tla));
    let call = ast.add_expr(Expr::Call {
        callee,
        args: vec![memo, deps, wait, run, tla],
    });
    out.push(fn_decl(
        format!("__dyn_eval_{suffix}"),
        "any",
        vec![Stmt::Return(Some(call))],
    ));
}

/// `__torajs_dyn_settle(<eval>(), <ns>)`: the namespace once the
/// module's evaluation has settled.
pub(in crate::modules) fn settle(ast: &mut Ast, eval_call: ExprId, ns: ExprId) -> ExprId {
    let callee = ident(ast, "__torajs_dyn_settle");
    ast.add_expr(Expr::Call {
        callee,
        args: vec![eval_call, ns],
    })
}

fn arrow(ast: &mut Ast, body: Vec<Stmt>) -> ExprId {
    ast.add_expr(Expr::ArrowFn {
        params: Vec::new(),
        return_type: Some("void".to_string()),
        body,
    })
}

fn ident(ast: &mut Ast, name: &str) -> ExprId {
    ast.add_expr(Expr::Ident(name.to_string()))
}

fn fn_decl(name: String, ret: &str, body: Vec<Stmt>) -> Stmt {
    Stmt::FnDecl {
        name,
        type_params: Vec::new(),
        params: Vec::new(),
        return_type: Some(ret.to_string()),
        body,
        is_generator: false,
        span: crate::lexer::Span { start: 0, end: 0 },
    }
}
