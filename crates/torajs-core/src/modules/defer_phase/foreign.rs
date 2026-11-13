//! The two groups that answer no deferred namespace of an ES module
//! (`helper`): a CommonJS `require` of an ES module, and an `import
//! defer` of a CommonJS file.
//!
//! A require (`cjs::require_esm`) binds the module's status record
//! instead, `{ m, ns, run, eager, tla }`: its memo, its namespace object,
//! its evaluation function, whether the module graph evaluates it in
//! place (a unit with no evaluation function of its own that no
//! `import()` candidate holds the body of), and whether its graph holds
//! a top-level `await`. `__torajs_require_esm` throws Node's
//! `ERR_REQUIRE_ASYNC_MODULE` error for the last, evaluated or not;
//! otherwise it answers the namespace of a module that evaluated, and
//! evaluates one that has its own function and is ready first, a module
//! the graph evaluates later included (`adopt`). Any other throws Node's
//! `ERR_REQUIRE_CYCLE_MODULE` error: a module evaluating (the require
//! runs below it), one with a module it reaches evaluating, and one the
//! module graph evaluates in place that `adopt` could not move and the
//! graph has not reached.
//!
//! A CommonJS file's names are the properties its exports hold once its
//! body ran (`cjs::esm_import`), so its deferred namespace learns them
//! at its first read: the target starts extensible with only
//! `@@toStringTag`, and the read that evaluates the file copies the
//! snapshot's own properties onto it and makes it non-extensible. A
//! proxy must report a non-extensible target as such, so
//! `[[IsExtensible]]` and `[[PreventExtensions]]` evaluate the file too,
//! where on an ES module's they read nothing.

use std::path::Path;

use crate::ast::{Ast, Expr, ExprId, Stmt};

use super::land::{body_name, ident, memo_name};

/// The binding a require of an ES module reads.
pub(super) fn is_require(alias: &str) -> bool {
    alias.starts_with("__cjs_esm")
}

/// How a require treats the module its status record is for.
pub(super) struct RequireKind {
    /// the module graph evaluates it in place
    pub(super) eager: bool,
    /// its graph holds a top-level `await`
    pub(super) tla: bool,
}

/// `{ m: <memo>, ns: <src>, run: <body>, eager, tla }` for unit `u`.
pub(super) fn require_record(ast: &mut Ast, u: usize, src: &str, kind: RequireKind) -> ExprId {
    let fields = vec![
        ("m".into(), ident(ast, &memo_name(u))),
        ("ns".into(), ident(ast, src)),
        ("run".into(), ident(ast, &body_name(u))),
        ("eager".into(), ast.add_expr(Expr::Bool(kind.eager))),
        ("tla".into(), ast.add_expr(Expr::Bool(kind.tla))),
    ];
    ast.add_expr(Expr::ObjectLit { fields })
}

/// `__torajs_defer_ns_cjs(<memo>, <src>, <body>, "<field>")`: the
/// deferred namespace of the CommonJS file whose ordinary namespace
/// object is `src`, the snapshot its field `__cjsio<j>_ns` holds.
pub(super) fn cjs_namespace(
    ast: &mut Ast,
    u: usize,
    src: &str,
    fields: Option<&Vec<(String, String)>>,
) -> ExprId {
    let field = (fields.into_iter().flatten())
        .map(|(name, _)| name)
        .find(|n| crate::modules::cjs::is_snapshot_field(n))
        .expect("a CommonJS file's section exports its snapshot")
        .clone();
    let callee = ident(ast, "__torajs_defer_ns_cjs");
    let args = vec![
        ident(ast, &memo_name(u)),
        ident(ast, src),
        ident(ast, &body_name(u)),
        ast.add_expr(Expr::String(field.as_str().into())),
    ];
    ast.add_expr(Expr::Call { callee, args })
}

/// Whether the group of `root` is a CommonJS file's.
pub(super) fn is_cjs(root: &Path) -> bool {
    crate::modules::cjs::is_commonjs(root)
}

/// The helpers the program's foreign groups need.
pub(super) fn parse_helpers(ast: &mut Ast, require: bool, cjs: bool) -> Vec<Stmt> {
    let mut src = String::new();
    if require {
        src.push_str(REQUIRE_SRC);
    }
    if cjs {
        src.push_str(CJS_NS_SRC);
    }
    if src.is_empty() {
        return Vec::new();
    }
    crate::parser::entry::synth::parse_synth_source(ast, &src)
        .expect("foreign deferred namespace helper parse")
}

const REQUIRE_SRC: &str = r#"
function __torajs_require_esm(__r: any, __p: string, __from: string): any {
  const __m: any = __r.m;
  if (__r.tla) {
    const __a: any = new Error(
      "require() cannot be used on an ESM graph with top-level await. Use import() instead. " +
        "To see where the top-level await comes from, use --experimental-print-required-tla." +
        "\nRequired module: " + __p + "\nRequire stack:\n- " + __from,
    );
    __a.code = "ERR_REQUIRE_ASYNC_MODULE";
    throw __a;
  }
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

const CJS_NS_SRC: &str = r#"
function __torajs_defer_ns_cjs(__m: any, __src: any, __run: any, __field: string): any {
  if (__m.ns !== undefined) {
    return __m.ns;
  }
  const __t: any = Object.create(null);
  Object.defineProperty(__t, Symbol.toStringTag, { value: "Deferred Module" });
  let __snap: any = undefined;
  const __eval = (): any => {
    __torajs_defer_eval(__m, __run, true);
    if (__snap === undefined) {
      __snap = __src[__field];
      const __ks: any[] = Reflect.ownKeys(__snap);
      for (let __i = 0; __i < __ks.length; __i++) {
        const __k: any = __ks[__i];
        if (typeof __k === "string" && __k !== "then") {
          Object.defineProperty(__t, __k, Reflect.getOwnPropertyDescriptor(__snap, __k));
        }
      }
      Object.preventExtensions(__t);
    }
    return __snap;
  };
  const __like = (__k: any): boolean => typeof __k === "symbol" || __k === "then";
  __m.ns = new Proxy(__t, {
    get(__o: any, __k: any, __r: any): any {
      if (__like(__k)) {
        return Reflect.get(__o, __k, __r);
      }
      return __eval()[__k];
    },
    getOwnPropertyDescriptor(__o: any, __k: any): any {
      if (__like(__k)) {
        return Reflect.getOwnPropertyDescriptor(__o, __k);
      }
      return Reflect.getOwnPropertyDescriptor(__eval(), __k);
    },
    defineProperty(__o: any, __k: any, __d: any): boolean {
      if (__like(__k)) {
        return Reflect.defineProperty(__o, __k, __d);
      }
      return Reflect.defineProperty(__eval(), __k, __d);
    },
    has(__o: any, __k: any): boolean {
      if (__like(__k)) {
        return Reflect.has(__o, __k);
      }
      return Reflect.has(__eval(), __k);
    },
    deleteProperty(__o: any, __k: any): boolean {
      if (__like(__k)) {
        return Reflect.deleteProperty(__o, __k);
      }
      return Reflect.deleteProperty(__eval(), __k);
    },
    ownKeys(__o: any): any {
      __eval();
      return Reflect.ownKeys(__o);
    },
    isExtensible(__o: any): boolean {
      __eval();
      return Reflect.isExtensible(__o);
    },
    preventExtensions(__o: any): boolean {
      __eval();
      return Reflect.preventExtensions(__o);
    },
    set(): boolean {
      return false;
    },
  });
  return __m.ns;
}
"#;
