//! The records of the asynchronous modules and the helpers that play
//! §16.2.1.5.3 out over them. A record is a module's `[[Status]]`
//! (0 not yet reached by the synchronous pass, 1 evaluating-async,
//! 2 evaluated, 3 evaluated with an error), `[[HasTLA]]`,
//! `[[PendingAsyncDependencies]]`, `[[AsyncEvaluationOrder]]`,
//! `[[AsyncParentModules]]`, its run function and
//! `[[EvaluationError]]`. A record joins its dependencies' parents only
//! once the pass has reached it (`arm`): one the pass never reached, or
//! left by a throw, is in no list (InnerModuleEvaluation step 11 adds it
//! while it is evaluating), and nothing ever runs it.
//!
//! The record is a class, so the helpers stay on typed lanes; only an
//! evaluation error, a value of any kind, is `any`. The entry's
//! `[[TopLevelCapability]]` is the promise of `__torajs_tla_root`, which
//! waits until the entry's evaluation has settled: it wakes whenever any
//! running module with top-level await settles, since only those
//! reactions change a record's status, and a rejection that reaches the
//! entry need not come from the module the rest of the chain waits on.

use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};

const REC_CLASS: &str = "__TorajsTlaRec";

const HELPER_SRC: &str = r#"
class __TorajsTlaRec {
  state: number;
  tla: boolean;
  pending: number;
  ord: number;
  parents: __TorajsTlaRec[];
  run: (m: __TorajsTlaRec) => void;
  err: any;
  constructor(tla: boolean, pending: number, ord: number, parents: __TorajsTlaRec[], run: (m: __TorajsTlaRec) => void) {
    this.state = 0;
    this.tla = tla;
    this.pending = pending;
    this.ord = ord;
    this.parents = parents;
    this.run = run;
    this.err = undefined;
  }
}

const __torajs_tla_no_parents: __TorajsTlaRec[] = [];
const __torajs_tla_started: __TorajsTlaRec[] = [];
const __torajs_tla_evals: Promise<undefined>[] = [];

function __torajs_tla_arm(__m: __TorajsTlaRec): void {
  __m.state = 1;
  if (__m.pending === 0) {
    __m.run(__m);
  }
}

function __torajs_tla_then(__m: __TorajsTlaRec, __run: Promise<void>): void {
  __torajs_tla_started.push(__m);
  __torajs_tla_evals.push(
    __run.then(
      (): void => {
        __torajs_tla_fulfilled(__m);
      },
      (__e: any): void => {
        __torajs_tla_rejected(__m, __e);
      },
    ),
  );
}

function __torajs_tla_fulfilled(__m: __TorajsTlaRec): void {
  if (__m.state !== 1) {
    return;
  }
  __m.state = 2;
  const __list: __TorajsTlaRec[] = [];
  __torajs_tla_gather(__m, __list);
  __torajs_tla_sort(__list);
  for (let __i = 0; __i < __list.length; __i++) {
    const __p: __TorajsTlaRec = __list[__i];
    if (__p.state !== 1) {
      continue;
    }
    if (__p.tla) {
      __p.run(__p);
      continue;
    }
    let __ok = true;
    try {
      __p.run(__p);
    } catch (__e) {
      __ok = false;
      __torajs_tla_rejected(__p, __e);
    }
    if (__ok) {
      __p.state = 2;
    }
  }
}

function __torajs_tla_gather(__m: __TorajsTlaRec, __list: __TorajsTlaRec[]): void {
  const __ps: __TorajsTlaRec[] = __m.parents;
  for (let __i = 0; __i < __ps.length; __i++) {
    const __p: __TorajsTlaRec = __ps[__i];
    if (__p.state !== 1 || __torajs_tla_listed(__list, __p)) {
      continue;
    }
    __p.pending = __p.pending - 1;
    if (__p.pending === 0) {
      __list.push(__p);
      if (!__p.tla) {
        __torajs_tla_gather(__p, __list);
      }
    }
  }
}

function __torajs_tla_listed(__list: __TorajsTlaRec[], __p: __TorajsTlaRec): boolean {
  for (let __i = 0; __i < __list.length; __i++) {
    if (__list[__i] === __p) {
      return true;
    }
  }
  return false;
}

function __torajs_tla_sort(__list: __TorajsTlaRec[]): void {
  for (let __i = 1; __i < __list.length; __i++) {
    const __x: __TorajsTlaRec = __list[__i];
    let __j = __i - 1;
    while (__j >= 0 && __list[__j].ord > __x.ord) {
      __list[__j + 1] = __list[__j];
      __j = __j - 1;
    }
    __list[__j + 1] = __x;
  }
}

