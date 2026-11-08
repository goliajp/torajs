//! `Stmt::ForOfSplitIter { var_name, parent, sep, body }` typecheck
//! pulled out of [`crate::check::Checker::check_stmt`]'s
//! `Stmt::ForOfSplitIter` arm as chunk-105 of the check_stmt decomp.
//! 8th check_stmt sibling.
//!
//! P-iter — `parent` and `sep` must both be strings; `var_name`
//! binds a `Substr`-shaped String borrow per iteration. The walker:
//!
//! 1. Typecheck parent — a String, or the loop is asked back as
//!    written (the driver's next round leaves it unrewritten).
//! 2. Typecheck sep — must be String.
//! 3. Push fresh scope; declare `var_name: String` (const,
//!    non-moved, non-borrowed).
//! 4. check_stmt body.
//! 5. Pop scope.

use std::collections::HashMap;

use crate::ast::{Ast, ExprId, Stmt};
use crate::check::{Checker, DiagPush, LocalInfo, Type};

pub(crate) fn check(
    checker: &mut Checker,
    ast: &Ast,
    var_name: &str,
    parent: ExprId,
    sep: ExprId,
    body: &Stmt,
) {
    checker.enter_loop(ast, &[], body);
    // a receiver of another type is not split here: the loop is asked
    // back as written (`sfi_safe::split_loop_request`), and this round,
    // which the driver discards, reads its parts as `any`. A request
    // this round was already compiled with, or none at all (a receiver
    // with no source range), means the loop was rewritten anyway, and
    // its iterator would read the receiver as a string.
    let part = match checker.type_of(ast, parent) {
        Ok(Type::String) => Type::String,
        Ok(other) => match crate::ast::sfi_safe::split_loop_request(ast, parent) {
            Some(key) if !ast.recompile_requests.contains(&key) => {
                checker.recompile_requests.insert(key);
                Type::Any
            }
            _ => {
                let msg = format!("for-of split parent must be string, got {other:?}");
                checker.errors.push_err(msg);
                Type::String
            }
        },
        Err(e) => {
            checker.errors.push_err(e);
            Type::String
        }
    };
    match checker.type_of(ast, sep) {
        Ok(Type::String) => {}
        Ok(other) => checker.errors.push_err(format!(
            "for-of split separator must be string, got {other:?}"
        )),
        Err(e) => checker.errors.push_err(e),
    }
    checker.scopes.push(HashMap::new());
    let _ = checker.declare(
        var_name.to_string(),
        LocalInfo {
            mutable: false,
            ..LocalInfo::plain(part)
        },
    );
    checker.check_stmt(ast, body);
    checker.scopes.pop();
}
