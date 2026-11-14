//! The `performance` object (W3C High Resolution Time §4, the
//! `Performance` interface) read as a value.
//!
//! `performance.now()` and `performance.timeOrigin` lower straight to
//! runtime calls (`ssa_lower_intrinsics_date/perf.rs`) and need no
//! object, and `typeof performance` is the global name table's answer.
//! Every other read of the global `performance` (an alias, an argument,
//! `performance.toJSON()`, `String(performance)`, a member read through
//! `globalThis`) reads an object this pass injects instead: a class
//! whose `now()` and `timeOrigin` are those same two runtime calls,
//! whose `toJSON()` answers `{ timeOrigin }` (the interface's only
//! attribute; bun adds a `timing` member, Node `nodeTiming` and
//! `eventLoopUtilization`), and whose tag is `[object Performance]`.
//! The tag is a class getter, not WebIDL's data property, for the
//! reason `inject_navigator` gives.
//!
//! A program with no such read is left exactly as it was. A program
//! that declares its own `performance` keeps it wherever that
//! declaration is in scope; one that writes the name, or spells one of
//! the two names this pass declares, is left as it was.

use std::collections::HashSet;

use super::super::globalthis_member::binds_anywhere;
use super::super::globalthis_member::self_global::free_reads;
use super::super::{Ast, Expr, ExprId};

pub(super) mod timing;

pub(super) const NAME: &str = "performance";
const VALUE: &str = "__performance_value";
const CLASS: &str = "__Performance";
const GLOBAL: &str = "globalThis";

const SRC: &str = r#"
class __Performance {
  now(): number {
    return performance.now();
  }
  get timeOrigin(): number {
    return performance.timeOrigin;
  }
  toJSON(): { timeOrigin: number } {
    return { timeOrigin: performance.timeOrigin };
  }
  get [Symbol.toStringTag](): string {
    return "Performance";
  }
$TIMING}
const __performance_value: __Performance = new __Performance();
"#;

/// Run only for a program that spells `performance` or one of the
/// entry classes (the entry scan of `injected_globals`). Answers whether
/// the User Timing part was injected, which throws through the
/// DOMException factory and clones through `structuredClone`.
#[inline(never)]
pub(super) fn inject(ast: &mut Ast) -> bool {
    if [VALUE, CLASS]
        .iter()
        .any(|n| ast.source_dunder_idents.contains(*n))
    {
        return false;
    }
    let reads = value_reads(ast);
    let timing = timing::wanted(ast, !reads.is_empty());
    if reads.is_empty() && timing.is_none() {
        return false;
    }
    // asked before the rewrite, which drops `globalThis` member reads
    let src = match &timing {
        Some(t) => t.source(ast, SRC),
        None => SRC.replace("$TIMING", ""),
    };
    let src = if reads.is_empty() {
        src
    } else {
        super::with_global_property_as(ast, &src, NAME, VALUE)
    };
    for e in reads {
        if let Expr::Member { obj, .. } = *ast.get_expr(e) {
            // the receiver is no longer read; it must not look like a use
            // of the global object to a later arena scan
            ast.exprs[obj.0 as usize] = Expr::Ident(VALUE.to_string());
        }
        ast.exprs[e.0 as usize] = Expr::Ident(VALUE.to_string());
    }
    super::parse_in_front(ast, &src, NAME);
    timing.is_some()
}

/// The reads of the global `performance` the runtime calls do not
/// answer: a free read other than the receiver of `.now()` /
/// `.timeOrigin` or the operand of `typeof`, and a `globalThis.performance`
/// read.
fn value_reads(ast: &mut Ast) -> Vec<ExprId> {
    let free = free_reads(ast, NAME);
    let mut native: HashSet<ExprId> = HashSet::new();
    let mut written: HashSet<ExprId> = HashSet::new();
    let mut callees: HashSet<ExprId> = HashSet::new();
    for e in &ast.exprs {
        match e {
            Expr::TypeOf { expr } => {
                native.insert(*expr);
            }
            Expr::Call { callee, .. } => {
                callees.insert(*callee);
            }
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
                written.insert(*target);
            }
            Expr::Delete { expr } => {
                written.insert(*expr);
            }
            _ => {}
        }
    }
    let mut through_global = Vec::new();
    let global_free = !binds_anywhere(ast, GLOBAL);
    for (i, e) in ast.exprs.iter().enumerate() {
        let eid = ExprId(i as u32);
        let Expr::Member { obj, name } = e else {
            continue;
        };
        let native_member = match name.as_str() {
            "now" => callees.contains(&eid),
            "timeOrigin" => !written.contains(&eid),
            _ => false,
        };
        if native_member && free.contains(obj) {
            native.insert(*obj);
        }
        if name == NAME
            && global_free
            && !written.contains(&eid)
            && matches!(ast.get_expr(*obj), Expr::Ident(g) if g == GLOBAL)
        {
            through_global.push(eid);
        }
    }
    (free.into_iter())
        .filter(|e| !native.contains(e))
        .chain(through_global)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{VALUE, inject};
    use crate::ast::{Ast, Expr, toplevel_binds};
    use crate::{lexer, parser};

    /// (whether the object was injected, reads of the object)
    fn injected(src: &str) -> (bool, usize) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        let program = ast.exprs.len();
        inject(&mut ast);
        let reads = (ast.exprs[..program].iter())
            .filter(|e| matches!(e, Expr::Ident(n) if n == VALUE))
            .count();
        (toplevel_binds(&ast, VALUE), reads)
    }

    #[test]
    fn the_runtime_calls_need_no_object() {
        let src = "console.log(performance.now(), performance.timeOrigin, typeof performance);\n";
        assert_eq!(injected(src), (false, 0));
        assert_eq!(injected("console.log(1);\n"), (false, 0));
    }

    #[test]
    fn a_value_read_reads_the_object() {
        assert_eq!(
            injected("const p = performance;\nconsole.log(p.now());\n"),
            (true, 1)
        );
        assert_eq!(injected("console.log(performance.toJSON());\n"), (true, 1));
        // the member read and its dropped receiver
        assert_eq!(
            injected("console.log(globalThis.performance.now());\n"),
            (true, 2)
        );
    }

    /// Whether the program gets the entry class declared as `class`.
    fn timed_as(src: &str, class: &str) -> bool {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        inject(&mut ast);
        toplevel_binds(&ast, class)
    }

    fn timed(src: &str) -> bool {
        timed_as(src, "PerformanceMark")
    }

    #[test]
    fn user_timing_comes_with_a_member_or_a_class_name() {
        assert!(timed("performance.mark(\"a\");\n"));
        assert!(timed("console.log(new PerformanceMark(\"a\").name);\n"));
        assert!(!timed("const p = performance;\nconsole.log(p.now());\n"));
        assert!(!timed("console.log(performance.now());\n"));
        let own = "class PerformanceMark {}\nperformance.mark(\"a\");\n";
        assert!(timed_as(own, "__PerformanceMark"));
    }

    #[test]
    fn a_declaration_of_its_own_keeps_it() {
        let own = "const performance = { toJSON: () => 1 };\nconsole.log(performance.toJSON());\n";
        assert_eq!(injected(own), (false, 0));
        let local = "function f(performance: number) { return performance; }\nconsole.log(f(1));\n";
        assert_eq!(injected(local), (false, 0));
    }
}
