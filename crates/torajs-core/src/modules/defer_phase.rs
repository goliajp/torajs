//! `import defer * as ns from "m"` (import-defer proposal): m loads and
//! links with its importer, and its body runs at the first string-keyed
//! read of the deferred namespace object (proposal §10.4.6.14
//! GetModuleExportsList → §16.2.1.4.1 EvaluateModuleSync).
//!
//! A deferred request waits until the entry's static closure has been
//! walked, so every module that some eager request reaches has already
//! claimed its body for program start (§16.2.1.5.3.1 InnerModuleEvaluation
//! only skips the deferred edge). Each module first named by a deferred
//! request then opens a [`Group`]: the walks of that module and of the
//! modules it requests eagerly collect their evaluation statements in
//! the group, and the group's body function runs them in dependency
//! order. Declarations still land at the top level, as for a dynamic
//! import candidate.
//!
//! The namespace object is a proxy over a non-extensible, null-prototype
//! target holding the export keys and `@@toStringTag` "Deferred Module"
//! (§10.4.6.12 steps 9.3–9.4): a symbol key or `"then"`
//! (§10.4.6.13 IsSymbolLikeNamespaceKey) answers from the target without
//! evaluating; any other key evaluates the group (a TypeError while it is
//! evaluating, the stored error once it threw) and answers from the
//! module's ordinary namespace object. `[[Set]]` is false (§10.4.6.9);
//! `[[GetPrototypeOf]]`, `[[SetPrototypeOf]]`, `[[IsExtensible]]` and
//! `[[PreventExtensions]]` are the target's own.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

use crate::ast::{Ast, Expr, Stmt};

use super::WorkItem;
use super::graph::ModuleGraph;
use super::namespace_objlit::{namespace_objlit_expr, sorted_exports};
use super::ns_tables::NsTables;
use super::resolve_state::ResolveState;

/// One module named by a deferred request, with the modules whose
/// bodies its evaluation runs.
pub(super) struct Group {
    root: PathBuf,
    /// The alias the module's ordinary namespace object is walked under.
    src: String,
    /// The importers' bindings of the deferred namespace.
    aliases: Vec<String>,
    /// Per module of the group, its evaluation statements in source order.
    bodies: HashMap<PathBuf, Vec<Stmt>>,
}

#[derive(Default)]
pub(super) struct DeferState {
    /// Deferred requests met while the static closure is still walking.
    pub(super) held: VecDeque<WorkItem>,
    groups: Vec<Group>,
    by_path: HashMap<PathBuf, usize>,
    /// The group of the walk in progress.
    pub(super) walking: Option<usize>,
}

impl DeferState {
    /// Every importer binding of a deferred namespace.
    pub(super) fn aliases(&self) -> impl Iterator<Item = String> + '_ {
        self.groups.iter().flat_map(|g| g.aliases.iter().cloned())
    }
}

/// Takes a popped request: a deferred one is held back during the
/// static phase, joins the group already open for its module (one
/// deferred namespace object per module), or opens a group and walks
/// the module under the group's namespace alias.
pub(super) fn admit(
    st: &mut ResolveState,
    mut item: WorkItem,
    static_phase: bool,
) -> Option<WorkItem> {
    let d = &mut st.defer;
    if !item.deferred {
        d.walking = item.group;
        return Some(item);
    }
    if static_phase {
        d.held.push_back(item);
        return None;
    }
    let alias = item.namespace_alias.take()?;
    if let Some(&k) = d.by_path.get(&item.path) {
        // a module walked twice queues its deferred clauses twice
        if !d.groups[k].aliases.contains(&alias) {
            d.groups[k].aliases.push(alias);
        }
        return None;
    }
    let k = d.groups.len();
    let src = format!("__defer_src_{k}");
    d.groups.push(Group {
        root: item.path.clone(),
        src: src.clone(),
        aliases: vec![alias],
        bodies: HashMap::new(),
    });
    d.by_path.insert(item.path.clone(), k);
    d.walking = Some(k);
    item.namespace_alias = Some(src);
    item.group = Some(k);
    Some(item)
}

/// The requests a group's walk queued eagerly are evaluated by the
/// group too.
pub(super) fn join_walk_group(d: &DeferState, work: &mut VecDeque<WorkItem>, mark: usize) {
    let Some(k) = d.walking else { return };
    for w in work.iter_mut().skip(mark) {
        if !w.deferred && w.group.is_none() {
            w.group = Some(k);
        }
    }
}

