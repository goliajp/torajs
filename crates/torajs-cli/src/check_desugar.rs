//! The desugar chain the checker expects to have run, for the tools
//! that check a file without building it: the language server's
//! diagnostics and the types `tr doc` prints for declarations written
//! without one. Import resolution, where there is any, runs before it.

use torajs_core::ast::{self, Ast};
use torajs_core::ast_closure_param_tag;

/// The variable that makes the check abort on a file whose text holds
/// its value. The language server and `tr doc` run the check in a child
/// process so that an abort in it leaves them up; this is how that path
/// is exercised without a file the compiler really aborts on.
const ABORT_ON: &str = "TORAJS_CHECK_ABORT_ON";

fn abort_on_request(ast: &Ast) {
    if let Ok(needle) = std::env::var(ABORT_ON)
        && !needle.is_empty()
        && ast.source.contains(&needle)
    {
        panic!("check aborted on request ({ABORT_ON})");
    }
}

/// Desugars `ast` for the checker. `Err` holds the early errors that
/// stop it, each worded as a diagnostic.
pub(crate) fn desugar_for_check(ast: &mut Ast) -> Result<(), Vec<String>> {
    abort_on_request(ast);
    let types = match ast::resolve_type_decls(ast) {
        Ok(t) => t,
        Err(e) => return Err(vec![format!("parse error: {e}")]),
    };
    // Block/CaseBlock redeclaration early errors on the raw AST.
    ast::early_redecl_errors(ast);
    ast::dedupe_fn_decls(ast);
    ast::flatten_interface_extends(ast);
    if !ast.redecl_parse_errors.is_empty() {
        return Err(ast
            .redecl_parse_errors
            .iter()
            .map(|msg| format!("parse error: {msg}"))
            .collect());
    }
    ast::rewrite_self_reads(ast);
    ast::unwrap_exports(ast);
    ast::raise_dead_class_heritage(ast);
    ast::desugar_using(ast);
    ast::inject_disposable_stack(ast);
    ast::inject_array_from_async(ast);
    ast::inject_promise_finally(ast);
    ast::inject_web_globals(ast, types);
    ast::inject_process(ast);
    ast::hoist_gen_fn_exprs(ast);
    ast::desugar_async_nested_fns(ast);
    ast::inject_async_generator_driver(ast);
    ast::mark_async_ssa_fns(ast);
    ast::desugar_generators(ast);
    ast::desugar_async(ast);
    ast::desugar_builtin_new(ast);
    ast::desugar_regex_syntax_error(ast);
    ast::desugar_promise_try(ast);
    if !ast.regex_parse_errors.is_empty() {
        return Err(ast
            .regex_parse_errors
            .values()
            .map(|msg| format!("parse error: regex literal {msg}"))
            .collect());
    }
    ast::desugar_prototype_call(ast);
    ast::inject_builtin_classes(ast);
    ast::rewrite_class_expr_self_names(ast);
    ast::desugar_classes(ast);
    if !ast.class_errors.is_empty() {
        return Err(ast.class_errors.clone());
    }
    ast::collect_private_touch_fns(ast);
    // §8.6.2 default-param TDZ — after desugar_classes, before materialize.
    ast::desugar_dflt_param_tdz(ast);
    ast::materialize_expr_defaults(ast);
    ast::bind_this_param(ast);
    ast::rewrite_toplevel_this(ast);
    ast::synthesize_fn_constructors(ast);
    // every class factory exists by now, as in a build
    ast::route_non_class_new(ast);
    ast::synthesize_class_globals(ast);
    ast::tag_struct_field_closure_types(ast);
    ast::alias_arrow_arguments(ast);
    ast::lift_arrow_fns(ast);
    ast::infer_anonymous_closure_params(ast);
    ast::promote_this_fn_values(ast);
    ast_closure_param_tag::tag_closure_arg_params(ast);
    ast::synthesize_forwarders(ast);
    ast::synthesize_fn_to_closure_forwarders(ast);
    ast::wrap_escaping_fn_ident_bindings(ast);
    ast::desugar_function_prototype_methods(ast);
    ast::desugar_uninit_let(ast);
    ast::demote_dynamic_spread_method_calls(ast);
    ast::desugar_arguments_object(ast);
    ast::synthesize_script_global_fns(ast);
    ast::rewrite_split_for_i_to_iter(ast);
    ast::escape_analyze_array_literals(ast);
    ast::desugar_implicit_generics(ast);
    ast::apply_default_args(ast);
    ast::apply_builtin_short_args(ast);
    ast::wrap_dynamic_spread_callees(ast);
    ast::apply_rest_args(ast);
    ast::apply_spread_args(ast);
    ast::fold_fromentries(ast);
    ast::synthesize_sig_thunks(ast);
    Ok(())
}
