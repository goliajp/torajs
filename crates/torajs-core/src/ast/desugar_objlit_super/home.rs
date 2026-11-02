//! Where a claimed literal is evaluated, and the home binding that
//! follows it there.

use super::super::{Ast, Expr, ExprId, Stmt};

/// The statement that evaluates a literal this pass may claim, and the
/// name the literal is stored to: a declaration whose initializer it
/// is, or the assignment a typed `var` written ahead of its declaration
/// left where the declaration stood (`closure_tdz_flag::var_flag`). The
/// declaration that `var` moved to the head of its list holds the same
/// literal only to type its slot (`Ast::type_only_inits`) and runs
/// nothing, so the home binding is not set there.
pub(super) fn literal_site(ast: &Ast, s: &Stmt) -> Option<(String, ExprId)> {
    let (name, literal) = match s {
        Stmt::LetDecl { init, name, .. } if !ast.type_only_inits.contains(init) => {
            (name.clone(), *init)
        }
        Stmt::Expr(e) => match ast.get_expr(*e) {
            Expr::Assign { target, value } if ast.type_only_inits.contains(value) => {
                let Expr::Ident(name) = ast.get_expr(*target) else {
                    return None;
                };
                (name.clone(), *value)
            }
            _ => return None,
        },
        _ => return None,
    };
    matches!(ast.get_expr(literal), Expr::ObjectLit { .. }).then_some((name, literal))
}

/// `s` becomes `let home = undefined; s; home = declared`.
///
/// The methods capture `home` BEFORE the literal finishes evaluating
/// (the closure mints inside it), so the home binding pre-declares
/// mutable-undefined and is assigned right after the literal is stored
/// — the capture is a box, so the method bodies see the assignment
/// (measured: the plain `let y; const o = { m() { return y; } }; y = o;`
/// spelling answers `o`).
pub(super) fn bind_after(ast: &mut Ast, s: &mut Stmt, home: String, declared: String) {
    let undef = ast.add_expr(Expr::Ident("undefined".to_string()));
    let home_let = Stmt::LetDecl {
        mutable: true,
        name: home.clone(),
        type_ann: Some("any".to_string()),
        init: undef,
        is_var: false,
    };
    let home_ref = ast.add_expr(Expr::Ident(home));
    let name_ref = ast.add_expr(Expr::Ident(declared));
    let assign = ast.add_expr(Expr::Assign {
        target: home_ref,
        value: name_ref,
    });
    let stored = std::mem::replace(s, Stmt::Multi(Vec::new()));
    *s = Stmt::Multi(vec![home_let, stored, Stmt::Expr(assign)]);
}
