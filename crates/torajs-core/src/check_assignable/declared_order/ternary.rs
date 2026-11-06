//! A conditional expression in a declared position.
//!
//! `const r: Shape | undefined = c ? undefined : new Sq()` is legal:
//! the conditional's type is the union of its branch types, and each
//! fits the declared one. The branch join alone (`unify_ternary`) has
//! no declared type to aim at, so an `undefined` arm against an object,
//! or two classes with no common ancestor, join to `any` — and a box is
//! not the pointer an object-typed slot reads. Under a pointer type
//! that spells undefined with a cell (a class, an interface or another
//! object type, an array, a `Map`, a `Date`, ..., nullable or not) whose
//! every branch fits, the conditional takes the declared type instead:
//! the lowering stores each arm's pointer as it is (an `undefined` arm
//! as the slot's undefined cell), and every class instance let in is
//! noted like one assigned there directly.
//!
//! A function against `undefined` already joins to the function or
//! undefined (`unify_ternary`), declared position or not. A function
//! slot (`F | undefined`) keeps that join only when the function arm's
//! face is `F` itself: `return b ? f : undefined` from a function
//! declared to return `F | undefined` hands back the function, whose
//! calls keep their typed lane. An arm of another face (an `any`
//! parameter or return, an arm the callback admit widens) turns the
//! join back into `any`, where every call through the slot takes the
//! boxed entry.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, DiagPush, Type};

/// `to` when `value` is a conditional whose branches joined to `any`,
/// to a function or undefined, or to another pointer or null, and each
/// fits the pointer type `to`; `any` for a function-or-undefined join under a function
/// slot of another face; otherwise `value_ty`.
pub(super) fn declared_join(
    checker: &mut Checker,
    ast: &Ast,
    to: &Type,
    value: ExprId,
    value_ty: Type,
    arm: super::NullishArm,
) -> Type {
    let fn_join = matches!(&value_ty, Type::Nullable(f, _) if matches!(**f, Type::Function(..)));
    // a `null` arm joins to the other arm's nullable, whose own type
    // can still differ from the declared one (`c ? new Map<K, V>() :
    // null` is `Map<any, any> | null` until the declared type is aimed
    // at); a class keeps the assignability rule it has always had
    let null_join = matches!(&value_ty, Type::Nullable(i, _)
        if !matches!(**i, Type::Function(..) | Type::ClassRef(_) | Type::Struct(_)));
    if value_ty != Type::Any && !fn_join && !null_join {
        return value_ty;
    }
    let Expr::Ternary {
        then_branch,
        else_branch,
        ..
    } = ast.get_expr(value)
    else {
        return value_ty;
    };
    let (then_branch, else_branch) = (*then_branch, *else_branch);
    // a generator's iterator against its twin's: the two are siblings,
    // so the join stays `any`; an iterator-class slot is asked to be
    // `any` (`check_assign_target::twin_field`), any other slot holds
    // the `any` only when each operand fits it as the ordinary rule
    // takes that operand alone
    if crate::check_assign_target::twin_field::twin_join(&checker.expr_types, ast, value) {
        twin_operands_fit(checker, ast, to, value);
        return value_ty;
    }
    let (nullish, inner) = match to {
        Type::Nullable(t, n) => (Some(*n), &**t),
        t => (None, t),
    };
    let nullable = nullish.is_some();
    let fn_slot = matches!(inner, Type::Function(..));
    if !crate::ssa_lower_nullable_guard::spells_undef_with_generic_cell(inner) {
        return value_ty;
    }
    // past an object or function slot, only a pointer against a nullish
    // arm: two arrays (or two of another family) may be laid out apart,
    // and the slot reads one layout
    let nullish_arm = |b: ExprId| {
        matches!(
            checker.expr_types.get(&b),
            Some(Type::Undefined | Type::Null)
        )
    };
    if !matches!(
        inner,
        Type::Struct(_) | Type::ClassRef(_) | Type::Function(..)
    ) && nullish_arm(then_branch) == nullish_arm(else_branch)
    {
        return value_ty;
    }
    for b in [then_branch, else_branch] {
        let Some(bt) = checker.expr_types.get(&b).cloned() else {
            return value_ty;
        };
        let bt = super::in_order(checker, ast, to, b, bt, arm);
        let fits = match (&bt, inner) {
            // a nullish arm fits only the member the slot spells: a
            // `null` arm under `Map | undefined` is refused as a direct
            // `null` initializer there is
            (Type::Undefined, _) if nullish.is_some_and(|n| n.has_undefined()) => true,
            (Type::Null, _) if nullish.is_some_and(|n| n.has_null()) => true,
            (Type::Any | Type::Never, _) => false,
            // a function slot is called by its own face: a function of
            // another face (an `any` parameter or return, an arm the
            // callback admit widens) stays on the boxed join, where
            // every call through the slot takes the boxed entry
            (_, Type::Function(..)) => bt == *inner,
            // a class slot reads its own offsets: only an instance of
            // the class or of one below it is laid out that way, as a
            // direct initializer is held to
            (Type::ClassRef(c), Type::ClassRef(want)) => {
                if c != want && !checker.is_descendant_of(ast, c, want) {
                    checker.errors.push_err(format!(
                        "type mismatch on conditional branch: declared {to:?}, branch has {bt:?}"
                    ));
                    return value_ty;
                }
                true
            }
            _ => crate::check_assignable::is_assignable_to_resolved(
                to,
                &bt,
                &checker.class_structs,
                &checker.aliases,
                &checker.generic_alias_decls,
            ),
        };
        if !fits {
            // a nullish arm the slot does not spell is refused as a
            // direct initializer there is (TS2322): joined to `any`,
            // it would fit every slot and reach it as the wrong word
            if arm == super::NullishArm::Refuse && matches!(bt, Type::Undefined | Type::Null) {
                checker.errors.push_err(format!(
                    "type mismatch on conditional branch: declared {to:?}, branch has {bt:?}"
                ));
                return value_ty;
            }
            if fn_join && fn_slot && nullable {
                checker.expr_types.insert(value, Type::Any);
                return Type::Any;
            }
            return value_ty;
        }
    }
    // the slot is laid out as the live arm: an array literal there
    // takes the declared element type as it would written directly
    if matches!(inner, Type::Array(_)) {
        for b in [then_branch, else_branch] {
            lay_out_array_arm(checker, ast, b, inner);
        }
    }
    checker.expr_types.insert(value, to.clone());
    to.clone()
}

