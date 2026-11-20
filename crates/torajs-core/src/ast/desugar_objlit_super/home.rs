//! Where a claimed literal is evaluated, and the home binding that
//! follows it there.

use super::super::{Ast, Expr, ExprId, Stmt};
use crate::ast::type_ann::kw;

/// The statement that evaluates a literal this pass may claim, and the
/// name the literal is stored to: a declaration whose initializer it
/// is, or the assignment a typed `var` written ahead of its declaration
/// left where the declaration stood (`closure_tdz_flag::var_flag`). The
/// declaration that `var` moved to the head of its list holds the same
/// literal only to type its slot (`Ast::type_only_inits`) and runs
/// nothing, so the home binding is not set there.
pub(super) fn literal_site(ast: &Ast, s: &Stmt) -> Option<(String, ExprId)> {
    let (name, literal) = match s {
        Stmt::LetDecl { init, name, .. } if !ast.type_only_inits.contains(init) => (name, *init),
        Stmt::Expr(e) => match ast.get_expr(*e) {
            Expr::Assign { target, value } if ast.type_only_inits.contains(value) => {
                let Expr::Ident(name) = ast.get_expr(*target) else {
                    return None;
                };
                (name, *value)
            }
            _ => return None,
        },
        _ => return None,
    };
    matches!(ast.get_expr(literal), Expr::ObjectLit { .. }).then(|| (name.clone(), literal))
}

/// `s` becomes `let home = undefined; s; home = declared`.
///
/// The methods capture `home` BEFORE the literal finishes evaluating
/// (the closure mints inside it), so the home binding pre-declares
/// mutable-undefined and is assigned right after the literal is stored
/// — the capture is a box, so the method bodies see the assignment
/// (measured: the plain `let y; const o = { m() { return y; } }; y = o;`
/// spelling answers `o`).
///
/// `declare` = false leaves the `let` out (the caller declares the
/// home elsewhere).
pub(super) fn bind_after(ast: &mut Ast, s: &mut Stmt, home: (String, bool), declared: String) {
    let (home, declare) = home;
    let home_let = declare.then(|| home_decl(ast, home.clone()));
    let home_ref = ast.add_expr(Expr::Ident(home));
    let name_ref = ast.add_expr(Expr::Ident(declared));
    let assign = ast.add_expr(Expr::Assign {
        target: home_ref,
        value: name_ref,
    });
    let stored = std::mem::replace(s, Stmt::Multi(Vec::new()));
    *s = Stmt::Multi(
        home_let
            .into_iter()
            .chain([stored, Stmt::Expr(assign)])
            .collect(),
    );
}

/// `return <literal>` becomes `const slot = <literal>; home = slot;
/// return slot` (by [`bind_after`]): nothing else runs between the
/// literal and the return, and the function's return then reads a
/// declared binding, which keeps the literal's type where a returned
/// assignment would not.
pub(super) fn bind_returned(ast: &mut Ast, s: &mut Stmt, home: (String, bool), literal: ExprId) {
    let slot = value_slot(&home.0);
    let mut decl = Stmt::LetDecl {
        mutable: false,
        name: slot.clone(),
        type_ann: None,
        init: literal,
        is_var: false,
    };
    bind_after(ast, &mut decl, home, slot.clone());
    let answer = ast.add_expr(Expr::Ident(slot));
    *s = Stmt::Multi(vec![decl, Stmt::Return(Some(answer))]);
}

/// The literal at `lit` becomes `(home = (slot = <literal>), slot)`:
/// the sequence answers the literal itself, so whatever reads the node
/// still gets the object, typed as the literal. The home stays `any`:
/// the literal's methods capture it, so typing it as the literal would
/// make the literal's type refer to itself. `slot` has no such reader
/// and keeps the literal's layout. The literal moves to a fresh node,
/// which is answered; the old node, the one its parent references,
/// becomes the sequence.
pub(super) fn store_in(ast: &mut Ast, lit: ExprId, home: &str) -> ExprId {
    let literal = ast.exprs[lit.0 as usize].clone();
    let value = ast.add_expr(literal);
    let slot = value_slot(home);
    let slot_target = ast.add_expr(Expr::Ident(slot.clone()));
    let into_slot = ast.add_expr(Expr::Assign {
        target: slot_target,
        value,
    });
    let target = ast.add_expr(Expr::Ident(home.to_string()));
    let into_home = ast.add_expr(Expr::Assign {
        target,
        value: into_slot,
    });
    let answer = ast.add_expr(Expr::Ident(slot));
    ast.exprs[lit.0 as usize] = Expr::Sequence {
        left: into_home,
        right: answer,
    };
    value
}

/// The binding [`store_in`] keeps the literal in, beside its home.
fn value_slot(home: &str) -> String {
    format!("{home}v")
}

/// `s` becomes `let home; let slot = <literal>; …; s` — declared just
/// before the statement that stores the literal, so each evaluation of
/// an enclosing body or loop iteration has bindings of its own.
pub(super) fn declare_before(ast: &mut Ast, s: &mut Stmt, homes: Vec<(String, ExprId)>) {
    let mut list = Vec::with_capacity(homes.len() * 2 + 1);
    for (h, lit) in homes {
        list.extend(stored_home_decls(ast, h, lit));
    }
    list.push(std::mem::replace(s, Stmt::Multi(Vec::new())));
    *s = Stmt::Multi(list);
}

/// `let home: any = undefined` — mutable, since the methods capture it
/// before the literal has finished evaluating (the closures mint inside
/// it) and the store lands after.
pub(super) fn home_decl(ast: &mut Ast, home: String) -> Stmt {
    let undef = ast.add_expr(Expr::Ident("undefined".to_string()));
    Stmt::LetDecl {
        mutable: true,
        name: home,
        type_ann: Some(kw::any()),
        init: undef,
        is_var: false,
    }
}

/// The bindings of a literal stored by [`store_in`]: its home, and its
/// slot declared `let slot = <literal>` holding the literal only to type
/// the slot (`Ast::type_only_inits`); the assignment runs it.
pub(super) fn stored_home_decls(ast: &mut Ast, home: String, literal: ExprId) -> [Stmt; 2] {
    ast.type_only_inits.insert(literal);
    let slot = Stmt::LetDecl {
        mutable: true,
        name: value_slot(&home),
        type_ann: None,
        init: literal,
        is_var: false,
    };
    [home_decl(ast, home), slot]
}
