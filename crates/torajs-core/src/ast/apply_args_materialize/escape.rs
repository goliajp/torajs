//! Whether a plain function's value can reach a call that no call site
//! names. Only such a function has to evaluate a default reading the
//! names around it in its own body: every call of one that does not
//! escape is a direct call, whose call site pads the default in the
//! scope the default was written for.
//!
//! Missing an escape leaves the default with the call site while some
//! dynamic call hands the parameter `undefined`, so neither side
//! evaluates it. Every doubt therefore answers "escapes", which only
//! costs the parameter its typed lane.

use std::cell::OnceCell;
use std::collections::HashSet;

use super::{Ast, Expr, Stmt};
use crate::ast::arguments_object_scan::{ScanFor, stmt_scan};
use crate::ast::stmt_nested_lists::for_each_nested_list;

/// The names whose presence lets code reach any function by a name
/// spelled at run time: direct `eval`, the `Function` constructor and
/// what the `with` statement desugars to.
const DYNAMIC: &[&str] = &[
    "eval",
    "Function",
    "__torajs_with_obj",
    "__torajs_with_has",
    "__torajs_global_eval_value",
];

/// The names that hand out the global object, which a sloppy script's
/// top-level functions are properties of (§16.1.7). `this` outside a
/// class member is the global object there too.
const GLOBAL_OBJECT: &[&str] = &[
    "globalThis",
    "self",
    "__this",
    "__module_this",
    "__torajs_globalthis_object",
    "__torajs_global_ident_get",
    "__torajs_global_fn_declare",
];

/// The program-wide half of the question, read off the arena as the
/// pass found it, before any entry this pass mints names a function.
/// Built on the first question only, so a program none of whose
/// defaults asks never scans: the arena only grows within the pass,
/// and the scan stops at its length when the pass began. The in-place
/// rewrites before that point rename reads of compiler-made functions
/// (`__`-prefixed, which never ask) and of a body's own `arguments`,
/// neither of which decides a plain function's escape.
pub(super) struct Escapes {
    arena_len: usize,
    table: OnceCell<Table>,
}

struct Table {
    dynamic: bool,
    /// Every name read anywhere but in the callee slot of a call
    /// without spread arguments, closed over as a function literal's
    /// target, spelled as a string (a property key the global object
    /// may carry a function under), declared by a global `eval`, or a
    /// function of a sloppy script's top level ([`script_fns`]) while
    /// its global object is in reach. An unrelated binding that shares
    /// a function's name lands here too, which only costs that
    /// function the call-site lane.
    values: HashSet<String>,
}

impl Escapes {
    pub(super) fn of(ast: &Ast) -> Self {
        Escapes {
            arena_len: ast.exprs.len(),
            table: OnceCell::new(),
        }
    }

    /// Builds the table now, for questions asked while the top-level
    /// statements are out of `ast`.
    pub(super) fn prime(&self, ast: &Ast) {
        self.table(ast);
    }

    fn table(&self, ast: &Ast) -> &Table {
        (self.table).get_or_init(|| Table::of(ast, &ast.exprs[..self.arena_len]))
    }

    /// Whether the function `name` with body `body` can be called
    /// through its value: read as a value, reached through its own
    /// `arguments.callee` or its `new.target` (an arrow in the body
    /// reads the same one), or the program spells a name at run time.
    pub(super) fn fn_value(&self, ast: &Ast, name: &str, body: &[Stmt]) -> bool {
        let t = self.table(ast);
        t.dynamic
            || t.values.contains(name)
            || body.iter().any(|s| stmt_scan(ast, s, ScanFor::CalleeTouch))
            || {
                let mut reads = Vec::new();
                crate::ast::new_target_param::collect_stmts(ast, body, &mut reads);
                !reads.is_empty()
            }
    }

