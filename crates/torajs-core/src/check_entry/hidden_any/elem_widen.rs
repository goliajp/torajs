//! Array bindings a later store hands elements of another kind.
//!
//! An unannotated `let` / `var` initialized with an array literal
//! takes the literal's element type: `var x = [0, 1, 2, 3]` is a
//! `number[]`. A later `x = [undefined, 1, null, 3]` is legal JS
//! (§13.15.2 stores the new array as is), and tsc, which reads a JS
//! file without strict null checks, keeps `x: number[]` because
//! `null` and `undefined` belong to every type there. The typed
//! `number[]` lane has no word for `null`, so storing that array into
//! it would have to convert each element, which the language never
//! does. Such a binding is annotated with the element type every one
//! of its array literals fits instead: the declared element widened to
//! admit `null` / `undefined` (`__nullish(T)[]`, the lane a written
//! `(T | null | undefined)[]` takes) when the extra elements are only
//! those, else `any[]` (the element type the checker gives the
//! heterogeneous literal itself). Only the checker keeps the declared
//! element type on reads when only nullish values join: the SSA lane
//! of `__nullish(T)[]`, like that of `any[]`, holds any values. An
//! element store, `push` or the like handing the array a value of
//! another kind widens it the same way ([`elem_stores`]).
//!
//! A store widens only the declaration it reaches, resolved block by
//! block and through each lifted closure's construction sites
//! ([`scope`]): a same-named binding elsewhere keeps its typed lane,
//! and with it the aliasing a typed binding it flows into relies on.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::ast::named_prop_census::shadow_names::ShadowedNames;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check_entry::{Refused, Round, check_round, collect_types_and_errors};

mod elem_stores;
pub(super) use elem_stores::Laid;
mod flow;
mod scope;
use crate::check::{Nullish, Type};

/// Which arrays element stores widen when they hand them a value of
/// another kind ([`elem_stores`]), and the arrays they did widen.
pub(in crate::check_entry) struct Stores {
    on: bool,
    /// Declarations whose array keeps its typed lane.
    kept: HashSet<ExprId>,
    /// Each array a store widened, by the declarations holding it.
    widened: RefCell<Vec<HashSet<ExprId>>>,
}

impl Stores {
    /// Every array an element store asks to widen widens.
    pub(in crate::check_entry) fn on() -> Self {
        Stores::keeping(HashSet::new())
    }

    /// No element store widens an array.
    pub(in crate::check_entry) fn off() -> Self {
        Stores {
            on: false,
            ..Stores::on()
        }
    }

    /// Every array but the one the declarations `kept` hold widens.
    pub(in crate::check_entry) fn keeping(kept: HashSet<ExprId>) -> Self {
        Stores {
            on: true,
            kept,
            widened: RefCell::new(Vec::new()),
        }
    }

    /// Each array an element store widened, by the declarations
    /// holding it.
    pub(in crate::check_entry) fn widened(&self) -> Vec<HashSet<ExprId>> {
        self.widened.borrow().clone()
    }

    /// Whether the array the declarations `held` hold may widen.
    fn allows(&self, held: &HashSet<ExprId>) -> bool {
        self.on && held.is_disjoint(&self.kept)
    }

    /// Note that the array the declarations `held` hold widened.
    fn widen(&self, held: &HashSet<ExprId>) {
        let mut widened = self.widened.borrow_mut();
        if !widened.contains(held) {
            widened.push(held.clone());
        }
    }
}

/// How far a binding's element type has to widen.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Widen {
    /// Admit `null` / `undefined` beside the declared element.
    Nullish,
    /// Admit a value of any kind.
    Any,
}

/// Add to `asked` the initializer of every binding that a store hands
/// an array literal whose elements do not all fit its element type,
/// with the annotation it takes; true when one was new or widened
/// further. `types` are the types of the round, and `laid` its width
/// table and program when the round checked (an element store's
/// widening that changes nothing then asks for no round, [`elem_stores`]).
pub(super) fn extend(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    asked: &mut HashMap<ExprId, String>,
    stores: &Stores,
    laid: Option<Laid<'_>>,
) -> bool {
    let mut grew = false;
    for (init, stored) in scope::stores(ast) {
        let Some(elem) = literal_elem(ast, types, init) else {
            continue;
        };
        // a binding also handed a value that is no array is another
        // kind of binding altogether, which the any widening answers
        let not_array = |v: &ExprId| !matches!(types.get(v), Some(Type::Array(_)));
        let lits: Vec<&[ExprId]> = (stored.iter())
            .filter_map(|s| match s {
                scope::Stored::Literal(l) => Some(*l),
                scope::Stored::Other(_) => None,
            })
            .collect();
        if stored
            .iter()
            .any(|s| matches!(s, scope::Stored::Other(v) if not_array(v)))
        {
            continue;
        }
        let Some(w) = (lits.iter())
            .filter_map(|l| widen(ast, types, &elem, l))
            .max()
        else {
            continue;
        };
        let w = if is_scalar(&elem) { w } else { Widen::Any };
        let ann = match w {
            Widen::Nullish => crate::check_type_to_ann::type_to_value_ann(&Type::Array(Box::new(
                Type::Nullable(Box::new(elem), nullish_members(ast, types, &lits)),
            ))),
            Widen::Any => kw::any_array(),
        };
        grew |= flow::ask(asked, init, ann);
    }
    grew |= elem_stores::extend(ast, types, asked, stores, laid);
    grew | flow::follow(ast, asked)
}

