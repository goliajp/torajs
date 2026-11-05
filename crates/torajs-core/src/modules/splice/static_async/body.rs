//! Which of an asynchronous module's statements stay at the top level
//! and which wait in its run function.

use crate::ast::desugar_classes_builtin_heritage::is_subclassable_builtin;
use crate::ast::desugar_generators_tdz_flag::class_flag::{
    class_flag_name, guard_class_references,
};
use crate::ast::{
    Ast, Expr, ExprId, Stmt, class_computed_owner, keeps_type_early, names_error_class,
};
use crate::modules::dyn_body::{Deferred, init_waits, splits_keeping};
use crate::modules::lib_walk::defer_init::defer;

/// Whether the module's statements move into its run function with only
/// the time they run at changing: those a module only an `import()`
/// reaches would move (`splits`: functions and single-name
/// declarations, the latter initialized where they stand), along with
/// the classes whose definition runs nothing observable
/// ([`class_stays`]), but no `export default <expression>` and no `var`
/// with an initializer that would lose its typed slot (`defer_init`: an
/// untyped one would become an `any` slot).
pub(super) fn movable(ast: &Ast, stmts: &[Stmt]) -> bool {
    splits_keeping(ast, stmts, true, |c| class_stays(ast, stmts, c))
        && stmts.iter().all(|s| match s {
            Stmt::ExportDecl {
                inner: None,
                default_expr: Some(_),
                ..
            } => false,
            s => waiting_decl(ast, s).is_none_or(|d| keeps_slot(ast, d)),
        })
}

/// The statements that stay, the declarations' initializers taken out,
/// and the run function's body: every other statement and those
/// initializations, in source order. A class that stays gets a flag
/// the run function sets where it reaches the declaration
/// ([`flag_classes`]); `k` is the module's place among the asynchronous
/// ones, which names the flags.
pub(super) fn split(ast: &mut Ast, stmts: Vec<Stmt>, k: usize) -> (Vec<Stmt>, Vec<Stmt>) {
    let mut kept: Vec<Stmt> = Vec::new();
    let mut run: Vec<Stmt> = Vec::new();
    let mut classes: Vec<(String, String)> = Vec::new();
    for mut s in stmts {
        if let Some(init) = waiting_init(ast, &s) {
            let decl = match &mut s {
                Stmt::ExportDecl {
                    inner: Some(inner), ..
                } => inner.as_mut(),
                other => other,
            };
            let mut deferred = Deferred {
                stmts: &mut run,
                inits: true,
            };
            defer(ast, std::slice::from_mut(decl), init, false, &mut deferred);
            kept.push(s);
        } else if stays(&s) {
            if let Stmt::ClassDecl { name, .. } = decl_of(&s) {
                let flag = class_flag_name(k, name);
                classes.push((name.clone(), flag.clone()));
                run.push(flag_set(ast, &flag));
            }
            kept.push(s);
        } else {
            run.push(s);
        }
    }
    flag_classes(ast, &mut kept, &mut run, &classes);
    (kept, run)
}

/// A class that stays is defined in the synchronous pass, but its
/// binding is initialized where the run function reaches the
/// declaration (`classes`: name, flag): the flag, declared ahead of
/// the module's statements, is set there, and every reference to the
/// class that may run before goes through it (`class_flag`) — the run
/// function's statements before that place, and the bodies of the
/// functions and other classes that stay. The class's own body runs
/// only through the class or an instance of it. A guard may add a
/// statement to `run`, so each place is found when its class's turn
/// comes.
fn flag_classes(
    ast: &mut Ast,
    kept: &mut Vec<Stmt>,
    run: &mut Vec<Stmt>,
    classes: &[(String, String)],
) {
    for (name, flag) in classes {
        let at = (run.iter())
            .position(|s| match s {
                Stmt::Expr(e) => matches!(ast.get_expr(*e),
                    Expr::Assign { target, .. } if matches!(ast.get_expr(*target), Expr::Ident(n) if n == flag)),
                _ => false,
            })
            .expect("a class that stays has its flag set in the run function");
        guard_class_references(ast, kept, run, at, name, flag);
    }
    let flags: Vec<Stmt> = (classes.iter())
        .map(|(_, flag)| Stmt::LetDecl {
            mutable: true,
            name: flag.clone(),
            type_ann: Some("boolean".into()),
            init: ast.add_expr(Expr::Bool(false)),
            is_var: false,
        })
        .collect();
    kept.splice(0..0, flags);
}

/// `<flag> = true`, where the run function reaches a class that stays.
fn flag_set(ast: &mut Ast, flag: &str) -> Stmt {
    let target = ast.add_expr(Expr::Ident(flag.to_string()));
    let value = ast.add_expr(Expr::Bool(true));
    Stmt::Expr(ast.add_expr(Expr::Assign { target, value }))
}

