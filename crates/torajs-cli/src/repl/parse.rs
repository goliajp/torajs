//! Whether a chunk of REPL input is a complete program, one the
//! user is still typing, or wrong.

use torajs_core::{ast, check, lexer, parser};

pub(super) enum ParseOutcome {
    Ok,
    Incomplete,
    Error(String),
}

/// The chunk's AST, or why there is none yet.
fn parse_src(src: &str) -> Result<ast::Ast, ParseOutcome> {
    let tokens = lexer::tokenize(src).map_err(|e| ParseOutcome::Error(format!("lex: {e}")))?;
    parser::parse(src, &tokens).map_err(|e| {
        if looks_like_unfinished(&e) {
            ParseOutcome::Incomplete
        } else {
            ParseOutcome::Error(format!("parse: {e}"))
        }
    })
}

pub(super) fn parse_check(src: &str) -> ParseOutcome {
    let mut a = match parse_src(src) {
        Ok(a) => a,
        Err(outcome) => return outcome,
    };
    a.source = src.to_string();
    a.warm_newline_cache();
    let types = match ast::resolve_type_decls(&mut a) {
        Ok(t) => t,
        Err(e) => return ParseOutcome::Error(format!("parse: {e}")),
    };
    ast::split_param_scope(&mut a);
    ast::rewrite_self_reads(&mut a);
    ast::rename_builtin_shadows(&mut a);
    ast::census_program_reparents(&mut a);
    ast::raise_dead_class_heritage(&mut a);
    ast::desugar_using(&mut a);
    ast::inject_disposable_stack(&mut a);
    ast::inject_array_from_async(&mut a);
    ast::inject_promise_finally(&mut a);
    ast::inject_web_globals(&mut a, types);
    ast::inject_process(&mut a);
    ast::inject_builtin_classes(&mut a);
    ast::rewrite_class_expr_self_names(&mut a);
    ast::desugar_classes(&mut a);
    if let Some(msg) = a.class_errors.first() {
        return ParseOutcome::Error(msg.clone());
    }
    ast::collect_private_touch_fns(&mut a);
    ast::materialize_expr_defaults(&mut a);
    ast::bind_this_param(&mut a);
    ast::rewrite_toplevel_this(&mut a);
    ast::synthesize_fn_constructors(&mut a);
    // See cmd_build: every factory exists by now (S-NEW 刀 4).
    ast::route_non_class_new(&mut a);
    ast::synthesize_class_globals(&mut a);
    ast::tag_struct_field_closure_types(&mut a);
    ast::alias_arrow_arguments(&mut a);
    ast::lift_arrow_fns(&mut a);
    ast::promote_this_fn_values(&mut a);
    ast::synthesize_forwarders(&mut a);
    ast::synthesize_fn_to_closure_forwarders(&mut a);
    ast::wrap_escaping_fn_ident_bindings(&mut a);
    ast::desugar_function_prototype_methods(&mut a);
    ast::desugar_uninit_let(&mut a);
    ast::synthesize_sig_thunks(&mut a);
    if let Err(e) = check::check(&a) {
        return ParseOutcome::Error(format!("type: {e}"));
    }
    ParseOutcome::Ok
}

fn looks_like_unfinished(err: &str) -> bool {
    let needle = err.to_ascii_lowercase();
    needle.contains("unexpected eof")
        || needle.contains("expected `}`")
        || needle.contains("expected `)`")
        || needle.contains("expected `]`")
        || needle.contains("expected `;`")
        || needle.contains("expected expression")
        || needle.contains("got eof")
}

#[cfg(test)]
mod tests {
    use super::{ParseOutcome, parse_check};

    #[test]
    fn a_stream_class_named_only_in_a_type_position_checks() {
        let src = "let t: TransformStream | null = null;\nconsole.log(t === null);\n";
        match parse_check(src) {
            ParseOutcome::Ok => {}
            ParseOutcome::Incomplete => panic!("incomplete"),
            ParseOutcome::Error(e) => panic!("{e}"),
        }
    }
}
