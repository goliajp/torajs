//! The other submodules' pass entry points, AST node types and the
//! helpers other passes read from them, re-exported at `ast::` by a glob.

pub use super::apply_args::apply_default_args;
pub use super::apply_args_builtin::apply_builtin_short_args;
pub(crate) use super::apply_args_materialize::{
    VALUE_ENTRY, is_absent_default, value_entry_target,
};
pub use super::apply_args_materialize::{materialize_expr_defaults, split_param_scope};
pub(crate) use super::apply_args_table::{binds_undefined, peel_hidden_params, source_argc};
pub use super::apply_rest_args::apply_rest_args;
pub use super::apply_spread::apply_spread_args;
pub(crate) use super::arguments_object_walkers::{
    body_has_non_length_arguments_touch, fn_decl_reads_arguments,
};
pub use super::arrow_arguments_alias::alias_arrow_arguments;
pub(crate) use super::build_factory::build_factory_body;
pub use super::builtin_global_assign::demote_assigned_builtin_globals;
pub use super::class_globals::{
    CLASS_PROLOGUE_FN, class_display_name, is_class_prologue, rewrite_class_expr_self_names,
    synthesize_class_globals,
};
pub(crate) use super::class_globals_shadow::rewrite_class_expr_self_names_in;
pub use super::class_heritage_tdz::raise_dead_class_heritage;
pub use super::class_private_touch::collect_private_touch_fns;
pub(crate) use super::clone_body_tables::carry_pairs;
pub(crate) use super::closure_capture_anns::{SiteAnns, collect_closure_capture_anns};
pub(crate) use super::closure_capture_anns_outer::collect_outer_binds;
pub use super::closure_tdz_flag::flag_closure_tdz;
pub use super::const_write_throw::rewrite_const_writes_in_functions;
pub(crate) use super::control_flow::body_always_terminates;
pub(crate) use super::control_flow_never::{Completion, body_never_completes, list_completion};
pub use super::dedupe_fn_decls::dedupe_fn_decls;
pub use super::delete_arr_widen::widen_deleted_array_bindings;
pub use super::delete_bare_name::triage_delete_bare_names;
pub(crate) use super::desugar_with::{WITH_OBJ_FN, WITH_OBJ_PREFIX};
pub use super::desugar_with::{WithReject, desugar_with};
pub(crate) use super::early_label_errors::lib_label_errors;
pub use super::early_label_errors::{early_label_errors, early_label_errors_in};
pub use super::enum_fold::{ENUM_CONST_ANN, ENUM_MERGE_ANN, ENUM_OBJECT_ANN, desugar_enums};
pub use super::escape_analyze::escape_analyze_array_literals;
pub use super::export_names::triage_duplicate_exports;
pub use super::expr::{BinOp, Expr, ExprId, Param, UnaryOp};
pub use super::fn_constructor::synthesize_fn_constructors;
pub use super::fn_ident_binding_wrap::{escaping_fn_aliases, wrap_escaping_fn_ident_bindings};
pub use super::fn_proto_recv_alias::canonicalize_fn_proto_receivers;
pub use super::fn_shadowed_new::mark_fn_shadowed_new;
pub use super::fndecl_rebound::widen_rebound_fn_decls;
pub use super::fnexpr_bind_this::{
    normalize_function_bind_call, promote_bind_receiver_this, register_bind_receiver_recv_fns,
};
pub use super::fnexpr_this_default::bind_fnexpr_this_default;
pub use super::fnexpr_this_unclaimed::unclaimed_fnexpr_this;
pub use super::fold_fromentries::fold_fromentries;
pub(crate) use super::forwarder_synth::{
    ShellFace, is_shell, shell_names, shell_target, synth_forwarder_decl,
};
pub use super::forwarders::synthesize_forwarders;
pub(crate) use super::forwarders::{push_gen_argv_spread, split_gen_argv_tail};
pub use super::forwarders_object::{
    synthesize_fn_to_closure_forwarders, tag_struct_field_closure_types,
};
pub(crate) use super::free_vars::is_global_name as free_vars_is_global_name;
pub(crate) use super::free_vars::{
    foreign_ref_sites, free_idents_of_stmt, top_ref_frames, top_ref_sites,
};
pub use super::gen_fn_expr::{
    GenEnvInfo, GenFnExprInfo, GenFnExprKind, gen_env_methods_by_wrapper,
};
pub use super::globalthis_member::{
    builtin_shadow::rename_builtin_shadows, desugar_globalthis_members,
    self_global::rewrite_self_reads,
};
pub use super::goal_triage::{
    triage_annexb_fn_decls, triage_annexb_forin_init, triage_await_idents, triage_duplicate_params,
    triage_strict_reserved_idents, triage_yield_idents,
};
pub use super::hof_len_shrink::{HofLenShrinks, collect_hof_len_shrinks};
pub use super::hoist_gen_fn_exprs::hoist_gen_fn_exprs;
pub(crate) use super::hoist_gen_fn_exprs_self_write::rewrite_const_loop_writes;
pub(crate) use super::implicit_generics_infer::{
    AstExprsView, binds_to_params, infer_expr_ann_with, infer_return_ann, infer_return_ann_seeded,
};
pub(crate) use super::implicit_generics_value_return::body_has_value_return;
pub use super::infer_closure_params::infer_anonymous_closure_params;
pub use super::inject_array_from_async::inject_array_from_async;
pub use super::inject_builtin_classes::{
    ErrorClassVerdict, error_hierarchy, inject_builtin_classes, references_error_class,
    unclaimed_error_class_references,
};
pub(crate) use super::inject_builtin_classes::{class_reaches_error, names_error_class};
pub use super::inject_disposable_stack::inject_disposable_stack;
pub use super::inject_promise_finally::inject_promise_finally;
pub use super::injected_globals::inject_web_globals;
pub use super::interface_extends::flatten_interface_extends;
pub use super::jsx::{
    JsxAttr, JsxAttrValue, JsxChild, JsxConfig, JsxElement, JsxName, JsxOrigin, JsxRuntime, JsxStr,
    clean_jsx_text, collect_jsx_pragmas, decode_jsx, desugar_jsx,
};
pub use super::legacy_octal_sites::{record_legacy_octal_sites, triage_legacy_octal};
pub use super::let_owned_elems::analyze_let_owned_elems;
pub use super::lift_arrow_fns::lift_arrow_fns;
pub(crate) use super::lift_arrow_fns::{
    default_init_for_field, default_init_for_type, is_fn_arr_ann, is_fn_like_ann,
    method_owner_is_in_chain, retag_field_fn_ann, rewrite_this_in_ann,
};
pub use super::module_ns_members::desugar_module_ns_members;
pub use super::module_passes::{
    inject_process, lower_builtin_wrapper_calls, rename_user_main, unwrap_exports,
};
pub(crate) use super::named_eval::collect_named_eval_positions;
pub use super::namedfn_this_value::promote_this_fn_values;
pub use super::nested_fns::desugar_nested_fns;
pub use super::nested_fns_capture::desugar_capturing_nested_fns;
pub(crate) use super::nested_fns_idents::rename_fn_self_refs;
pub use super::new_target_param::{bind_new_target_param, synthesize_new_target_ctor_faces};
pub use super::ns_alias::desugar_ns_alias_members;
pub(crate) use super::ns_alias::walk_stmts;
pub use super::ns_tdz_flag::{
    NS_INIT_FLAG_PREFIX, flag_dyn_init_tdz, flag_ns_tdz, is_dyn_init_raise_fn,
};
pub use super::number_template_sites::number_template_sites;
pub use super::optchain_call::{desugar_optchain_calls, distribute_spelled_callees};
pub use super::promise_then_store_widen::widen_promise_then_store_bindings;
pub use super::prop_key::{
    GenericStructDecls, PropKey, literal_prop_key, number_prop_key, own_key_order,
};
pub use super::prop_key_mangle::{mangle_key, unmangle_key};
pub use super::prototype_call::desugar_prototype_call;
pub use super::readonly_globals::{
    resolve_readonly_global_writes, resolve_readonly_ns_prop_writes,
};
pub(crate) use super::regex_bound_name::{toplevel_regex_init, toplevel_regex_literal};
pub use super::regex_replace_inline::analyze_regex_replace_inline;
pub use super::regex_result_props::analyze_regex_result_props;
pub use super::reparent_census::census_program_reparents;
pub(crate) use super::scalar_alias_spell::canonical_unions;
pub use super::scalar_lanes::analyze_owned_elems_and_scalar_lanes;
pub use super::scoped_type_decls::{resolve_type_decls, stream_names::StreamTypeNames};
pub use super::script_global_fns::{
    mint_script_global_receiver_shells, synthesize_script_global_fns,
};
pub use super::sfi_pass::rewrite_split_for_i_to_iter;
pub use super::sig_thunk::synthesize_sig_thunks;
pub use super::sloppy_implicit_globals::synthesize_sloppy_implicit_globals;
pub use super::source_dunder_idents::{is_synthesized_dunder, record_source_spellings};
pub use super::spread_callee_wrap::wrap_dynamic_spread_callees;
pub use super::spread_method_demote::demote_dynamic_spread_method_calls;
pub use super::stmt::{ExportStar, Stmt, SwitchCase};
pub(crate) use super::stmt::{GEN_ARGV_PARAM, GEN_METHOD_PREFIX, GEN_RECV_PARAM};
pub use super::stmt_class::{
    AccessorKind, ClassCtor, ClassMethod, StaticField, StaticInit, Visibility,
};
pub use super::stmt_flat::{stmts_flat, toplevel_binds, toplevel_stmts_flat};
pub use super::tdz_reads::mark_tdz_reads;
pub use super::this_param::bind_this_param;
pub use super::toplevel_this::rewrite_toplevel_this;
pub use super::uncallable_builtins::resolve_uncallable_builtin_calls;
pub use super::uninit_let::desugar_uninit_let;
pub use super::var_hoist::{ScriptGlobalVar, desugar_var_hoist, keeps_type_early};
pub use super::vtable_slot::{
    hierarchy_root, join_vtable_slot_params, join_vtable_slot_returns, move_disagreeing_defaults,
};
pub use super::with_object_widen::widen_with_object_bindings;
pub use super::{
    arguments_object::desugar_arguments_object, objlit_nominal_settle::collect_argv_slots,
};
