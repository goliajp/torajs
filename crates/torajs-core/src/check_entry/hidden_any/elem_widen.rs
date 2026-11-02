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
//! heterogeneous literal itself). The binding stays an array, and its
//! reads keep the declared element type when only nullish values join.
//!
//! Names resolve by name over the whole program, as the object field
//! census beside this does: a same-named binding elsewhere can widen
//! too, which costs the typed lane, never an answer.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId, Stmt};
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
    let mut stored: HashMap<&str, Vec<&[ExprId]>> = HashMap::new();
    for e in &ast.exprs {
        let Expr::Assign { target, value } = e else {
            continue;
        };
        if let (Expr::Ident(n), Expr::Array(elems)) = (ast.get_expr(*target), ast.get_expr(*value))
            && !elems.is_empty()
        {
            stored.entry(n.as_str()).or_default().push(elems);
        }
    }
    if stored.is_empty() {
        return false;
    }
    let mut grew = false;
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        let Stmt::LetDecl {
            mutable: true,
            name,
            type_ann: None,
            init,
            ..
        } = s
        else {
            return;
        };
        let Some(lits) = stored.get(name.as_str()) else {
            return;
        };
        let Some(elem) = literal_elem(ast, types, *init) else {
            return;
        };
        let Some(w) = (lits.iter())
            .filter_map(|l| widen(ast, types, &elem, l))
            .max()
        else {
            return;
        };
        let w = if is_scalar(&elem) { w } else { Widen::Any };
        let ann = match w {
            Widen::Nullish => crate::check_type_to_ann::type_to_value_ann(&Type::Array(Box::new(
                Type::Nullable(Box::new(elem)),
            ))),
            Widen::Any => "any[]".to_string(),
        };
        let wider = match asked.get(init) {
            None => true,
            Some(old) => w == Widen::Any && old != "any[]",
        };
        if wider && (init.0 as usize) < ast.exprs.len() {
            asked.insert(*init, ann);
            grew = true;
        }
    });
    grew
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
