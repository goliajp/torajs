//! The warnings a round of the check reports.

use crate::ast::Ast;
use crate::check::{Checker, Severity};

/// The warnings of a round: one per undeclared name read, the checker's
/// warning diagnostics, and the errors the S0 gate `admitted`.
pub(super) fn round_warnings(c: &Checker, ast: &Ast, admitted: Vec<String>) -> Vec<String> {
    // A `with` fall-through read is not a diagnostic: see
    // `Ast::with_fallthrough_idents`. The entry stays in
    // `undeclared_reads` so lowering still emits the ReferenceError
    // path for the case where the object does not carry the name.
    let mut hosted: Vec<String> = Vec::new();
    let mut undeclared: Vec<&String> = Vec::new();
    for (eid, n) in &c.undeclared_reads {
        if ast.with_fallthrough_idents.contains(eid) {
            continue;
        }
        // a host global the target lacks, read from JavaScript source
        match crate::check_type_of_ident::host_names::unavailable_warning(n, ast, *eid) {
            Some(w) => hosted.push(w),
            None => undeclared.push(n),
        }
    }
    undeclared.sort();
    undeclared.dedup();
    hosted.sort();
    hosted.dedup();
    let mut warnings: Vec<String> = undeclared
        .into_iter()
        .map(|n| format!("unknown identifier `{n}`"))
        .collect();
    warnings.extend(hosted);
    warnings.extend(
        c.errors
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .map(|d| d.message.clone()),
    );
    // 闸开时把降级掉的诊断带出来,否则一次 admit 过的编译与一次本来就
    // 干净的编译在调用方看来一模一样 —— 探针要分得清这两者。
    warnings.extend(admitted.into_iter().map(|m| format!("[s0-admit] {m}")));
    warnings
}
