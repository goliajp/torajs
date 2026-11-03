//! The runtime helpers every `import defer` program carries, parsed
//! from source into the program's arena.

use crate::ast::{Ast, Stmt};

const HELPER_SRC: &str = r#"
function __torajs_defer_eval(__m: any, __run: any, __read: boolean): void {
  if (__m.state === 2) {
    return;
  }
  if (__m.state === 3) {
    throw __m.err;
  }
  if (__read && !__torajs_defer_ready(__m)) {
    throw new TypeError("a deferred module was read while a module it reaches is evaluating");
  }
  if (__m.state === 1) {
    return;
  }
  __m.state = 1;
  try {
    __run();
  } catch (__e) {
    __m.state = 3;
    __m.err = __e;
    throw __e;
  }
  __m.state = 2;
}

function __torajs_defer_ready(__m: any): boolean {
  if (__m.blocked > 0) {
    return false;
  }
  const __r: any[] = __m.reach;
  for (let __i = 0; __i < __r.length; __i++) {
    if (__r[__i].state === 1) {
      return false;
    }
  }
  return true;
}

function __torajs_defer_ns(__m: any, __ns: any, __run: any): any {
  if (__m.ns !== undefined) {
    return __m.ns;
  }
  const __t: any = Object.create(null);
  // indexed over `any[]`: the checker types Reflect.ownKeys as string[]
  const __ks: any[] = Reflect.ownKeys(__ns);
  for (let __i = 0; __i < __ks.length; __i++) {
    const __k: any = __ks[__i];
    if (typeof __k === "string" && __k !== "then") {
      Object.defineProperty(__t, __k, { value: undefined, writable: true, enumerable: true, configurable: false });
    }
  }
  Object.defineProperty(__t, Symbol.toStringTag, { value: "Deferred Module" });
  Object.preventExtensions(__t);
  const __like = (__k: any): boolean => typeof __k === "symbol" || __k === "then";
  __m.ns = new Proxy(__t, {
    get(__o: any, __k: any, __r: any): any {
      if (__like(__k)) {
        return Reflect.get(__o, __k, __r);
      }
      __torajs_defer_eval(__m, __run, true);
      return __ns[__k];
    },
    getOwnPropertyDescriptor(__o: any, __k: any): any {
      if (__like(__k)) {
        return Reflect.getOwnPropertyDescriptor(__o, __k);
      }
      __torajs_defer_eval(__m, __run, true);
      return Reflect.getOwnPropertyDescriptor(__ns, __k);
    },
    defineProperty(__o: any, __k: any, __d: any): boolean {
      if (__like(__k)) {
        return Reflect.defineProperty(__o, __k, __d);
      }
      __torajs_defer_eval(__m, __run, true);
      return Reflect.defineProperty(__ns, __k, __d);
    },
    has(__o: any, __k: any): boolean {
      if (__like(__k)) {
        return Reflect.has(__o, __k);
      }
      __torajs_defer_eval(__m, __run, true);
      return Reflect.has(__ns, __k);
    },
    deleteProperty(__o: any, __k: any): boolean {
      if (__like(__k)) {
        return Reflect.deleteProperty(__o, __k);
      }
      __torajs_defer_eval(__m, __run, true);
      return Reflect.deleteProperty(__ns, __k);
    },
    ownKeys(__o: any): any {
      __torajs_defer_eval(__m, __run, true);
      return Reflect.ownKeys(__o);
    },
    set(): boolean {
      return false;
    },
  });
  return __m.ns;
}
"#;

pub(super) fn parse_helpers(ast: &mut Ast) -> Vec<Stmt> {
    let tokens = crate::lexer::tokenize(HELPER_SRC).expect("import-defer helper lex");
    let expr_base = ast.exprs.len();
    let type_ann_base = ast.type_ann_spans.len();
    let offset =
        crate::parser::parse_into(HELPER_SRC, &tokens, ast).expect("import-defer helper parse");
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