    /// Whether only the callee can evaluate the defaults of `fn_name`
    /// with body `body`: a compiler-made function (a method, a
    /// constructor, a lifted value), which no call site names as the
    /// source wrote it, or a plain function whose value escapes. A plain
    /// generator's state machine (its class constructor and factory)
    /// is reached only through the generator, so it answers as the
    /// generator does.
    pub(super) fn callee_only(&self, ast: &Ast, fn_name: &str, body: &[Stmt]) -> bool {
        match generator_of(fn_name).filter(|g| !g.starts_with("__")) {
            Some(g) => {
                let gen_body = ast.stmts.iter().find_map(|s| match s {
                    Stmt::FnDecl { name, body, .. } if name == g => Some(&body[..]),
                    _ => None,
                });
                self.fn_value(ast, g, gen_body.unwrap_or_default())
            }
            None => fn_name.starts_with("__") || self.fn_value(ast, fn_name, body),
        }
    }
}

impl Table {
    fn of(ast: &Ast, exprs: &[Expr]) -> Self {
        // a spread call pads by length only, so an explicit `undefined`
        // element never reaches the call site's default
        let callees: HashSet<u32> = (exprs.iter())
            .filter_map(|e| match e {
                Expr::Call { callee, args } if !args.iter().any(|a| spread(ast, *a)) => {
                    Some(callee.0)
                }
                _ => None,
            })
            .collect();
        let mut values: HashSet<String> = ast.eval_fn_names.keys().cloned().collect();
        let mut dynamic = ast.has_with_stmt
            || !ast.eval_fn_names.is_empty()
            || ast
                .stmts
                .iter()
                .any(|s| matches!(s, Stmt::ExportDecl { .. }));
        let mut global_object = false;
        let mut add = |n: &str| {
            if !values.contains(n) {
                values.insert(n.to_string());
            }
        };
        for (i, e) in exprs.iter().enumerate() {
            match e {
                Expr::Ident(n) => {
                    dynamic |= DYNAMIC.contains(&n.as_str());
                    global_object |= GLOBAL_OBJECT.contains(&n.as_str());
                    if !callees.contains(&(i as u32)) {
                        add(n.as_str());
                    }
                }
                Expr::This => global_object = true,
                Expr::Closure { fn_name, .. } => add(fn_name.as_str()),
                Expr::String(s) => {
                    if let Some(s) = s.as_str()
                        && s.chars()
                            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
                    {
                        add(s);
                    }
                }
                _ => {}
            }
        }
        if ast.sloppy_script_goal && global_object {
            let mut fns = Vec::new();
            script_fns(&ast.stmts, &mut fns);
            fns.into_iter().for_each(&mut add);
        }
        Table { dynamic, values }
    }
}

/// The generator whose state machine `fn_name` constructs: the
/// machine class's constructor or its factory.
fn generator_of(fn_name: &str) -> Option<&str> {
    use crate::ast::desugar_names::GEN_CLASS;
    if let Some(g) = fn_name.strip_prefix("__new_") {
        return g.strip_prefix(GEN_CLASS);
    }
    (fn_name.strip_prefix("__cm_")?.strip_prefix(GEN_CLASS)?).strip_suffix("__ctor")
}

/// Every function a sloppy script's global object may carry: one
/// declared at the top level, or in a block, branch, loop or switch
/// there outside any function body. Annex B (§B.3.2.2) gives the
/// latter a var binding of the script, so it is lifted to the top
/// level later and may take a global property as well.
fn script_fns<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a str>) {
    for s in stmts {
        match s {
            Stmt::FnDecl { name, .. } => out.push(name),
            _ => for_each_nested_list(s, &mut |l| script_fns(l, out)),
        }
    }
}

