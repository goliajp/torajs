//! The home object (§10.2.4 [[HomeObject]]) of a class generator
//! method, spelled in the class's own context.
//!
//! The parser hoists a generator method's body out of the class and
//! rewrites its `super` sites against [`GEN_HOME_PARAM`], a parameter
//! the forwarder the class keeps fills with [`GEN_HOME_MARKER`]; the
//! forwarder's parameter defaults read the home off the same marker
//! (`super_collect_prop::home_sites::gen_method_super`). This pass
//! replaces each marker in a forwarder with the home object: the class's
//! prototype for an instance method and the class for a static one, or,
//! for a per-evaluation unit class, the evaluation the running `this`
//! stands under (`class_unit::UNIT_HOME`), whose own name would read the
//! registered template.
//!
//! Only a method whose body is a generator forwarder is walked: a
//! program without class generator methods pays one look at each
//! method's last statement.

use super::super::desugar_with::walk;
use super::super::stmt::GEN_HOME_MARKER;
use super::super::{Ast, ClassMethod, Expr, ExprId, GEN_METHOD_PREFIX, Stmt};
use super::ClassIndexEntry;

pub(super) fn spell_gen_homes(ast: &mut Ast, class_index: &[ClassIndexEntry]) {
    for (_, cname, _, _, _, _, _, methods, static_methods, _) in class_index {
        for (list, is_static) in [(methods, false), (static_methods, true)] {
            let mut sites = Vec::new();
            for m in list.iter().filter(|m| forwards_to_generator(ast, m)) {
                for d in m.params.iter().filter_map(|p| p.default) {
                    markers_in(ast, d, &mut sites);
                }
                for s in &m.body {
                    markers_in_stmt(ast, s, &mut sites);
                }
            }
            for site in sites {
                ast.exprs[site.0 as usize] = home_object(ast, cname, is_static);
            }
        }
    }
}

/// A generator method's forwarder ends in the call that makes its
/// generator object.
fn forwards_to_generator(ast: &Ast, m: &ClassMethod) -> bool {
    let Some(Stmt::Return(Some(e))) = m.body.last() else {
        return false;
    };
    let Expr::Call { callee, .. } = ast.get_expr(*e) else {
        return false;
    };
    matches!(ast.get_expr(*callee), Expr::Ident(n) if n.starts_with(GEN_METHOD_PREFIX))
}

/// `C.prototype` / `C`, or the unit evaluation's.
fn home_object(ast: &mut Ast, cname: &str, is_static: bool) -> Expr {
    let class = if ast.eval_unit_classes.contains(cname) {
        let callee = ast.add_expr(Expr::Ident(super::super::class_unit::UNIT_HOME.to_string()));
        let name = ast.add_expr(Expr::String(cname.into()));
        let this = ast.add_expr(Expr::This);
        if is_static {
            ast.static_this_sites.insert(this, cname.to_string());
        }
        Expr::Call {
            callee,
            args: vec![name, this],
        }
    } else {
        Expr::Ident(cname.to_string())
    };
    if is_static {
        return class;
    }
    let obj = ast.add_expr(class);
    Expr::Member {
        obj,
        name: "prototype".to_string(),
    }
}

fn markers_in(ast: &Ast, eid: ExprId, out: &mut Vec<ExprId>) {
    match ast.get_expr(eid) {
        Expr::Ident(n) if n == GEN_HOME_MARKER => out.push(eid),
        // an arrow in a default inherits the forwarder's home (§8.3.4)
        Expr::ArrowFn { params, body, .. } => {
            for d in params.iter().filter_map(|p| p.default) {
                markers_in(ast, d, out);
            }
            for s in body {
                markers_in_stmt(ast, s, out);
            }
        }
        _ => {
            for c in walk::expr_children(ast, eid) {
                markers_in(ast, c, out);
            }
        }
    }
}

fn markers_in_stmt(ast: &Ast, s: &Stmt, out: &mut Vec<ExprId>) {
    for e in walk::stmt_exprs(s) {
        markers_in(ast, e, out);
    }
    for c in walk::stmt_children_ref(s) {
        markers_in_stmt(ast, c, out);
    }
}
