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
//! admit `null` / `undefined` (`__nullable(T)[]`, the lane a written
//! `(T | null | undefined)[]` takes) when the extra elements are only
//! those, else `any[]` (the element type the checker gives the
//! heterogeneous literal itself). Only the checker keeps the declared
//! element type on reads when only nullish values join: the SSA lane
//! of `__nullable(T)[]`, like that of `any[]`, holds any values.
//!
//! A store widens only the declaration it reaches, resolved block by
//! block and through each lifted closure's construction sites
//! ([`scope`]): a same-named binding elsewhere keeps its typed lane,
//! and with it the aliasing a typed binding it flows into relies on.

use std::collections::{HashMap, HashSet};

use crate::ast::named_prop_census::shadow_names::ShadowedNames;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check_entry::{Round, check_round, collect_types_and_errors};

mod flow;
mod scope;
use crate::check::Type;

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
/// further. `types` are the types of the round.
pub(super) fn extend(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    asked: &mut HashMap<ExprId, String>,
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
                Type::Nullable(Box::new(elem)),
            ))),
            Widen::Any => "any[]".to_string(),
        };
        grew |= flow::ask(asked, init, ann);
    }
    grew | flow::follow(ast, asked)
}

/// [`extend`], with the widenings that make a store of a refused check
/// legal ([`flow::refused`]); `types` are the refused round's.
fn extend_refused(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    asked: &mut HashMap<ExprId, String>,
) -> bool {
    let stores = extend(ast, types, asked);
    let refused = flow::refused(ast, types, asked);
    stores | refused | flow::follow(ast, asked)
}

/// The first round of `ast`, or, when the check refuses a store a
/// widening answers, of `ast` with the array bindings that asks for
/// widened (`seed`).
pub(super) fn first_round(ast: &Ast, seed: &mut HashMap<ExprId, String>) -> Result<Round, String> {
    let e = match check_round(ast, &HashSet::new(), &ShadowedNames::default(), false) {
        Ok(first) => return Ok(first),
        Err(e) => e,
    };
    let (types, _) = collect_types_and_errors(ast);
    if !extend_refused(ast, &types, seed) {
        return Err(e);
    }
    let mut r = ast.clone();
    retype(&mut r.stmts, seed);
    check_widened(ast, &mut r, &HashSet::new(), seed).map_err(|_| e)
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
) -> Result<Round, String> {
    let check = |r: &Ast| check_round(r, args, &ShadowedNames::default(), false);
    let first = match check(r) {
        Ok(round) => return Ok(round),
        Err(e) => e,
    };
    loop {
        let (types, _) = collect_types_and_errors(r);
        if !extend_refused(ast, &types, asked) {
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
            Type::Nullable(inner) => Some((**inner).clone()),
            el => Some(el.clone()),
        },
        _ => None,
    }
}

fn is_scalar(t: &Type) -> bool {
    matches!(t, Type::Number | Type::String | Type::Boolean)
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
            (_, Some(Type::Nullable(inner))) if **inner == *elem => Some(Widen::Nullish),
            (_, Some(t)) if t.clone().lane() == *elem => None,
            _ => Some(Widen::Any),
        };
        out = out.max(w);
    }
    out
}