/// An array literal arm takes the declared array type `ann`; so does a
/// nested conditional all of whose leaves are array literals (its two
/// arrays joined on their own, with no declared type to aim at). A
/// nested conditional with any other leaf keeps its join: relaying out
/// only its literal leaves would leave it choosing between two layouts.
fn lay_out_array_arm(checker: &mut Checker, ast: &Ast, b: ExprId, ann: &Type) {
    if let Expr::Ternary {
        then_branch,
        else_branch,
        ..
    } = ast.get_expr(b)
    {
        if !array_literal_leaves(ast, b) {
            return;
        }
        let (t, e) = (*then_branch, *else_branch);
        lay_out_array_arm(checker, ast, t, ann);
        lay_out_array_arm(checker, ast, e, ann);
        checker.expr_types.insert(b, ann.clone());
        return;
    }
    crate::check_stmt_let_decl::apply_contextual_array_ann(checker, ast, b, ann);
}

fn array_literal_leaves(ast: &Ast, e: ExprId) -> bool {
    match ast.get_expr(e) {
        Expr::Array(_) => true,
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => array_literal_leaves(ast, *then_branch) && array_literal_leaves(ast, *else_branch),
        _ => false,
    }
}

/// Refuse a conditional choosing between a generator's iterator and its
/// twin's whose result operand the declared slot `to` would not take on its
/// own: a class the program wrote keeps its type, so an `any` argument
/// to one of the calls does not let in what the same call with a
/// typed argument is refused for. An iterator-class slot is asked to
/// be retyped instead (`check_assign_target::twin_field`).
fn twin_operands_fit(checker: &mut Checker, ast: &Ast, to: &Type, value: ExprId) {
    let inner = match to {
        Type::Nullable(t, _) => &**t,
        t => t,
    };
    if let Type::ClassRef(c) = inner
        && ast.generator_factory_classes.values().any(|g| g == c)
    {
        return;
    }
    let mut operands = Vec::new();
    crate::check_assign_target::twin_field::result_operands(ast, value, &mut operands);
    for b in operands {
        let Some(bt) = checker.expr_types.get(&b).cloned() else {
            continue;
        };
        if matches!(bt, Type::Any) {
            continue;
        }
        if !crate::check_assignable::is_assignable_to_resolved(
            to,
            &bt,
            &checker.class_structs,
            &checker.aliases,
            &checker.generic_alias_decls,
        ) {
            checker.errors.push_err(format!(
                "type mismatch on conditional branch: declared {to:?}, branch has {bt:?}"
            ));
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    fn check_src(src: &str) -> Result<(), String> {
        let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
        let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
        crate::ast::desugar_classes(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        crate::check::check(&ast).map(|_| ())
    }

    fn with_far(decl: &str) -> String {
        format!("const far = process.argv.length > 99;\n{decl}\n")
    }

    #[test]
    fn a_nullish_arm_fits_only_the_member_the_slot_spells() {
        // TS2322: `null` is not assignable to `Map<..> | undefined`
        for decl in [
            "const m: Map<string, number> | undefined = far ? new Map<string, number>() : null;",
            "const m: Map<string, number> | undefined = far ? null : new Map<string, number>();",
            "const r: RegExp | undefined = far ? /a/ : null;",
            "const a: number[] | undefined = far ? [1] : null;",
            "const b: bigint | undefined = far ? 1n : null;",
            // TS2322: `undefined` is not assignable to `T | null`
            "const m: Map<string, number> | null = far ? new Map<string, number>() : undefined;",
            "const m: Map<string, number> | null = far ? undefined : new Map<string, number>();",
            "class K { v = 1; }\nconst k: K | null = far ? new K() : undefined;",
            "class K { v = 1; }\nconst k: K | null = far ? undefined : new K();",
            "function g(): void {}\nconst f: (() => void) | null = far ? g : undefined;",
            "function g(): void {}\nconst f: (() => void) | undefined = far ? g : null;",
            "const a: number[] | null = far ? undefined : [1];",
            // TS2322: `undefined` is not assignable to `T`, in every
            // store position
            "const m = new Map<string, number>();\nconst x: Map<string, number> = far ? m : undefined;",
            "const m = new Map<string, number>();\nfunction r(): Map<string, number> { return far ? m : undefined; }",
            "const m = new Map<string, number>();\nfunction t(a: Map<string, number>): void {}\nt(far ? m : undefined);",
            "const m = new Map<string, number>();\nclass H { f: Map<string, number> | null = null; }\nnew H().f = far ? m : undefined;",
        ] {
            let src = with_far(decl);
            assert!(check_src(&src).is_err(), "{src} must be refused");
        }
    }

    #[test]
    fn an_assertion_or_a_bound_type_variable_keeps_the_join() {
        // an `as` assertion is checked by comparability, and a type
        // variable an earlier argument bound widens to the union
        for decl in [
            "const m = new Map<string, number>();\nconst x = (far ? m : undefined) as Map<string, number>;",
            "const m = new Map<string, number>();\nconst x = (far ? m : undefined) as Map<string, number> | null;",
            "const m = new Map<string, number>();\nfunction pick<T>(a: T, b: T): T { return b; }\npick(m, far ? m : undefined);",
        ] {
            let src = with_far(decl);
            assert!(check_src(&src).is_ok(), "{src}: {:?}", check_src(&src));
        }
    }

    #[test]
    fn a_nullish_arm_the_slot_spells_is_taken() {
        for decl in [
            "const m: Map<string, number> | undefined = far ? new Map<string, number>() : undefined;",
            "const m: Map<string, number> | null = far ? new Map<string, number>() : null;",
            "const m: Map<string, number> | null | undefined = far ? new Map<string, number>() : null;",
            "const m: Map<string, number> | null | undefined = far ? undefined : new Map<string, number>();",
            "const b: bigint | undefined = far ? 1n : undefined;",
            "class K { v = 1; }\nconst k: K | undefined = far ? new K() : undefined;",
            "function g(): void {}\nconst f: (() => void) | undefined = far ? g : undefined;",
            "function g(): void {}\nconst f: (() => void) | null = far ? g : null;",
            "const a: (number | undefined)[] | undefined = far ? undefined : [1, 2];",
        ] {
            let src = with_far(decl);
            assert!(check_src(&src).is_ok(), "{src}: {:?}", check_src(&src));
        }
    }
}
