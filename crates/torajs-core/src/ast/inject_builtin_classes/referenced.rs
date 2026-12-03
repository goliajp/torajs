//! What the injection reads to decide a class is wanted, and what it
//! recorded when it decided. Every pass that plants a reference to a
//! class of the hierarchy runs ahead of the injection, so the two
//! questions asked of the finished program must agree with the answer
//! given at injection time: a reference to a class that is neither
//! injected nor the program's own is a reference planted afterwards.

use super::build::{DATA_SUBCLASSES, ERROR_SUBCLASSES};
use crate::ast::{Ast, Expr, Stmt};

/// What `inject_builtin_classes` concluded, kept for the checks that
/// run once the program is lowered.
#[derive(PartialEq, Debug, Clone, Default)]
pub struct ErrorClassVerdict {
    /// The injection read the program (a unit compiled from the
    /// hierarchy takes every class without reading anything).
    pub decided: bool,
    /// The program can observe a native raise's instance
    /// (`reach::instance_shape_observable`), which forces the classes
    /// the runtime raises.
    pub observable: bool,
    /// The classes of the hierarchy the program declares at its top
    /// level itself; `Error` among them leaves it the whole hierarchy.
    pub declared: Vec<String>,
}

/// Every class of the hierarchy, `Error` first.
pub(super) fn hierarchy() -> impl Iterator<Item = &'static str> {
    std::iter::once("Error")
        .chain(ERROR_SUBCLASSES)
        .chain(DATA_SUBCLASSES.iter().map(|(n, _)| *n))
}

/// Whether the program names the class `n`: a bare identifier (which
/// covers `x instanceof N` and `extends N`, both arena expressions), a
/// `new N(...)`, a `.N` member, a call of the class's factory, or a
/// top-level `catch (e: N)`.
pub fn references_error_class(ast: &Ast, n: &str) -> bool {
    ast.exprs.iter().any(|e| {
        matches!(e, Expr::Ident(x) | Expr::New { class_name: x, .. } if x == n)
            // A raise a desugar synthesized calls the factory by its own
            // name (`parser::class_self_heritage`'s `__new_TypeError`,
            // `ast_desugar_builtin_new::promise`'s), which names the
            // class as surely as the program writing it would.
            || matches!(e, Expr::Ident(x) if x.strip_prefix("__new_") == Some(n))
            || matches!(e, Expr::Member { name, .. } if name == n)
    }) || ast.stmts.iter().any(|s| {
        // `catch (e: N)` annotates the class and expects it to resolve,
        // for the typed catch and the runtime's real instance alike.
        matches!(s, Stmt::Try { catch_type: Some(t), .. } if t == n)
    })
}

/// The classes of the hierarchy the program references that the
/// injection neither injected nor left to the program's own
/// declaration. Empty while the injection decided nothing.
pub fn unclaimed_error_class_references(ast: &Ast) -> Vec<&'static str> {
    let v = &ast.error_class_verdict;
    let declared = |n: &str| v.declared.iter().any(|d| d == n);
    if !v.decided || declared("Error") {
        return Vec::new();
    }
    hierarchy()
        .filter(|n| {
            !ast.injected_error_classes.contains(*n)
                && !declared(n)
                && references_error_class(ast, n)
        })
        .collect()
}
