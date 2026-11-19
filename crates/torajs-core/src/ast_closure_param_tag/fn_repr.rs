//! A shadow answer to "is this function value a bare code address or a
//! closure cell", computed from one scope resolution, one definition of
//! the value-passthrough operators and one value classification, so it
//! can be compared slot by slot with the answers the passes give today.
//!
//! Measurement only: nothing here writes the AST or the SSA. It runs
//! when `TORAJS_FNREPR_STATS` is set and prints tab-separated `fnrepr`
//! lines on stderr; with the variable unset every entry point returns
//! after one cached flag read. The m3 sibling is the exception: the
//! closure collector reads which methods a member call reaches from it.
//!
//! Identity is per declaration, never per name: a let is (function,
//! name, initializer), a parameter (function, index), a return the
//! function. Slots that exchange values are one class; a class holds a
//! closure cell when a closure literal, an element read or a value
//! sink that only takes cells reaches it, is unknown when a value of
//! unknown shape reaches it, and is a bare code address otherwise.

mod escape;
mod flow;
mod graph;
pub(crate) mod m3;
mod report;
mod scopes;
pub(crate) mod today;
mod value;
pub(crate) mod why;

use crate::ast::Ast;
use crate::ast::type_ann::fnsig::{has_rest, is_bare_fn, is_cls};
use std::sync::OnceLock;

/// Whether `TORAJS_FNREPR_STATS` is set; read once per process.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("TORAJS_FNREPR_STATS").is_some())
}

/// Solve the program as it reaches the closure-param tag pass and print
/// one line per function-typed slot.
pub(crate) fn shadow(ast: &Ast) {
    if !on() {
        return;
    }
    why::step(ast, "start");
    let resolved = scopes::resolve(ast);
    let solved = flow::solve(ast, &resolved);
    report::print(ast, solved);
}

/// Print one `fnrepr` record: the fields joined by tabs, with tabs and
/// line breaks inside a field folded to spaces.
pub(crate) fn emit(fields: &[&str]) {
    let clean: Vec<String> = fields
        .iter()
        .map(|f| f.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    eprintln!("fnrepr\t{}", clean.join("\t"));
}

/// How a function-typed annotation lowers: `Some(false)` for the bare
/// code address (`__fn(`), `Some(true)` for the closure cell (`__cls(`),
/// with a nullish wrapper looked through; `None` for anything else.
pub(crate) fn ann_repr(ann: Option<&str>) -> Option<bool> {
    let t = ann?.trim_start();
    let t = crate::ast::type_ann::nullish::nullish_marker(t).map_or(t, |(_, r)| r);
    if crate::ast::is_fn_arr_ann(t) || has_rest(t) {
        None
    } else if is_cls(t) {
        Some(true)
    } else if is_bare_fn(t) || crate::ast_collect_fn_closure_init::is_fn_slot_ann(t) {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::graph::Slot;
    use crate::lexer::tokenize;
    use crate::parser::parse;

    /// The shadow answer for the parameter `i` of `f` in `src`.
    fn param_answer(src: &str, f: &str, i: usize) -> char {
        let toks = tokenize(src).expect("lex");
        let mut ast = parse(src, &toks).expect("parse");
        crate::ast::resolve_type_decls(&mut ast).expect("type decls");
        crate::ast::desugar_capturing_nested_fns(&mut ast);
        crate::ast::desugar_nested_fns(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        let resolved = super::scopes::resolve(&ast);
        let mut solved = super::flow::solve(&ast, &resolved);
        let id = solved.g.slot(&Slot::Param { f: f.into(), i });
        solved.g.facts(id).answer()
    }

    const PRE: &str = "type F = (x: number) => number;\n\
                       function inc(x: number): number { return x + 1; }\n";

    #[test]
    fn named_functions_alone_keep_the_bare_address() {
        let src = format!("{PRE}function run(f: F): number {{ return f(1); }}\nrun(inc);\n");
        assert_eq!(param_answer(&src, "run", 0), 'F');
    }

    #[test]
    fn a_closure_through_a_local_reaches_the_param() {
        let src = format!(
            "{PRE}function run(f: F): number {{ return f(1); }}\n\
             function main(t: number) {{ const h: F = (0, (x: number) => x * t); return run(h); }}\n"
        );
        assert_eq!(param_answer(&src, "run", 0), 'C');
    }

    #[test]
    fn a_name_shadowed_in_another_function_stays_apart() {
        let src = format!(
            "{PRE}function run(f: F): number {{ return f(1); }}\n\
             function other(t: number) {{ const inc = (x: number) => x * t; return inc(1); }}\n\
             run(inc);\n"
        );
        assert_eq!(param_answer(&src, "run", 0), 'F');
    }

    #[test]
    fn null_and_undefined_leave_a_param_bare() {
        let src = format!(
            "{PRE}function run(f: F | null): number {{ return f ? f(1) : 0; }}\n\
             run(null);\nrun(undefined);\nrun(inc);\n"
        );
        assert_eq!(param_answer(&src, "run", 0), 'F');
    }

    #[test]
    fn a_param_stored_into_the_heap_takes_cells() {
        let src = format!("{PRE}function keep(f: F, xs: F[]) {{ xs.push(f); }}\nkeep(inc, []);\n");
        assert_eq!(param_answer(&src, "keep", 0), 'C');
    }
}
