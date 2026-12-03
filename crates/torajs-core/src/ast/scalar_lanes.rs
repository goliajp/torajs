//! The scalar-replacement lanes of [`super::scalar_census`], run
//! together: `split_length_only`, `trim_length_only`,
//! `regex_match_len_only` and `regex_exec_record`.
//!
//! Every answer a lane gives starts at its producing call, a call of a
//! member spelled `split`, `trim`, `match` or `exec`. A lane whose
//! method no call in the arena spells answers nothing, and is not
//! walked. None of the lanes changes the program, so the lanes that do
//! run read one census of it.

use super::scalar_census::Census;
use super::{Ast, Expr, regex_exec_record, regex_match_len_only};
use super::{split_length_only, trim_length_only};

/// Record each lane's answer on `ast`. Runs at the end of the desugar
/// pipeline, after every pass that could add a use.
pub fn analyze_scalar_lanes(ast: &mut Ast) {
    let Spelled {
        split,
        trim,
        matched,
        exec,
        record_reads,
    } = spelled(ast);
    if !(split || trim || matched || exec) {
        ast.split_length_only_seps.clear();
        ast.trim_length_only_calls.clear();
        ast.regex_match_len_callees.clear();
        ast.regex_exec_record_callees.clear();
        return;
    }
    let census = Census::new(ast);
    let a: &Ast = ast;
    let seps = if split {
        split_length_only::split_length_only_seps(a, &census)
    } else {
        Default::default()
    };
    let trims = if trim {
        trim_length_only::trim_length_only_calls(a, &census)
    } else {
        Default::default()
    };
    let matches = if matched {
        regex_match_len_only::regex_match_len_callees(a, &census)
    } else {
        Default::default()
    };
    // a match result read only the way the match-length lane reads it
    // is that lane's, so the record lane walks for `match` only when
    // some read is one the record alone answers
    let mut execs = if exec || (matched && record_reads) {
        regex_exec_record::regex_exec_record_callees(a, &census)
    } else {
        Default::default()
    };
    if matched {
        regex_exec_record::admit_matches(a, &mut execs, &matches);
    }
    ast.split_length_only_seps = seps;
    ast.trim_length_only_calls = trims;
    ast.regex_match_len_callees = matches;
    ast.regex_exec_record_callees = execs;
}

/// Which lane methods some call's callee spells, and whether the arena
/// reads a member `index` / `input`, or an `x[k]` with a number literal
/// `k` other than as `x[0].length`.
struct Spelled {
    split: bool,
    trim: bool,
    matched: bool,
    exec: bool,
    record_reads: bool,
}

fn spelled(ast: &Ast) -> Spelled {
    let mut out = Spelled {
        split: false,
        trim: false,
        matched: false,
        exec: false,
        record_reads: false,
    };
    let (mut const_index, mut first_len) = (0usize, 0usize);
    for e in &ast.exprs {
        match e {
            Expr::Call { callee, .. } => {
                if let Expr::Member { name, .. } = ast.get_expr(*callee) {
                    match name.as_str() {
                        "split" => out.split = true,
                        "trim" => out.trim = true,
                        "match" => out.matched = true,
                        "exec" => out.exec = true,
                        _ => {}
                    }
                }
            }
            Expr::Member { obj, name } => match name.as_str() {
                "index" | "input" => out.record_reads = true,
                "length" if const_index_of_name(ast, ast.get_expr(*obj)) == Some(0.0) => {
                    first_len += 1;
                }
                _ => {}
            },
            Expr::Index { .. } if const_index_of_name(ast, e).is_some() => const_index += 1,
            _ => {}
        }
    }
    out.record_reads |= const_index > first_len;
    out
}

/// `k` of `x[k]` with `x` a name and `k` a number literal.
fn const_index_of_name(ast: &Ast, e: &Expr) -> Option<f64> {
    let Expr::Index { obj, index } = e else {
        return None;
    };
    match (ast.get_expr(*obj), ast.get_expr(*index)) {
        (Expr::Ident(_) | Expr::UndefSlot(_), Expr::Number(n)) => Some(*n),
        _ => None,
    }
}
