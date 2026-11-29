//! The signature of an element or field read: `fs[0](cb)`,
//! `const op = fs[0]`, `const { op } = o`, and the head of a
//! `for … of`, which is an immutable binding of each element of the
//! loop's source in turn. What is read is what the program writes for
//! the source: its annotation, an array literal whose closures all
//! write the same parameter types, or what the iterator of the class
//! it is an instance of yields.
//!
//! Unseeded, the arrow handed to such a call takes `any` while the
//! callee, typed as the element, passes it numbers and reads a number
//! back, so the call answers a wrong value.

use std::collections::HashMap;

use super::{Bound, CallSite, CalleeSigs, MAX_DEPTH, Sig, face};
use crate::ast::infer_closure_lets::{array_elem_ann, field_ann_of, lifted_closure_name};
use crate::ast::infer_closure_params::{class_method_ret, class_type, resolve_receiver_ann};
use crate::ast::type_ann::array::generic_args;
use crate::ast::type_ann::nullish::strip_nullish;
use crate::ast::type_ann::scan::split_top_pipe;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::ast_closure_param_tag::decl_table::{DeclId, Site};
use crate::ast_closure_param_tag::push_child_stmts;

/// What an expression holds, as far as the signature of it or of its
/// elements goes.
enum Val {
    /// a written type
    Ann(String),
    /// a function declaration, with its count of leading synthetic
    /// params
    Decl(String, usize),
    /// an array literal, as written
    Array(ExprId),
    Unknown,
}

/// A `for … of` head: is it `for await`, and the type it writes.
pub(super) struct Head {
    is_await: bool,
    ann: Option<String>,
}

/// The key a class's `[Symbol.iterator]` method is lifted under.
const ITERATOR: &str = "__sym_Symbol_iterator__";

impl CalleeSigs {
    /// The signature a call through the element read `e` is typed
    /// against.
    pub(super) fn element(&self, ast: &Ast, e: ExprId, at: CallSite<'_, '_>, depth: u32) -> Sig {
        let v = self.val(ast, e, at, depth);
        self.sig(v)
    }

    /// The signature a call through the `for … of` head whose read of
    /// each element is `elem` is typed against.
    pub(super) fn head(&self, ast: &Ast, elem: ExprId, at: CallSite<'_, '_>, depth: u32) -> Sig {
        let v = self.head_val(ast, elem, at, depth);
        self.sig(v)
    }

    /// Is `init` the read of each element of a `for … of`?
    pub(super) fn is_head(&self, ast: &Ast, init: ExprId) -> bool {
        matches!(ast.get_expr(init), Expr::Index { .. }) && self.heads(ast).contains_key(&init)
    }

    fn sig(&self, v: Val) -> Sig {
        match v {
            Val::Ann(a) => face(&a),
            Val::Decl(f, shift) => Sig::Decl(f, shift),
            Val::Array(_) | Val::Unknown => Sig::Unknown,
        }
    }

    fn val(&self, ast: &Ast, e: ExprId, at: CallSite<'_, '_>, depth: u32) -> Val {
        if depth > MAX_DEPTH {
            return Val::Unknown;
        }
        if let Some(f) = lifted_closure_name(ast, e) {
            return self.decl(f);
        }
        let anns = at.scopes.at(ast, at.call);
        if let Some(a) = resolve_receiver_ann(ast, e, anns, None) {
            return Val::Ann(a);
        }
        match ast.get_expr(e) {
            Expr::Ident(n) => match self.bound(ast, e, n, at.sole) {
                Bound::Fn => self.decl(n.clone()),
                Bound::Closure(f, shift) => Val::Decl(f, shift),
                Bound::Let(init) => match self.lets(ast).get(&init) {
                    Some((false, Some(a))) => Val::Ann(a.clone()),
                    Some((false, None)) => self.val(ast, init, at, depth + 1),
                    _ => Val::Unknown,
                },
                Bound::Head(elem, _) => self.head_val(ast, elem, at, depth + 1),
                Bound::Unknown => Val::Unknown,
            },
            Expr::Array(_) => Val::Array(e),
            Expr::Index { obj, index } => {
                let src = self.val(ast, *obj, at, depth + 1);
                self.elem(ast, src, Some(*index), at, depth)
            }
            // an await gives the operand's settled value, never a field
            // named `value`
            Expr::Member { .. } if ast.await_value_reads.contains(&e) => Val::Unknown,
            Expr::Member { obj, name } => match self.val(ast, *obj, at, depth + 1) {
                Val::Ann(a) => {
                    field_ann_of(ast, strip_nullish(a.trim()), name).map_or(Val::Unknown, Val::Ann)
                }
                _ => Val::Unknown,
            },
            _ => Val::Unknown,
        }
    }

    fn head_val(&self, ast: &Ast, elem: ExprId, at: CallSite<'_, '_>, depth: u32) -> Val {
        if depth > MAX_DEPTH {
            return Val::Unknown;
        }
        let Some(head) = self.heads(ast).get(&elem) else {
            return Val::Unknown;
        };
        if let Some(a) = &head.ann {
            return Val::Ann(a.clone());
        }
        let Expr::Index { obj, .. } = ast.get_expr(elem) else {
            return Val::Unknown;
        };
        let v = match self.val(ast, *obj, at, depth + 1) {
            Val::Ann(a) if class_type(ast, strip_nullish(a.trim())).is_some() => {
                iterated(ast, strip_nullish(a.trim())).map_or(Val::Unknown, Val::Ann)
            }
            src => self.elem(ast, src, None, at, depth),
        };
        // `for await` settles each element that is a promise
        match v {
            Val::Ann(t) if head.is_await => match generic_arg(t.trim(), "Promise") {
                Some(inner) => Val::Ann(inner.to_string()),
                None => Val::Ann(t),
            },
            v => v,
        }
    }

