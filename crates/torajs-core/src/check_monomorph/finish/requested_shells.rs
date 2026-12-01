//! The shells a previous lowering asked for (`Ast::shell_requests`),
//! minted once the any-widen fixpoint has made every clone a request
//! can name, after every pass that mints shells for the places it sees.
//! Each shell forwards to the requested name itself. An any-widened
//! clone (`$$anywv`) gets none: it stays asked for, and the lookup that
//! meets its address raises the TypeError it raises without the request.

use std::collections::HashSet;

use crate::ast::{Ast, Expr, ExprId};
use crate::check::Checker;
use crate::check_monomorph_any_widen::struct_escape::named_cb::{declared, mint_shell};

/// Mint the shell of every requested name not tried yet, and give a
/// shell that exists but was never constructed a checked construction
/// site. True when the AST grew.
pub(super) fn mint_requested(c: &mut Checker, ast: &mut Ast, tried: &mut HashSet<String>) -> bool {
    let names: Vec<String> = (ast.shell_requests.iter())
        .filter(|n| !tried.contains(*n) && !n.contains("$$anywv"))
        .cloned()
        .collect();
    let mut grew = false;
    for name in names {
        tried.insert(name.clone());
        let shell = format!("__forward_{name}");
        if declared(ast, &shell) {
            grew |= checked_site(c, ast, &shell).is_none() && construct(c, ast, &shell);
            continue;
        }
        let site = new_site(ast, &shell);
        if mint_shell(c, ast, &shell, &name, site) {
            grew = true;
        } else {
            ast.exprs[site.0 as usize] = Expr::Number(0.0);
        }
    }
    grew
}

/// A checked construction site for the declared shell `shell`; a site
/// whose check fails is taken back out.
fn construct(c: &mut Checker, ast: &mut Ast, shell: &str) -> bool {
    let site = new_site(ast, shell);
    let saved_errors = c.errors.len();
    let checked = crate::check_type_of_fn::check_closure_body(c, ast, site, shell, Vec::new());
    if checked.is_ok() && c.errors.len() == saved_errors {
        return true;
    }
    c.errors.truncate(saved_errors);
    ast.exprs[site.0 as usize] = Expr::Number(0.0);
    false
}

fn checked_site(c: &Checker, ast: &Ast, shell: &str) -> Option<ExprId> {
    (0..ast.exprs.len()).map(|i| ExprId(i as u32)).find(|&e| {
        matches!(ast.get_expr(e), Expr::Closure { fn_name, .. } if fn_name == shell)
            && c.expr_types.contains_key(&e)
    })
}

fn new_site(ast: &mut Ast, shell: &str) -> ExprId {
    ast.add_expr(Expr::Closure {
        fn_name: shell.to_string(),
        captures: Vec::new(),
    })
}