function __torajs_tla_rejected(__m: __TorajsTlaRec, __e: any): void {
  if (__m.state !== 1) {
    return;
  }
  __m.state = 3;
  __m.err = __e;
  const __ps: __TorajsTlaRec[] = __m.parents;
  for (let __i = 0; __i < __ps.length; __i++) {
    __torajs_tla_rejected(__ps[__i], __e);
  }
}

async function __torajs_tla_root(__m: __TorajsTlaRec): Promise<void> {
  while (__m.state === 1) {
    const __running: Promise<undefined>[] = [];
    for (let __i = 0; __i < __torajs_tla_started.length; __i++) {
      if (__torajs_tla_started[__i].state === 1) {
        __running.push(__torajs_tla_evals[__i]);
      }
    }
    await Promise.race(__running);
  }
  if (__m.state === 3) {
    throw __m.err;
  }
}
"#;

/// The helpers, parsed into the program's arena.
pub(super) fn parse(ast: &mut Ast) -> Vec<Stmt> {
    crate::parser::entry::synth::parse_synth_source(ast, HELPER_SRC).expect("module helper parse")
}

/// `const __tla_rec_<k>: __TorajsTlaRec = new __TorajsTlaRec(<tla>,
/// <pending>, <k>, [<the parents' records>], <run>);`, the run arrow
/// running `__tla_run_<k>()` and, for a module that awaits, handing its
/// promise to `__torajs_tla_then`.
pub(super) fn record(
    ast: &mut Ast,
    k: usize,
    tla: bool,
    pending: usize,
    parents: &[usize],
) -> Stmt {
    let tla_lit = ast.add_expr(Expr::Bool(tla));
    let pending = ast.add_expr(Expr::Number(pending as f64));
    let ord = ast.add_expr(Expr::Number(k as f64));
    // a record no module waits on takes the typed empty list the
    // helpers declare: a bare `[]` argument builds the record through
    // the constructor's twin for an untyped array
    let parents = if parents.is_empty() {
        ident(ast, "__torajs_tla_no_parents")
    } else {
        let parents = parents.iter().map(|p| ident(ast, &rec_name(*p))).collect();
        ast.add_expr(Expr::Array(parents))
    };
    let mut started = call(ast, &run_name(k), Vec::new());
    if tla {
        let m = ident(ast, "__m");
        started = call(ast, "__torajs_tla_then", vec![m, started]);
    }
    let run = ast.add_expr(Expr::ArrowFn {
        params: vec![Param {
            name: "__m".into(),
            type_ann: Some(REC_CLASS.into()),
            default: None,
            is_rest: false,
        }],
        return_type: Some(kw::void()),
        body: vec![Stmt::Expr(started)],
    });
    let init = ast.add_expr(Expr::New {
        class_name: REC_CLASS.into(),
        args: vec![tla_lit, pending, ord, parents, run],
        type_args: Vec::new(),
    });
    Stmt::LetDecl {
        mutable: false,
        name: rec_name(k),
        type_ann: Some(REC_CLASS.into()),
        init,
        is_var: false,
    }
}

/// The run function of record `k`, async for a module that awaits.
pub(super) fn run_fn(ast: &mut Ast, k: usize, tla: bool, body: Vec<Stmt>) -> Stmt {
    let name = run_name(k);
    if tla {
        ast.async_fns.insert(name.clone());
    }
    let ret = if tla { "Promise<void>" } else { kw::VOID };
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

/// `__torajs_tla_arm(__tla_rec_<k>);`: the synchronous pass reached
/// module `k`.
pub(super) fn arm(ast: &mut Ast, k: usize) -> Stmt {
    let rec = ident(ast, &rec_name(k));
    Stmt::Expr(call(ast, "__torajs_tla_arm", vec![rec]))
}

/// `await __torajs_tla_root(__tla_rec_<k>);`: the top level waits for
/// the entry's evaluation.
pub(super) fn await_root(ast: &mut Ast, k: usize) -> Stmt {
    let rec = ident(ast, &rec_name(k));
    let root = call(ast, "__torajs_tla_root", vec![rec]);
    let read = ast.add_expr(Expr::Member {
        obj: root,
        name: "value".into(),
    });
    ast.await_value_reads.insert(read);
    Stmt::Expr(read)
}

fn rec_name(k: usize) -> String {
    format!("__tla_rec_{k}")
}

fn run_name(k: usize) -> String {
    format!("__tla_run_{k}")
}

fn ident(ast: &mut Ast, name: &str) -> ExprId {
    ast.add_expr(Expr::Ident(name.to_string()))
}

fn call(ast: &mut Ast, name: &str, args: Vec<ExprId>) -> ExprId {
    let callee = ident(ast, name);
    ast.add_expr(Expr::Call { callee, args })
}