fn spread(ast: &Ast, a: crate::ast::ExprId) -> bool {
    matches!(ast.get_expr(a), Expr::Spread { .. })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn escapes_in(src: &str, sloppy: bool) -> bool {
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        ast.sloppy_script_goal = sloppy;
        let esc = Escapes::of(&ast);
        let body = ast.stmts.iter().find_map(|s| match s {
            Stmt::FnDecl { name, body, .. } if name == "f" => Some(body.clone()),
            _ => None,
        });
        esc.fn_value(&ast, "f", &body.expect("f is declared"))
    }

    #[test]
    fn a_function_only_called_by_name_stays() {
        assert!(!escapes_in(
            "function f(a) { return a; } f(1); f(2);",
            false
        ));
    }

    #[test]
    fn a_read_as_a_value_escapes() {
        assert!(escapes_in("function f() {} const g = f; g();", false));
        assert!(escapes_in("function f() {} f.call(null);", false));
        assert!(escapes_in("function f() {} const o = { f }; o.f();", false));
    }

    #[test]
    fn a_spread_call_escapes() {
        let src = "function f(a) { return a; } const xs: any[] = [1]; f(...xs);";
        assert!(escapes_in(src, false));
    }

    #[test]
    fn its_own_callee_or_new_target_escapes() {
        assert!(escapes_in(
            "function f() { return arguments.callee; } f();",
            false
        ));
        assert!(escapes_in(
            "function f() { return new.target; } f();",
            false
        ));
        assert!(escapes_in(
            "function f() { const g = () => new.target; return g; } f();",
            false
        ));
    }

    #[test]
    fn a_name_spelled_at_run_time_escapes() {
        assert!(escapes_in("function f() {} f(); eval('1');", false));
        assert!(escapes_in("function f() {} f(); const k = 'f';", false));
    }

    #[test]
    fn a_generator_machine_answers_as_its_generator() {
        assert_eq!(generator_of("__new___Gen%g2"), Some("g2"));
        assert_eq!(generator_of("__cm___Gen%g2__ctor"), Some("g2"));
        assert_eq!(generator_of("__cm___Gen%g2__next"), None);
        assert_eq!(generator_of("__cm_C__m"), None);
        let src = "function f() {} f();";
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let ast = crate::parser::parse(src, &tokens).expect("parse");
        let esc = Escapes::of(&ast);
        assert!(!esc.callee_only(&ast, "__new___Gen%f", &[]));
        assert!(esc.callee_only(&ast, "__new___Gen%__cm_gen_G__m", &[]));
        assert!(esc.callee_only(&ast, "__cm_C__m", &[]));
    }

    #[test]
    fn a_sloppy_global_function_escapes_once_the_global_object_is_in_reach() {
        assert!(escapes_in("function f() {} f(); globalThis.x = 1;", true));
        assert!(!escapes_in("function f() {} f();", true));
        assert!(!escapes_in("function f() {} f(); globalThis.x = 1;", false));
    }

    #[test]
    fn the_table_reads_the_arena_as_the_pass_found_it() {
        let src = "function f() {} f();";
        let tokens = crate::lexer::tokenize(src).expect("tokenize");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        let esc = Escapes::of(&ast);
        assert!(esc.table.get().is_none());
        ast.add_expr(Expr::Ident("f".to_string()));
        assert!(!esc.fn_value(&ast, "f", &[]));
        assert!(esc.table.get().is_some());
    }

    #[test]
    fn a_sloppy_block_function_escapes_once_the_global_object_is_in_reach() {
        let in_block = |src: &str| {
            let tokens = crate::lexer::tokenize(src).expect("tokenize");
            let mut ast = crate::parser::parse(src, &tokens).expect("parse");
            ast.sloppy_script_goal = true;
            Escapes::of(&ast).fn_value(&ast, "f", &[])
        };
        assert!(in_block("{ function f() {} } globalThis.x = 1;"));
        assert!(in_block("if (1) { function f() {} } globalThis.x = 1;"));
        assert!(!in_block("{ function f() {} f(); }"));
        assert!(!in_block(
            "function g() { function f() {} f(); } g(); globalThis.x = 1;"
        ));
    }
}
