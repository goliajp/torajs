//! The class prologue of a unit compiled from the injected `Error`
//! hierarchy, split by class.
//!
//! A program's prologue (`CLASS_PROLOGUE_FN`) registers every class it
//! declares, the address of each factory among them. Linked from a
//! unit, one prologue for the whole hierarchy would take the address
//! of every factory in every program, so each class gets an init of
//! its own (`UnitSpec::class_init_name`) holding exactly its
//! statements, in the order the program's prologue runs them. A
//! program calls the inits it needs, a parent's before its child's: a
//! child's init reads its parent's prototype off the registry the
//! parent's init filled.

use super::unit_marks::UnitSpec;
use super::{Ast, Expr, Stmt};

/// One init per class of `classes`, from the prologue statements
/// `prologue`, and the top-level statements of the program about one
/// of them after its own (`Object.defineProperty(SuppressedError, …)`).
pub(super) fn class_inits(
    ast: &mut Ast,
    unit: &UnitSpec,
    classes: &[String],
    prologue: Vec<Stmt>,
) -> Vec<Stmt> {
    let mut bodies: Vec<Vec<Stmt>> = vec![Vec::new(); classes.len()];
    let at = |ast: &Ast, s: &Stmt| {
        let class = class_of(ast, s)?;
        classes.iter().position(|c| *c == class)
    };
    for s in prologue {
        let i = at(ast, &s).expect("each class prologue statement is about one class");
        bodies[i].push(s);
    }
    let mut rest = Vec::with_capacity(ast.stmts.len());
    for s in std::mem::take(&mut ast.stmts) {
        match matches!(s, Stmt::Expr(_)).then(|| at(ast, &s)).flatten() {
            Some(i) => bodies[i].push(s),
            None => rest.push(s),
        }
    }
    ast.stmts = rest;
    (classes.iter().zip(bodies))
        .map(|(c, body)| super::class_globals::prologue_fn(unit.class_init_name(c), body))
        .collect()
}

/// The class a prologue statement is about: the one whose cell it
/// binds, or the name its call's first argument spells, by cell or as
/// written (the caller keeps only the names of classes).
fn class_of(ast: &Ast, s: &Stmt) -> Option<String> {
    let first = match s {
        Stmt::LetDecl { name, .. } => return cell_class(name).map(str::to_string),
        Stmt::Expr(e) => match ast.get_expr(*e) {
            Expr::Call { args, .. } => *args.first()?,
            _ => return None,
        },
        _ => return None,
    };
    match ast.get_expr(first) {
        Expr::Ident(n) => Some(cell_class(n).unwrap_or(n).to_string()),
        Expr::String(s) => Some(s.to_string_lossy_owned()),
        _ => None,
    }
}

/// The class whose cell `name` spells: `__class_<C>` or `__proto_<C>`.
fn cell_class(name: &str) -> Option<&str> {
    (name.strip_prefix("__class_")).or_else(|| name.strip_prefix("__proto_"))
}
