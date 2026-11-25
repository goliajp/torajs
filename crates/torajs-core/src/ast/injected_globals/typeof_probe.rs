//! `typeof` of a read off the global object through a cast, answered at
//! compile time.
//!
//! `typeof (globalThis as any).CompressionStream` reads the property
//! only to ask its type (§13.5.3), and the read would otherwise bring
//! in the whole injected family for a value nothing uses. Where the
//! program provably leaves the property as the host made it, the site
//! becomes the string the host's value answers; anywhere else the read
//! stays, the injection comes with it and the runtime answers. Neither
//! path answers `"undefined"` for a name the host provides.
//!
//! A direct `globalThis.<name>` is no site: the rewrite of global
//! member reads turns it into the bare name, judged with the bare
//! `typeof <name>`.

use std::collections::HashSet;

use super::super::{Ast, Expr, ExprId};
use super::{GLOBAL, global_reach, strip_as};
use crate::check_type_of_ident::host_names;
use crate::globals_table::probe_typeof;

/// Why a site of a name is left to the runtime.
#[derive(Debug, PartialEq, Eq)]
enum Reason {
    /// the host's value of the name is no fixed kind the table answers
    Unlisted,
    /// the target the program is compiled for has no such global
    Absent,
    /// a script's top-level `var` and function declarations are
    /// properties of the global object
    Script,
    /// a declaration of the program binds `globalThis`
    Bound,
    /// the program spells code made at run time, or Node's `global`
    Dynamic,
    /// some write may change the property
    Written,
    /// the program can reach the global object as a value elsewhere
    Reaches,
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Fold(&'static str),
    Keep(Reason),
}

/// One `typeof` over a member read off `globalThis` with at least one
/// `as` or `!` layer between the operator and the
/// identifier.
struct Site {
    op: ExprId,
    read: ExprId,
    global: ExprId,
    name: String,
}

/// What the whole program says, asked once for every site.
struct Facts {
    script: bool,
    bound: bool,
    dynamic: bool,
    /// the site names some write may change
    written: HashSet<String>,
    reaches: bool,
}

/// Folds each site whose verdict is [`Verdict::Fold`]; true when one
/// was folded. Every node is replaced in place and none is added, so
/// the program's expression count is what it was.
pub(super) fn fold(ast: &mut Ast) -> bool {
    let sites = sites(ast);
    if sites.is_empty() {
        return false;
    }
    let facts = facts(ast, &sites);
    let mut folded = false;
    for s in &sites {
        if let Verdict::Fold(v) = verdict(ast, &s.name, &facts) {
            ast.exprs[s.op.0 as usize] = Expr::String(v.into());
            ast.exprs[s.read.0 as usize] = Expr::String(v.into());
            ast.exprs[s.global.0 as usize] = Expr::Number(0.0);
            folded = true;
        }
    }
    folded
}

fn sites(ast: &Ast) -> Vec<Site> {
    let mut out = Vec::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        let Expr::TypeOf { expr } = e else {
            continue;
        };
        let read = strip_as(ast, *expr);
        let Expr::Member { obj, name } = ast.get_expr(read) else {
            continue;
        };
        let global = strip_as(ast, *obj);
        let cast = read != *expr || global != *obj;
        if cast && matches!(ast.get_expr(global), Expr::Ident(g) if g == GLOBAL) {
            let (op, name) = (ExprId(i as u32), name.clone());
            out.push(Site {
                op,
                read,
                global,
                name,
            });
        }
    }
    out
}

fn facts(ast: &Ast, sites: &[Site]) -> Facts {
    let names: HashSet<&str> = sites.iter().map(|s| s.name.as_str()).collect();
    let mut written = HashSet::new();
    crate::builtin_proto_shadow::written_globals(ast, |n, _| {
        if names.contains(n) {
            written.insert(n.to_string());
        }
    });
    // only a site that folds reads nothing: any other one stays a read,
    // and a read of a property the global object lacks goes up its
    // prototype chain, where a getter gets the object as its receiver
    let profile = host_names::profile(ast);
    let passed: HashSet<ExprId> = (sites.iter())
        .filter(|s| probe_typeof(&s.name).is_some() && host_names::available(&s.name, profile))
        .filter(|s| !written.contains(&s.name))
        .map(|s| s.global)
        .collect();
    Facts {
        script: ast.sloppy_script_goal,
        bound: super::super::globalthis_member::binds_anywhere(ast, GLOBAL),
        dynamic: makes_code(ast),
        reaches: global_reach::reaches_beside(ast, &passed),
        written,
    }
}

fn verdict(ast: &Ast, name: &str, facts: &Facts) -> Verdict {
    let Some(v) = probe_typeof(name) else {
        return Verdict::Keep(Reason::Unlisted);
    };
    let reason = if !host_names::available(name, host_names::profile(ast)) {
        Reason::Absent
    } else if facts.script {
        Reason::Script
    } else if facts.bound {
        Reason::Bound
    } else if facts.dynamic {
        Reason::Dynamic
    } else if facts.written.contains(name) {
        Reason::Written
    } else if facts.reaches {
        Reason::Reaches
    } else {
        return Verdict::Fold(v);
    };
    Verdict::Keep(reason)
}

