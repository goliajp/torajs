//! The state a parser starts a token stream in.

use crate::ast::Ast;
use crate::lexer::Spanned;
use crate::parser::{Dialect, Parser};

impl<'a> Parser<'a> {
    /// A parser at the start of `tokens`, positioned at a program's top
    /// level: no enclosing class, function or statement, and the
    /// `desugar_id` counter continuing from `desugar_id`. A sub-parse
    /// overrides the position markers it inherits.
    pub(in crate::parser) fn fresh(
        source: &'a str,
        tokens: &'a [Spanned],
        ast: Ast,
        desugar_id: u32,
        (script_goal, dialect): (bool, Dialect),
    ) -> Self {
        Parser {
            source,
            tokens,
            pos: 0,
            type_close_peel: 0,
            type_ann_depth: 0,
            in_arrow_ret_ann: false,
            generic_fn_type_params: Vec::new(),
            keep_literals: false,
            pattern_binds_lexically: true,
            ast,
            desugar_id,
            generator_fns: std::collections::HashMap::new(),
            current_class: None,
            current_class_decl_id: 0,
            class_stack: Vec::new(),
            class_body_stmt_depths: Vec::new(),
            in_instance_field_init: false,
            field_init_classes: std::collections::HashMap::new(),
            in_class_heritage: false,
            in_for_init: false,
            bare_logical: false,
            in_gen_class_method: false,
            gen_recv_minted: false,
            invalid_target_ids: std::collections::HashSet::new(),
            in_async_gen: false,
            in_generator: false,
            in_strict_fn: false,
            pending_async_fn_expr: false,
            static_this_class: None,
            class_member_declare: false,
            super_call_allowed: false,
            super_prop_allowed: false,
            current_class_has_parent: false,
            synth_classes: Vec::new(),
            synth_classes_local: Vec::new(),
            stmt_depth: 0,
            enums: Default::default(),
            class_value_aliases: std::collections::HashMap::new(),
            yield_hoist_buf: Vec::new(),
            dstra_saw_yield: false,
            dstra_deferred_rest_ids: std::collections::HashSet::new(),
            dstra_stepwise_ids: std::collections::HashSet::new(),
            yield_hoist_allowed: true,
            in_formal_params: false,
            await_allowed: true,
            // a program's top level may top-level-await (module goal)
            // but is not an async body, so an `await` in a binding
            // position there is an ordinary Script-goal name for
            // `ast::triage_await_idents` to judge by goal
            await_reserved: false,
            script_goal,
            dialect,
            doc: None,
        }
    }
}
