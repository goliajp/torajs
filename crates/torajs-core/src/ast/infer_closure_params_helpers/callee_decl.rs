//! Where the signature of a called expression is written, read off the
//! declaration the callee resolves to, the call it is, or the shape of
//! the expression, never off a name alone.
//!
//! A binding and a function declaration elsewhere can share a name.
//! Keyed by name, `const op = (n, f) => f(n)` inside one function took
//! the positions of a top-level `function op(a, n)`, so the closure
//! argument was typed as the number the top-level function takes there
//! and the call answered NaN; `const op = pick()` beside a top-level
//! `function op(n, a: (s: string) => string)` typed the arrow handed to
//! it a string taker and the program was refused.

use std::cell::OnceCell;
use std::collections::HashMap;

use crate::ast::infer_closure_lets::lifted_closure_name;
use crate::ast::infer_closure_params::{AnnScopes, SoleBindings};
use crate::ast::infer_closure_typevars::{UserFnHintSinks, apply_user_fn_callee_hint};
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::ast_closure_param_tag::decl_table::{DeclId, DeclKind, Scopes};
use crate::ast_closure_param_tag::{push_child_stmts, slot_bind};
use crate::num_width::{fn_type_canon, split_fn_type};

mod element;
mod shape;

type Anns = HashMap<String, Vec<Option<String>>>;
type TypeParams = HashMap<String, Vec<String>>;

/// What a call through an expression is typed against.
#[derive(Clone, PartialEq, Debug)]
pub(in crate::ast) enum Sig {
    /// a function declaration, by name, with the count of leading
    /// synthetic params (`__env`, `__this`) the call does not pass
    Decl(String, usize),
    /// a function type annotation
    Face(String),
    /// nothing the program writes: the arguments get no seed
    Unknown,
}

/// The binding a callee name reads, as far as its signature goes.
enum Bound {
    /// the function declaration of that name, never reassigned
    Fn,
    /// a let bound to an arrow: the declaration lifted out of it
    Closure(String, usize),
    /// another let, by its initializer
    Let(ExprId),
    /// a `for … of` head, by its read of each element; true when a
    /// function declaration elsewhere has its name
    Head(ExprId, bool),
    Unknown,
}

/// The function declarations' written signatures, by name, and the
/// program-wide tables a callee's binding is read through, each built
/// when the first call that needs it asks.
pub(in crate::ast) struct CalleeSigs {
    params: Anns,
    type_params: TypeParams,
    rets: HashMap<String, String>,
    shifts: HashMap<String, usize>,
    scopes: OnceCell<Scopes>,
    for_heads: OnceCell<HashMap<DeclId, Option<ExprId>>>,
    heads: OnceCell<HashMap<ExprId, element::Head>>,
    lets: OnceCell<HashMap<ExprId, (bool, Option<String>)>>,
    assigned: OnceCell<Vec<(ExprId, String)>>,
}

/// Where a call is read: the receiver table at the call, and the
/// program-wide count of bindings.
#[derive(Clone, Copy)]
pub(in crate::ast) struct CallSite<'s, 'a> {
    pub call: ExprId,
    pub scopes: &'s AnnScopes,
    pub sole: &'s SoleBindings<'a>,
}

/// How many initializers, returns and arms one reading follows.
const MAX_DEPTH: u32 = 32;

impl CalleeSigs {
    /// `params`, `type_params` and `rets` (the written return types)
    /// by function declaration name; `shifts` the count of leading
    /// synthetic params of each declaration that has some.
    pub(in crate::ast) fn new(
        params: Anns,
        type_params: TypeParams,
        rets: HashMap<String, String>,
        shifts: HashMap<String, usize>,
    ) -> Self {
        CalleeSigs {
            params,
            type_params,
            rets,
            shifts,
            scopes: OnceCell::new(),
            for_heads: OnceCell::new(),
            heads: OnceCell::new(),
            lets: OnceCell::new(),
            assigned: OnceCell::new(),
        }
    }

    /// Seed the closure and container arguments of the direct call
    /// `call` through `callee`. `own` is the fn-typed parameter of the
    /// enclosing function the callee names, which shadows anything
    /// else of that name.
    pub(in crate::ast) fn seed_call(
        &self,
        ast: &Ast,
        (callee, args, closure_args): (ExprId, &[ExprId], &[(usize, String)]),
        at: CallSite<'_, '_>,
        own: Option<&Vec<Option<String>>>,
        sinks: UserFnHintSinks<'_>,
    ) {
        let face_pos;
        let (pos, tps): (&[Option<String>], _) = match own {
            Some(anns) => (anns, None),
            None => match self.of(ast, callee, at, 0) {
                Sig::Decl(name, shift) => {
                    let Some(p) = self.params.get(&name) else {
                        return;
                    };
                    let tps = self.type_params.get(&name).map(Vec::as_slice);
                    (p.get(shift..).unwrap_or_default(), tps)
                }
                Sig::Face(face) => {
                    let Some(p) = face_params(&face) else {
                        return;
                    };
                    face_pos = p;
                    (&face_pos, None)
                }
                Sig::Unknown => return,
            },
        };
        let site = (at.call, Some(at.scopes.at(ast, at.call)));
        apply_user_fn_callee_hint(ast, site, args, closure_args, pos, tps, sinks);
    }

    /// Does the identifier `e`, reading `name`, call the program's
    /// function declaration of that name?
    pub(in crate::ast) fn reads_fn_decl(
        &self,
        ast: &Ast,
        e: ExprId,
        name: &str,
        sole: &SoleBindings<'_>,
    ) -> bool {
        matches!(
            self.bound(ast, e, name, sole),
            Bound::Fn | Bound::Head(_, true)
        )
    }