/// Where a walk's evaluation statements go instead of program start: its
/// group's body, or a dynamic-import candidate's (keyed by its alias).
/// A candidate that is the entry itself has no body to run at its import:
/// the entry IS the program, already evaluating (§16.2.1.5.3 — an
/// `import()` of a module in that status hands back its namespace
/// without a second evaluation).
pub(super) fn body_slot<'a>(
    d: &'a mut DeferState,
    dyn_bodies: &'a mut HashMap<String, Vec<Stmt>>,
    namespace_alias: &Option<String>,
    defer_body: bool,
    target_path: &Path,
    entry_path: &Option<PathBuf>,
) -> Option<&'a mut Vec<Stmt>> {
    if !defer_body {
        return None;
    }
    if let Some(k) = d.walking {
        return Some(
            d.groups[k]
                .bodies
                .entry(target_path.to_path_buf())
                .or_default(),
        );
    }
    namespace_alias
        .as_ref()
        .filter(|_| target_path.canonicalize().ok() != *entry_path)
        .map(|a| dyn_bodies.entry(a.clone()).or_default())
}

const HELPER_SRC: &str = r#"
function __torajs_defer_eval(__m: any, __run: any): void {
  if (__m.state === 2) {
    return;
  }
  if (__m.state === 3) {
    throw __m.err;
  }
  if (__m.state === 1 || __m.blocked) {
    throw new TypeError("a deferred module was read while it is evaluating");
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
      __torajs_defer_eval(__m, __run);
      return __ns[__k];
    },
    getOwnPropertyDescriptor(__o: any, __k: any): any {
      if (__like(__k)) {
        return Reflect.getOwnPropertyDescriptor(__o, __k);
      }
      __torajs_defer_eval(__m, __run);
      return Reflect.getOwnPropertyDescriptor(__ns, __k);
    },
    defineProperty(__o: any, __k: any, __d: any): boolean {
      if (__like(__k)) {
        return Reflect.defineProperty(__o, __k, __d);
      }
      __torajs_defer_eval(__m, __run);
      return Reflect.defineProperty(__ns, __k, __d);
    },
    has(__o: any, __k: any): boolean {
      if (__like(__k)) {
        return Reflect.has(__o, __k);
      }
      __torajs_defer_eval(__m, __run);
      return Reflect.has(__ns, __k);
    },
    deleteProperty(__o: any, __k: any): boolean {
      if (__like(__k)) {
        return Reflect.deleteProperty(__o, __k);
      }
      __torajs_defer_eval(__m, __run);
      return Reflect.deleteProperty(__ns, __k);
    },
    ownKeys(__o: any): any {
      __torajs_defer_eval(__m, __run);
      return Reflect.ownKeys(__o);
    },
    set(): boolean {
      return false;
    },
  });
  return __m.ns;
}
"#;

/// Lands every group in front of the injections: the two helpers, then
/// per group the module's ordinary namespace object (moved there from
/// where the walk put it, or minted from the fields its first walk
/// recorded when the namespace request was filtered as a repeat), the
/// memo, the body function and the importers' bindings. A deferred
/// namespace exists before any module evaluates, so a module may read it
/// at its top level; the object's fields over later declarations are
/// cells that know their dead zone (`ns_live_exports`).
///
/// A group that reaches the entry (the entry's own included) cannot
/// evaluate until the entry's last statement ran; a group whose body
/// awaits ([`return_async_bodies`]) is evaluating until its root's last
/// statement ran.
#[allow(clippy::too_many_arguments)]
pub(super) fn land_groups(
    ast: &mut Ast,
    injections: &mut Vec<Stmt>,
    d: &DeferState,
    async_groups: &[bool],
    graph: &ModuleGraph,
    ns: &NsTables,
    entry_path: &Option<PathBuf>,
) {
    if d.groups.is_empty() {
        return;
    }
    let order = graph.evaluation_order();
    let mut head = parse_helpers(ast);
    for (k, g) in d.groups.iter().enumerate() {
        let awaits = async_groups[k];
        let mut body: Vec<Stmt> = Vec::new();
        for p in order.iter().filter(|_| !awaits) {
            if let Some(b) = g.bodies.get(p) {
                body.extend(b.iter().cloned());
            }
        }
        // §16.2.1.4.1.2 ReadyForSyncExecution: a module that reaches the
        // entry cannot evaluate while the entry is evaluating
        let blocked = entry_path
            .as_ref()
            .is_some_and(|e| graph.eval_reaches(&g.root, e));
        let state = if awaits { 1.0 } else { 0.0 };
        let at = injections
            .iter()
            .position(|s| matches!(s, Stmt::LetDecl { name, .. } if *name == g.src));
        let src = match at {
            Some(i) => injections.remove(i),
            None => mint_src(ast, &g.src, ns.fields_by_path.get(&g.root)),
        };
        let memo = memo_name(k);
        let run = format!("__defer_body_{k}");
        head.push(src);
        head.push(memo_decl(ast, &memo, state, blocked));
        head.push(Stmt::FnDecl {
            name: run.clone(),
            type_params: Vec::new(),
            params: Vec::new(),
            return_type: Some("void".to_string()),
            body,
            is_generator: false,
            span: crate::lexer::Span { start: 0, end: 0 },
        });
        for alias in &g.aliases {
            head.push(alias_decl(ast, alias, &memo, &g.src, &run));
        }
        if blocked {
            let done = set_memo(ast, &memo, "blocked", Expr::Bool(false));
            ast.stmts.push(done);
        }
    }
    injections.splice(0..0, head);
}

