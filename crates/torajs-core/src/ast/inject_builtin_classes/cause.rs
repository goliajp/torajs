//! §20.5.8.1 — the `options` param every synthesized Error ctor
//! accepts after `message`.
//!
//! `Error`'s ctor hands it to the runtime kernel that runs
//! InstallErrorCause; the NativeError subclasses and the data-carrying
//! ones (AggregateError / SuppressedError) only forward it through
//! `super`.

use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, Param};

/// §20.5.8.1 — the `options` param every Error ctor accepts after
/// `message`, defaulting to `undefined` (`Expr::Ident("undefined")`
/// is how the parser spells the literal, so synthesized code spells
/// it the same way). Typed `any`: the spec accepts any value here and
/// only inspects it when it turns out to be an Object.
pub(super) fn build_options_param(ast: &mut Ast) -> Param {
    let undef = ast.add_expr(Expr::Ident("undefined".to_string()));
    Param {
        name: "__bi_options".to_string(),
        type_ann: Some(kw::any()),
        default: Some(undef),
        is_rest: false,
    }
}