    /// An element of `src`: the one at `index` when that is a number
    /// written into the program, any one otherwise.
    fn elem(
        &self,
        ast: &Ast,
        src: Val,
        index: Option<ExprId>,
        at: CallSite<'_, '_>,
        depth: u32,
    ) -> Val {
        let arr = match src {
            Val::Ann(a) => {
                let a = strip_nullish(a.trim());
                if split_top_pipe(a).len() != 1 {
                    return Val::Unknown;
                }
                return array_elem_ann(a).map_or(Val::Unknown, |t| Val::Ann(t.to_string()));
            }
            Val::Array(arr) => arr,
            Val::Decl(..) | Val::Unknown => return Val::Unknown,
        };
        let Expr::Array(els) = ast.get_expr(arr) else {
            return Val::Unknown;
        };
        let spread = |e: &ExprId| matches!(ast.get_expr(*e), Expr::Spread { .. });
        if els.iter().any(spread) {
            return Val::Unknown;
        }
        let at_index = index.and_then(|i| match ast.get_expr(i) {
            Expr::Number(k) if k.fract() == 0.0 && *k >= 0.0 => Some(*k as usize),
            _ => None,
        });
        if let Some(k) = at_index {
            return match els.get(k) {
                Some(e) => self.val(ast, *e, at, depth + 1),
                None => Val::Unknown,
            };
        }
        let mut vals = els.iter().map(|e| self.val(ast, *e, at, depth + 1));
        let Some(first) = vals.next() else {
            return Val::Unknown;
        };
        if els.len() == 1 && !matches!(first, Val::Decl(..)) {
            return first;
        }
        // closures that each write the same parameter types are one
        // signature, whichever of them the element is
        let Val::Decl(f, shift) = first else {
            return Val::Unknown;
        };
        let Some(params) = self.written_params(&f, shift) else {
            return Val::Unknown;
        };
        let same = vals.all(|v| match v {
            Val::Decl(g, s) => self.written_params(&g, s) == Some(params),
            _ => false,
        });
        if same {
            Val::Decl(f, shift)
        } else {
            Val::Unknown
        }
    }

    /// The user parameter types of the function declaration `f` when
    /// it writes every one and declares no type parameter.
    fn written_params(&self, f: &str, shift: usize) -> Option<&[Option<String>]> {
        if self.type_params.contains_key(f) {
            return None;
        }
        let params = self.params.get(f)?.get(shift..)?;
        params.iter().all(Option::is_some).then_some(params)
    }

    fn decl(&self, f: String) -> Val {
        let shift = self.shifts.get(&f).copied().unwrap_or(0);
        Val::Decl(f, shift)
    }

    /// The loop-head bindings of `for … of` / `for … in`, with the
    /// read of each element of a `for … of`.
    pub(super) fn for_heads(&self, ast: &Ast) -> &HashMap<DeclId, Option<ExprId>> {
        self.for_heads.get_or_init(|| {
            let scopes = self.scopes(ast);
            let mut out = HashMap::new();
            let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
            while let Some(s) = stack.pop() {
                let site = match s {
                    Stmt::ForOf {
                        elem_expr,
                        forin_obj,
                        ..
                    } => Some((
                        Site::Bind(*elem_expr, 3),
                        forin_obj.is_none().then_some(*elem_expr),
                    )),
                    Stmt::ForOfSplitIter { sep, .. } => Some((Site::Bind(*sep, 2), None)),
                    _ => None,
                };
                if let Some((site, elem)) = site
                    && let Some(d) = scopes.at(&site)
                {
                    out.insert(d, elem);
                }
                push_child_stmts(s, &mut stack);
            }
            out
        })
    }

    /// Every `for … of` head (not `for … in`), by its read of each
    /// element.
    pub(super) fn heads(&self, ast: &Ast) -> &HashMap<ExprId, Head> {
        self.heads.get_or_init(|| {
            let mut out = HashMap::new();
            let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
            while let Some(s) = stack.pop() {
                if let Stmt::ForOf {
                    var_type_ann,
                    elem_expr,
                    forin_obj: None,
                    is_await,
                    ..
                } = s
                {
                    let head = Head {
                        is_await: *is_await,
                        ann: var_type_ann.clone(),
                    };
                    out.insert(*elem_expr, head);
                }
                push_child_stmts(s, &mut stack);
            }
            out
        })
    }
}

/// What a `for … of` over an instance of the class `ann` yields, as
/// the class's iterator writes it: `[Symbol.iterator]()` returns an
/// instance of a class whose `next()` returns `{ value: T, … }`.
fn iterated(ast: &Ast, ann: &str) -> Option<String> {
    let iter = class_method_ret(ast, ann, ITERATOR)?;
    let step = class_method_ret(ast, strip_nullish(iter.trim()), "next")?;
    field_ann_of(ast, strip_nullish(step.trim()), "value")
}

/// The argument of `head<T>`, when `ann` is one such type and not a
/// union of them.
fn generic_arg<'a>(ann: &'a str, head: &str) -> Option<&'a str> {
    if split_top_pipe(ann).len() != 1 {
        return None;
    }
    generic_args(ann, head).map(str::trim)
}
