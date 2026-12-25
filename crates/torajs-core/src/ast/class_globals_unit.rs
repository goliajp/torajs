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
//!
//! A program that links the unit through stubs of its classes
//! (`unit_marks::stub`) gets the other half: its prologue leaves out
//! the statements about a stub class, and main calls the inits. One
//! compiled whole against the unit splits its prologue the same way,
//! with the inits its own.

use super::unit_marks::UnitSpec;
use super::unit_marks::stub::init_name;
use super::{Ast, Expr, Stmt};

/// The call main makes after the init of class `<C>` of a linked unit,
/// `CLASS_WATCH_REGISTERED("<C>")`: the program watches the prototype
/// the init registered when it watches prototypes at all, which the
/// init, the unit's, cannot know.
pub const CLASS_WATCH_REGISTERED: &str = "__torajs_class_watch_registered";

/// One init per class of `classes`, from the prologue statements
/// `prologue`, and the top-level statements of the program about one
/// of them after its own (`Object.defineProperty(SuppressedError, …)`).
fn class_inits(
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

/// The inits of a unit split by class (`class_inits`) from `prologue`,
/// for each of `classes` but the stub classes of a unit it is compiled
/// against: their statements leave the prologue as a linking program's
/// do (`linked_inits`), and the program that links both units calls
/// their inits, so the calls made here are dropped. Landing the stubs
/// recorded each as an entry, as it does for a linking program; the
/// unit compiled here exports none of them (the unit they come from
/// does), so their names and inits leave its faces.
pub(super) fn unit_inits(
    ast: &mut Ast,
    unit: &UnitSpec,
    classes: &[String],
    mut prologue: Vec<Stmt>,
) -> Vec<Stmt> {
    let _ = linked_inits(ast, &mut prologue);
    let stubs = ast.units.error_stub().classes.clone();
    for c in &stubs {
        ast.units.faces.remove(c);
        ast.units.faces.remove(&init_name(c));
    }
    let own: Vec<String> = (classes.iter())
        .filter(|c| !stubs.contains(c))
        .cloned()
        .collect();
    class_inits(ast, unit, &own, prologue)
}

/// Under the stubs of the hierarchy's unit, or compiled whole against
/// it (`unit_marks::stub`): take the statements about one of its classes
/// out of `prologue`, and give an init of each class as the unit's,
/// then a call of each, in the order the classes landed (`Error`, every
/// other one's parent, first). A stub's init is a declaration the unit
/// defines. Nothing when the program splits no class so.
pub(super) fn linked_inits(ast: &mut Ast, prologue: &mut Vec<Stmt>) -> Vec<Stmt> {
    let classes = ast.units.error_stub().classes.clone();
    if classes.is_empty() {
        return Vec::new();
    }
    let (ours, rest) = (std::mem::take(prologue).into_iter())
        .partition(|s| class_of(ast, s).is_some_and(|c| classes.contains(&c)));
    *prologue = rest;
    let moved = std::mem::take(&mut ast.units.error_stub_mut().moved);
    let mut bodies: Vec<Vec<Stmt>> = vec![Vec::new(); classes.len()];
    let at = |ast: &Ast, s: &Stmt| {
        classes
            .iter()
            .position(|c| Some(c) == class_of(ast, s).as_ref())
    };
    for s in ours {
        bodies[at(ast, &s).expect("a statement about one of the classes")].push(s);
    }
    let top = std::mem::take(&mut ast.stmts);
    for s in top {
        match (&s, at(ast, &s)) {
            (Stmt::Expr(e), Some(i)) if moved.contains(e) => bodies[i].push(s),
            _ => ast.stmts.push(s),
        }
    }
    let linked = ast.units.error_stub().linked();
    let mut out = Vec::with_capacity(classes.len() * 2);
    for (c, mut body) in classes.iter().zip(bodies) {
        if linked {
            body.clear();
        }
        out.push(super::class_globals::prologue_fn(init_name(c), body));
    }
    for c in &classes {
        let callee = ast.add_expr(Expr::Ident(init_name(c)));
        let call = ast.add_expr(Expr::Call {
            callee,
            args: Vec::new(),
        });
        out.push(Stmt::Expr(call));
    }
    for c in &classes {
        let callee = ast.add_expr(Expr::Ident(CLASS_WATCH_REGISTERED.to_string()));
        let args = vec![ast.add_expr(Expr::String(c.clone().into()))];
        out.push(Stmt::Expr(ast.add_expr(Expr::Call { callee, args })));
    }
    out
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
