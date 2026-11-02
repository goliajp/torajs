//! The class spelling an un-annotated `new` init registers under: the
//! user class's own name, or the builtin collection's. Moved out of
//! `init_ann` whole, the same family split by the constructor it
//! names.

use crate::ast::{Ast, Expr, ExprId, Stmt};

/// The class spelling of an un-annotated `new C(...)` init — the
/// synthesized annotation a top-level binding promotes under, in the
/// [`super::objlit_literal_inlobj_ann`] / `arrlit_literal_elem_ann` family.
///
/// `desugar_classes` has already rewritten `new C(args)` into a call
/// to the synthesized `__new_C` factory by the time either consumer
/// asks, so the spelling is the name that factory carries. Requiring
/// the factory to EXIST is what keeps this to classes the program
/// declares: a `new` whose target the compiler could not resolve to
/// a class never got one (`NewDynamic`), and so never answers here.
///
/// The nominal type is the whole point. `any_promote_init` refuses
/// class instances deliberately — boxing one away demotes every
/// main-side method call to the any-lane (rotation 238) — but that
/// refusal left the binding with no home at all, so a named fn
/// reading it died with "unknown identifier": `let e = new Error(…)`
/// plus any `function f() { … e … }` did not compile, while the same
/// program with `let e: Error` written out did. Under its own
/// spelling the binding rides exactly the lane the written
/// annotation already rides.
pub fn new_class_ann(ast: &Ast, init: ExprId) -> Option<String> {
    let Expr::Call { callee, .. } = ast.get_expr(init) else {
        return None;
    };
    let Expr::Ident(fname) = ast.get_expr(*callee) else {
        return None;
    };
    let class = fname.strip_prefix("__new_")?;
    crate::ast::toplevel_stmts_flat(ast)
        .iter()
        .any(|s| matches!(s, Stmt::FnDecl { name, .. } if name.as_str() == fname.as_str()))
        .then(|| class.to_string())
}

/// The collection spelling of an un-annotated `new Map()` /
/// `new Set()` / `new WeakMap()` / `new WeakSet()` init (and of the
/// other builtins below) — the sibling of [`new_class_ann`] for the
/// builtins no factory claims.
///
/// `desugar_builtin_new` rewrites `new Date` / `new Array` /
/// `new RegExp` and friends into shapes the promote arms already
/// read, which is why a `const d = new Date(0)` has had a global
/// home all along. It does not rewrite the four collections, so they
/// reached neither the slot-shape table (which has no `Expr::New`
/// arm) nor the factory spelling above, and `const m = new Map()`
/// plus any `function f() { … m.get(k) … }` answered "unknown
/// identifier `m`" — while the identical program with
/// `const m: Map<string, number>` written out worked.
///
/// A user-declared `class Map` cannot reach here: `desugar_classes`
/// turns its `new` into a `__new_Map(...)` call, and
/// `route_non_class_new` has already run — an `Expr::New` still
/// holding a bare name is one nobody claimed. That is the same
/// argument [`new_class_ann`] makes from the other side.
///
/// The written type arguments are carried through when the program
/// gave any, in the parser's own canonical spelling — it joins
/// generic arguments with `|`, not `,` (`parser::type_ann`), so
/// `new Map<string, number>()` spells `Map<string|number>`. Joining
/// them the way the source reads left `Map<string, number>`
/// unresolvable and the binding main-local, while the single-argument
/// `Set<number>` promoted fine and hid it. An argument spelling that
/// still does not resolve leaves the binding main-local, the way
/// every sibling arm fails.
pub fn collection_new_ann(ast: &Ast, init: ExprId) -> Option<String> {
    let Expr::New {
        class_name,
        type_args,
        ..
    } = ast.get_expr(init)
    else {
        return None;
    };
    // A proxy impersonates its target, so the checker types `new
    // Proxy(…)` `any` and there is no `Proxy` instance type to spell.
    if class_name == "Proxy" {
        return Some("any".to_string());
    }
    // Each typed array (the §23.2 constructors plus Float16Array)
    // spells its own type, like the collections and buffers do: the
    // exact string `const a: Float64Array = …` writes, which is the
    // lane this function feeds.
    let spells_own_type = matches!(
        class_name.as_str(),
        "Map"
            | "Set"
            | "WeakMap"
            | "WeakSet"
            | "WeakRef"
            | "ArrayBuffer"
            | "DataView"
            | "FinalizationRegistry"
    ) || crate::ssa_lower_call_typedarray::kind_of_name(class_name).is_some();
    if !spells_own_type {
        return None;
    }
    Some(if type_args.is_empty() {
        class_name.clone()
    } else {
        format!("{class_name}<{}>", type_args.join("|"))
    })
}