    /// The signature a call through the identifier `e` reads.
    fn ident(&self, ast: &Ast, e: ExprId, name: &str, at: CallSite<'_, '_>, depth: u32) -> Sig {
        match self.bound(ast, e, name, at.sole) {
            Bound::Fn => Sig::Decl(name.to_string(), 0),
            Bound::Closure(f, shift) => Sig::Decl(f, shift),
            Bound::Let(init) => match self.lets(ast).get(&init) {
                // a binding the program may rebind holds whatever it
                // was last given
                Some((false, Some(ann))) => face(ann),
                Some((false, None)) => self.of(ast, init, at, depth + 1),
                _ => Sig::Unknown,
            },
            // a loop head whose element no written type answers still
            // reads the function declaration of its name: unseeded, the
            // arrow handed to it is called with the wrong widths and
            // answers a wrong value, where the declaration's types
            // refuse the program
            Bound::Head(elem, by_name) => match self.head(ast, elem, at, depth + 1) {
                Sig::Unknown if by_name => Sig::Decl(name.to_string(), 0),
                sig => sig,
            },
            Bound::Unknown => Sig::Unknown,
        }
    }

    /// The binding the identifier `e` reads. A name the program binds
    /// once is that binding wherever it is read; any other is resolved
    /// by scope.
    fn bound(&self, ast: &Ast, e: ExprId, name: &str, sole: &SoleBindings<'_>) -> Bound {
        if sole.count(name) == 1 {
            let rebound = || self.assigned(ast).iter().any(|(_, n)| n == name);
            if self.params.contains_key(name) {
                return if rebound() { Bound::Unknown } else { Bound::Fn };
            }
            return match sole.sole(name).and_then(|d| d.init) {
                Some(init) => match lifted_closure_name(ast, init) {
                    Some(f) => self.closure(f),
                    None if rebound() => Bound::Unknown,
                    None if self.is_head(ast, init) => Bound::Head(init, false),
                    None => Bound::Let(init),
                },
                None => Bound::Unknown,
            };
        }
        if sole.count(name) == 0 {
            return Bound::Unknown;
        }
        let scopes = self.scopes(ast);
        if let Some((f, shift)) = scopes.lifted_let(e) {
            return Bound::Closure(f.to_string(), shift);
        }
        if let Some((d, _)) = scopes.fn_itself(e) {
            let mut targets = self.assigned(ast).iter();
            let rebound = targets.any(|(t, _)| scopes.decls_of(*t).any(|o| o == d));
            return if rebound { Bound::Unknown } else { Bound::Fn };
        }
        let mut all = scopes.of(e);
        let Some(Some(d)) = all.next() else {
            return Bound::Unknown;
        };
        if !all.all(|o| o == Some(d)) {
            return Bound::Unknown;
        }
        // a binding the program writes holds whatever it was last given
        let mut targets = self.assigned(ast).iter();
        let rebound = targets.any(|(t, _)| scopes.decls_of(*t).any(|o| o == d));
        let by_name = self.params.contains_key(name);
        match (&scopes.decl(d).kind, self.for_heads(ast).get(&d)) {
            (DeclKind::Let(_), _) if rebound => Bound::Unknown,
            (DeclKind::Let(init), _) => Bound::Let(*init),
            (DeclKind::Other, Some(Some(elem))) if !rebound => Bound::Head(*elem, by_name),
            (DeclKind::Other, Some(_)) if by_name => Bound::Fn,
            _ => Bound::Unknown,
        }
    }

    fn closure(&self, f: String) -> Bound {
        let shift = self.shifts.get(&f).copied().unwrap_or(0);
        Bound::Closure(f, shift)
    }

    pub(super) fn scopes(&self, ast: &Ast) -> &Scopes {
        self.scopes.get_or_init(|| slot_bind::resolve(ast))
    }

    /// Every `let` / `const` / `var` by its initializer: whether the
    /// program may rebind it, and its annotation.
    fn lets(&self, ast: &Ast) -> &HashMap<ExprId, (bool, Option<String>)> {
        self.lets.get_or_init(|| {
            let mut out = HashMap::new();
            let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
            while let Some(s) = stack.pop() {
                if let Stmt::LetDecl {
                    mutable,
                    type_ann,
                    init,
                    ..
                } = s
                {
                    out.insert(*init, (*mutable, type_ann.clone()));
                }
                push_child_stmts(s, &mut stack);
            }
            out
        })
    }

    /// The identifiers the program assigns to or updates.
    fn assigned(&self, ast: &Ast) -> &[(ExprId, String)] {
        self.assigned.get_or_init(|| {
            let targets = ast.exprs.iter().filter_map(|e| match e {
                Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => Some(*target),
                _ => None,
            });
            let named = targets.filter_map(|t| match ast.get_expr(t) {
                Expr::Ident(n) => Some((t, n.clone())),
                _ => None,
            });
            named.collect()
        })
    }
}

/// A function type annotation's signature; any other annotation names
/// none.
fn face(ann: &str) -> Sig {
    match fn_type_canon(ann) {
        Some(canon) => Sig::Face(canon),
        None => Sig::Unknown,
    }
}

/// The parameter spellings of a function type annotation.
fn face_params(face: &str) -> Option<Vec<Option<String>>> {
    let canon = fn_type_canon(face)?;
    let (params, _) = split_fn_type(&canon)?;
    Some(params.iter().map(|p| Some(p.to_string())).collect())
}
