//! A check on the lowered module: a program that can observe a native
//! raise's instance gets a real `ReferenceError` from every runtime
//! raise of one only when the class was injected. The injection decided
//! that from the program as it stood then, so a pass after it that made
//! a raise reachable in a program it judged unable to observe one would
//! leave the raise answering a string. Each call of a ReferenceError
//! raiser therefore needs the class injected, the program judged unable
//! to observe the instance, or the program's own `Error` /
//! `ReferenceError`; with none of them it is a compiler error.
//!
//! What it does not see: a raise the runtime makes from inside one of
//! its own kernels (no call of a raiser in the module), and an
//! observation path the injection's scan misses (the judgement itself
//! is what it trusts).

use crate::ast::Ast;
use crate::ssa::{InstKind, Module};

/// The runtime kernels that raise a ReferenceError.
const RAISERS: [&str; 5] = [
    "__torajs_throw_reference_error",
    "__torajs_throw_reference_error_name",
    "__torajs_throw_reference_error_tdz",
    "__torajs_throw_reference_error_super_delete",
    "__torajs_this_binding_throw",
];

pub(super) fn check(ast: &Ast, module: &Module) {
    let v = &ast.error_class_verdict;
    let own = |n: &str| v.declared.iter().any(|d| d == n);
    if !v.decided
        || !v.observable
        || ast.injected_error_classes.contains("ReferenceError")
        || own("Error")
        || own("ReferenceError")
    {
        return;
    }
    for f in &module.funcs {
        for inst in f.blocks.iter().flat_map(|b| &b.insts) {
            if let InstKind::Call(t, _) = &inst.kind {
                let callee = module.funcs[t.fid().0 as usize].name.as_str();
                if RAISERS.contains(&callee) {
                    panic!(
                        "ssa-lower: `{}` calls `{callee}` in a program that can observe the \
                         instance, but ReferenceError was not injected",
                        f.name.as_str()
                    );
                }
            }
        }
    }
}