/// The program spells `eval`, `Function` or Node's `global`. Code made
/// at run time throws an EvalError today, since a program carries no
/// compiler, and `global` is bound to nothing; either could otherwise
/// write the global object where no other judgment here sees it.
fn makes_code(ast: &Ast) -> bool {
    ast.exprs.iter().any(|e| match e {
        Expr::Ident(n) => matches!(n.as_str(), "global" | "eval" | "Function"),
        Expr::New { class_name, .. } => matches!(class_name.as_str(), "Function" | "eval"),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lexer, parser};

    fn parsed(src: &str) -> Ast {
        let tokens = lexer::tokenize(src).expect("lexes");
        parser::parse(src, &tokens).expect("parses")
    }

    fn judged_in(ast: &Ast, name: &str) -> Verdict {
        verdict(ast, name, &facts(ast, &sites(ast)))
    }

    fn judged(src: &str, name: &str) -> Verdict {
        judged_in(&parsed(src), name)
    }

    const PROBE: &str = "console.log(typeof (globalThis as any).fetch);\n";

    #[test]
    fn a_top_level_bare_write_keeps_the_read() {
        let src = format!("fetch = 5 as any;\nconst f: any = fetch;\nconsole.log(f);\n{PROBE}");
        assert_eq!(judged(&src, "fetch"), Verdict::Keep(Reason::Written));
        let src = format!("const f: any = fetch;\nconsole.log(f);\n{PROBE}");
        assert_eq!(judged(&src, "fetch"), Verdict::Fold("function"));
    }

    #[test]
    fn each_reason_keeps_the_read() {
        let probe = "console.log(typeof (globalThis as any).Blob);\n";
        for (head, reason) in [
            ("globalThis.Blob = 1 as any;\n", Reason::Written),
            ("(Blob as any) = 1;\n", Reason::Written),
            ("(globalThis as any).Blob++;\n", Reason::Written),
            ("delete (globalThis as any).Blob;\n", Reason::Written),
            (
                "Object.defineProperty(globalThis, \"Blob\", { value: 1 });\n",
                Reason::Written,
            ),
            ("const g: any = globalThis;\ng.Blob = 1;\n", Reason::Reaches),
            (
                "console.log(globalThis.parseInt(\"7\"));\n",
                Reason::Reaches,
            ),
            ("(global as any).Blob = 1;\n", Reason::Dynamic),
            (
                "const s: string = \"return this\";\nconsole.log(new Function(s)());\n",
                Reason::Dynamic,
            ),
            (
                "function f(globalThis: any) { return globalThis; }\nf(1);\n",
                Reason::Bound,
            ),
        ] {
            let src = format!("{head}{probe}");
            assert_eq!(judged(&src, "Blob"), Verdict::Keep(reason), "{src}");
        }
        let mut ast = parsed(probe);
        assert_eq!(judged_in(&ast, "Blob"), Verdict::Fold("function"));
        ast.sloppy_script_goal = true;
        assert_eq!(judged_in(&ast, "Blob"), Verdict::Keep(Reason::Script));
        let mut ast = parsed(PROBE);
        ast.host_target =
            Some(torajs_target::TargetSpec::lookup("wasm32-unknown-unknown").expect("a triple"));
        assert_eq!(judged_in(&ast, "fetch"), Verdict::Keep(Reason::Absent));
        for name in ["onerror", "performance", "process", "URLSearchParams"] {
            let src = format!("console.log(typeof (globalThis as any).{name});\n");
            assert_eq!(
                judged(&src, name),
                Verdict::Keep(Reason::Unlisted),
                "{name}"
            );
        }
    }

    #[test]
    fn the_fold_set_has_48_names() {
        let names: Vec<&str> = crate::globals_table::names()
            .filter(|n| probe_typeof(n).is_some())
            .collect();
        assert_eq!(names.len(), 48, "{names:?}");
        assert_eq!(probe_typeof("crypto"), Some("object"));
        assert_eq!(probe_typeof("navigator"), Some("object"));
        assert_eq!(probe_typeof("CompressionStream"), Some("function"));
    }

    #[test]
    fn a_cast_or_index_site_folds_and_a_direct_read_does_not() {
        let src = "console.log(typeof (globalThis as any)[\"Blob\"], typeof (globalThis!).File);\n";
        let mut ast = parsed(src);
        let len = ast.exprs.len();
        assert!(fold(&mut ast));
        assert_eq!(ast.exprs.len(), len);
        let left: Vec<&str> = (ast.exprs.iter())
            .filter_map(|e| match e {
                Expr::Member { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(left, ["log"]);
        assert!(!fold(&mut ast));
        // parentheses leave no node, so this is the direct read
        for src in ["typeof globalThis.URL;\n", "typeof (globalThis).URL;\n"] {
            assert!(sites(&parsed(src)).is_empty(), "{src}");
        }
    }

    #[test]
    fn a_folded_program_gets_no_injection() {
        let src = "console.log(typeof (globalThis as any).CompressionStream, typeof (globalThis as any).fetch, typeof (globalThis as any).crypto);\n";
        let mut ast = parsed(src);
        let types = crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        let len = ast.exprs.len();
        super::super::inject_web_globals(&mut ast, types);
        assert_eq!(ast.exprs.len(), len);
        assert!(!ast.fetch_left_free);
    }
}
