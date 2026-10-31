//! A return type the program wrote on a closure the widened clone
//! builds.
//!
//! The widened call answers what its body hands back from a widened
//! parameter as passed, not as the declared return converts it
//! (`check_type_of_call::any_widen_ret`). A closure in that body
//! whose parameters reset or whose captures are tainted is in the
//! same place: `xs.map((x): number => x)` hands each element back,
//! and keeping `number` would convert `"a"` to NaN on the way out.
//! The same static return sniff settles it: re-run with the reset
//! parameters left unnamed, a return it still names as the written
//! type keeps that type (`(x): number => x * 2`, a Number or a throw
//! whatever `x` is); any other return answers `any`. Unnamed rather
//! than `any`: the sniff declines every arithmetic on an `any`
//! operand, since two of them may both be BigInts.

use std::collections::HashMap;

use crate::ast::{Ast, Param, Stmt};

/// Whether the written return `written` of a closure with `params`
/// and `body` still holds once the positions `reset` bind as passed.
pub(super) fn kept(
    ast: &Ast,
    params: &[Param],
    reset: &[usize],
    body: &[Stmt],
    written: &str,
) -> bool {
    let mut params = params.to_vec();
    for &j in reset {
        if let Some(p) = params.get_mut(j) {
            p.type_ann = None;
        }
    }
    crate::ast::infer_return_ann(&ast.exprs, body, &params, &HashMap::new())
        .is_some_and(|ann| ann == written)
}