/// [`extend`], with the widenings that make a store of a refused check
/// legal ([`flow::refused`]); `types` are the refused round's.
fn extend_refused(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    asked: &mut HashMap<ExprId, String>,
    stores: &Stores,
) -> bool {
    let literals = extend(ast, types, asked, stores, None);
    let refused = flow::refused(ast, types, asked);
    literals | refused | flow::follow(ast, asked)
}

/// The first round of `ast`, or, when the check refuses a store a
/// widening answers, of `ast` with the array bindings that asks for
/// widened (`seed`).
pub(super) fn first_round(
    ast: &Ast,
    seed: &mut HashMap<ExprId, String>,
    stores: &Stores,
) -> Result<Round, Refused> {
    let e = match check_round(ast, &HashSet::new(), &ShadowedNames::default(), false) {
        Ok(first) => return Ok(first),
        Err(e) => e,
    };
    let (types, _) = collect_types_and_errors(ast);
    if !extend_refused(ast, &types, seed, stores) {
        return Err(e);
    }
    let mut r = ast.clone();
    retype(&mut r.stmts, seed);
    check_widened(ast, &mut r, &HashSet::new(), seed, stores).map_err(|_| e)
}

/// The round of `r`, its array bindings widened (`asked`, applied to
/// `r`) as long as a refused check asks for a widening it lacks. A
/// program still refused is refused for what the first check of `r`
/// found: a later error is one of a program its author did not write.
pub(super) fn check_widened(
    ast: &Ast,
    r: &mut Ast,
    args: &HashSet<ExprId>,
    asked: &mut HashMap<ExprId, String>,
    stores: &Stores,
) -> Result<Round, Refused> {
    let check = |r: &Ast| check_round(r, args, &ShadowedNames::default(), false);
    let first = match check(r) {
        Ok(round) => return Ok(round),
        Err(e) => e,
    };
    loop {
        let (types, _) = collect_types_and_errors(r);
        if !extend_refused(ast, &types, asked, stores) {
            return Err(first);
        }
        retype(&mut r.stmts, asked);
        if let Ok(round) = check(r) {
            return Ok(round);
        }
    }
}

/// Annotate every `let` whose initializer `asked` holds with the
/// annotation it gives.
pub(super) fn retype(stmts: &mut [Stmt], asked: &HashMap<ExprId, String>) {
    let mut stack: Vec<&mut Stmt> = stmts.iter_mut().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl { init, type_ann, .. } = s
            && let Some(ann) = asked.get(init)
        {
            *type_ann = Some(ann.clone());
        }
        crate::ast_closure_param_tag_retag::push_child_stmts_mut(s, &mut stack);
    }
}

/// The element type of a non-empty array literal initializer whose
/// elements the checker unified to one type, without the `null` /
/// `undefined` a widened annotation admits.
fn literal_elem(ast: &Ast, types: &HashMap<ExprId, Type>, init: ExprId) -> Option<Type> {
    match (ast.get_expr(init), types.get(&init)) {
        (Expr::Array(elems), Some(Type::Array(el))) if !elems.is_empty() => match &**el {
            Type::Any => None,
            // the annotation this module gave it on an earlier round
            Type::Nullable(inner, _) => Some((**inner).clone()),
            el => Some(el.clone()),
        },
        _ => None,
    }
}

fn is_scalar(t: &Type) -> bool {
    matches!(t, Type::Number | Type::String | Type::Boolean)
}

/// The nullish members the literals hold: a hole reads as `undefined`.
fn nullish_members(ast: &Ast, types: &HashMap<ExprId, Type>, lits: &[&[ExprId]]) -> Nullish {
    (lits.iter().flat_map(|l| l.iter()))
        .filter_map(|e| match (ast.get_expr(*e), types.get(e)) {
            (Expr::Elision, _) => Some(Nullish::Undefined),
            (_, Some(Type::Nullable(_, n))) => Some(*n),
            (_, Some(t)) => Nullish::of_type(t),
            _ => None,
        })
        .reduce(Nullish::join)
        .unwrap_or(Nullish::Both)
}

/// How far the literal `elems` widens the element type `elem`: `None`
/// when every element fits it. A `number` lane spells `undefined` (the
/// F64 sentinel the width pass picks the double lane for, though not
/// a hole, which the integer lane refuses), and a string or boolean
/// lane spells a hole; neither has a word for the rest of the nullish
/// values.
fn widen(ast: &Ast, types: &HashMap<ExprId, Type>, elem: &Type, elems: &[ExprId]) -> Option<Widen> {
    let mut out = None;
    for e in elems {
        let w = match (ast.get_expr(*e), types.get(e)) {
            (Expr::Elision, _) if *elem == Type::Number => Some(Widen::Nullish),
            (Expr::Elision, _) => None,
            (_, Some(Type::Undefined)) if *elem == Type::Number => None,
            (_, Some(Type::Null | Type::Undefined)) => Some(Widen::Nullish),
            (_, Some(Type::Nullable(inner, _))) if **inner == *elem => Some(Widen::Nullish),
            (_, Some(t)) if t.clone().lane() == *elem => None,
            _ => Some(Widen::Any),
        };
        out = out.max(w);
    }
    out
}