/// A class declaration that can be defined at the module's place in
/// the synchronous pass instead of where its run function reaches it:
/// ClassDefinitionEvaluation (§15.7.14) runs no user code for it, as it
/// has no static field or block, no computed member name, and a
/// heritage that is absent, an earlier class of this module, or a
/// builtin constructor this module does not rebind (the class lowering
/// resolves those by name). Nothing reads the class before the run
/// function: no other module reaches an asynchronous module's bindings
/// before it evaluates.
fn class_stays(ast: &Ast, stmts: &[Stmt], s: &Stmt) -> bool {
    let Stmt::ClassDecl {
        decl_id,
        parent,
        static_init,
        ..
    } = s
    else {
        return false;
    };
    if class_computed_owner::has_any(ast, *decl_id) || !static_init.is_empty() {
        return false;
    }
    let Some(p) = parent else {
        return true;
    };
    let Expr::Ident(base) = ast.get_expr(*p) else {
        return false;
    };
    let here = stmts.iter().position(|t| std::ptr::eq(decl_of(t), s));
    let bound: Vec<(usize, bool)> = (stmts.iter().enumerate())
        .filter(|(_, t)| binds(t, base))
        .map(|(k, t)| (k, matches!(decl_of(t), Stmt::ClassDecl { .. })))
        .collect();
    match bound[..] {
        [] => is_subclassable_builtin(base) || names_error_class(base),
        [(k, true)] => here.is_some_and(|h| k < h),
        _ => false,
    }
}

fn decl_of(s: &Stmt) -> &Stmt {
    match s {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => inner.as_ref(),
        other => other,
    }
}

/// Whether the top-level statement binds `name` in the module scope.
fn binds(s: &Stmt, name: &str) -> bool {
    let is = |n: &String| n == name;
    match decl_of(s) {
        Stmt::LetDecl { name: n, .. }
        | Stmt::FnDecl { name: n, .. }
        | Stmt::ClassDecl { name: n, .. } => is(n),
        Stmt::ImportDecl {
            default,
            namespace,
            named,
            ..
        } => {
            default.as_ref().is_some_and(is)
                || namespace.as_ref().is_some_and(is)
                || (named.iter()).any(|(a, b)| is(a) || b.as_ref().is_some_and(is))
        }
        _ => false,
    }
}

/// A declaration with nothing to run where it stands (a bare `var` is
/// bound undefined at instantiation, §16.2.1.6.4).
fn stays(s: &Stmt) -> bool {
    matches!(
        s,
        Stmt::FnDecl { .. }
            | Stmt::ClassDecl { .. }
            | Stmt::LetDecl { .. }
            | Stmt::TypeDecl { .. }
            | Stmt::AmbientDecl { .. }
            | Stmt::ImportDecl { .. }
            | Stmt::ExportDecl { .. }
    )
}

/// The single-name declaration, exported or not, whose initialization
/// waits.
fn waiting_decl<'a>(ast: &Ast, s: &'a Stmt) -> Option<&'a Stmt> {
    let decl = match s {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => inner.as_ref(),
        other => other,
    };
    init_waits(ast, decl).then_some(decl)
}

fn waiting_init(ast: &Ast, s: &Stmt) -> Option<ExprId> {
    match waiting_decl(ast, s)? {
        Stmt::LetDecl { init, .. } => Some(*init),
        _ => None,
    }
}

fn keeps_slot(ast: &Ast, d: &Stmt) -> bool {
    match d {
        Stmt::LetDecl {
            is_var,
            type_ann,
            init,
            ..
        } => !is_var || keeps_type_early(ast, type_ann.as_deref(), *init),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    fn movable(src: &str) -> bool {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        let stmts = std::mem::take(&mut ast.stmts);
        let section = crate::modules::split_decls::split_declarations(&ast, stmts);
        super::movable(&ast, &section)
    }

    #[test]
    fn a_class_whose_definition_runs_no_user_code_moves() {
        for src in [
            "class A { m(): number { return 1; } }\nconsole.log(new A().m());\n",
            "class E extends Error { constructor(m: string) { super(m); } }\nthrow new E(\"x\");\n",
            "class A { x: number = 1; }\nexport class B extends A {}\n",
            // the parser lifts the class expression into a declaration
            // the heritage names directly
            "const B = class {};\nclass A extends B {}\n",
        ] {
            assert!(movable(src), "{src}");
        }
    }

    #[test]
    fn a_class_whose_definition_runs_code_keeps_the_module_whole() {
        for src in [
            "class A { static n: number = f(); }\nfunction f() { return 1; }\n",
            "class A { static { console.log(1); } }\n",
            "const k = \"m\";\nclass A { [k]() { return 1; } }\n",
            "const B: any = f();\nclass A extends B {}\nfunction f() { return class {}; }\n",
            "class A extends B {}\nclass B {}\n",
            "import { B } from \"./b.ts\";\nclass A extends B {}\n",
            "class A extends (f()) {}\nfunction f() { return class {}; }\n",
        ] {
            assert!(!movable(src), "{src}");
        }
    }
}
