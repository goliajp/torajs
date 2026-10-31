//! Thin public wrappers over desugar passes that live in sibling
//! modules, kept on the `ast` surface for `torajs-cli` callers.

use super::*;

/// Thin wrapper preserving the `ast::desugar_builtin_new` public
/// surface for `torajs-cli` callers; body moved into
/// `ast_desugar_builtin_new` sibling (chunk 139).
pub fn desugar_builtin_new(ast: &mut Ast) {
    crate::ast_desugar_builtin_new::run(ast);
}

/// Thin wrapper preserving the `ast::desugar_function_prototype_methods`
/// public surface for `torajs-cli` callers (main / lsp / repl /
/// cmd_build); body moved into `ast_desugar_function_prototype_methods`
/// sibling (chunk 138).
pub fn desugar_function_prototype_methods(ast: &mut Ast) {
    crate::ast_desugar_function_prototype_methods::run(ast);
}

/// Thin wrapper preserving the `ast::desugar_implicit_generics`
/// public surface for `torajs-cli` callers; body moved into
/// `ast_desugar_implicit_generics` sibling (chunk 140).
pub fn desugar_implicit_generics(ast: &mut Ast) {
    crate::ast_desugar_implicit_generics::run(ast);
}

/// RFC 20260724-regex-literal-syntax-error — chunk 1 wrapper.
/// Rewrites top-level `let r = /malformed/` into
/// `throw new SyntaxError(...)`. See sibling module for scope.
pub fn desugar_regex_syntax_error(ast: &mut Ast) {
    crate::ast_desugar_regex_syntax_error::run(ast);
}

/// ES2025 `Promise.try` — rewrites `Promise.try(f, ...args)` into an
/// immediately-invoked try/catch arrow over the resolve/reject
/// statics. See sibling module for the shape and ordering contract.
pub fn desugar_promise_try(ast: &mut Ast) {
    crate::ast_desugar_promise_try::run(ast);
}

/// §8.6.2 default-parameter TDZ — rewrites a default that bare-reads
/// its own or a later parameter into a throwing IIFE (ReferenceError
/// at call time). See sibling module for scope and ordering.
pub fn desugar_dflt_param_tdz(ast: &mut Ast) {
    super::dflt_param_tdz::run(ast);
}

/// Block / switch-CaseBlock redeclaration early errors — must run on
/// the RAW post-parse AST (before generator / async / var-hoist
/// desugars move one side of a conflict away). See sibling module.
pub fn early_redecl_errors(ast: &mut Ast) {
    crate::ast_early_redecl::run(ast);
}