/// A group whose body awaits is not deferred (§16.2.1.5.3.2
/// GatherAsynchronousTransitiveDependencies evaluates it with its
/// importer): each module's statements go back to its own section,
/// after its declarations, and the root's section ends by marking the
/// group evaluated. Answers, per group, whether it awaits.
pub(super) fn return_async_bodies(
    ast: &mut Ast,
    d: &DeferState,
    by_path: &mut HashMap<PathBuf, Vec<Stmt>>,
) -> Vec<bool> {
    let mut out = Vec::with_capacity(d.groups.len());
    for (k, g) in d.groups.iter().enumerate() {
        let awaits = g
            .bodies
            .values()
            .flatten()
            .any(|s| crate::ast::stmt_has_await(ast, s));
        if awaits {
            for (p, b) in &g.bodies {
                by_path
                    .entry(p.clone())
                    .or_default()
                    .extend(b.iter().cloned());
            }
            let done = set_memo(ast, &memo_name(k), "state", Expr::Number(2.0));
            by_path.entry(g.root.clone()).or_default().push(done);
        }
        out.push(awaits);
    }
    out
}

fn memo_name(k: usize) -> String {
    format!("__defer_memo_{k}")
}

/// `let <src> = { … }` over the fields a module's first namespace walk
/// recorded (`NsTables::fields_by_path`).
fn mint_src(ast: &mut Ast, src: &str, fields: Option<&Vec<(String, String)>>) -> Stmt {
    let sorted = sorted_exports(fields.map_or(&[][..], Vec::as_slice));
    let init = namespace_objlit_expr(ast, &sorted);
    ast.namespace_bindings.insert(src.to_string(), sorted);
    Stmt::LetDecl {
        mutable: false,
        name: src.to_string(),
        type_ann: None,
        init,
        is_var: false,
    }
}

/// `<memo>.<field> = <value>;`
fn set_memo(ast: &mut Ast, memo: &str, field: &str, value: Expr) -> Stmt {
    let obj = ident(ast, memo);
    let target = ast.add_expr(Expr::Member {
        obj,
        name: field.to_string(),
    });
    let value = ast.add_expr(value);
    Stmt::Expr(ast.add_expr(Expr::Assign { target, value }))
}

fn ident(ast: &mut Ast, name: &str) -> crate::ast::ExprId {
    ast.add_expr(Expr::Ident(name.to_string()))
}

/// `const <memo>: any = { state, err: undefined, ns: undefined, blocked };`
/// — state 0 unevaluated, 1 evaluating, 2 evaluated, 3 threw; `blocked`
/// while the entry the module reaches is evaluating.
fn memo_decl(ast: &mut Ast, memo: &str, state: f64, blocked: bool) -> Stmt {
    let state = ast.add_expr(Expr::Number(state));
    let err = ident(ast, "undefined");
    let ns = ident(ast, "undefined");
    let blocked = ast.add_expr(Expr::Bool(blocked));
    let init = ast.add_expr(Expr::ObjectLit {
        fields: vec![
            ("state".into(), state),
            ("err".into(), err),
            ("ns".into(), ns),
            ("blocked".into(), blocked),
        ],
    });
    Stmt::LetDecl {
        mutable: false,
        name: memo.to_string(),
        type_ann: Some("any".to_string()),
        init,
        is_var: false,
    }
}

/// `const <alias>: any = __torajs_defer_ns(<memo>, <src>, <run>);`
fn alias_decl(ast: &mut Ast, alias: &str, memo: &str, src: &str, run: &str) -> Stmt {
    let callee = ident(ast, "__torajs_defer_ns");
    let args = vec![ident(ast, memo), ident(ast, src), ident(ast, run)];
    let init = ast.add_expr(Expr::Call { callee, args });
    Stmt::LetDecl {
        mutable: false,
        name: alias.to_string(),
        type_ann: Some("any".to_string()),
        init,
        is_var: false,
    }
}

fn parse_helpers(ast: &mut Ast) -> Vec<Stmt> {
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
    ast.stmts.split_off(offset)
}
