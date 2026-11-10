//! Pass 0 of `lower_inner`: the four intrinsic-declare batches.

use crate::ssa::id_hash::HashMap;

use crate::ssa::{FuncId, Module};

/// M2.A fix — lifted closures (`__closure_N`) must lower in REVERSE
/// append order so each closure's CONSTRUCTION site (in its enclosing
/// fn / outer closure) runs before its BODY (which reads
/// `closure_captures` populated by the construction). Without this
/// reorder, nested capturing closures crashed: __closure_0 (innermost)
/// is appended first by lift_arrow_fns and would lower first, but its
/// captures are populated by __closure_1 (outer)'s body lowering.
///
/// Pass 0 — the four intrinsic-declare batches (A/B/C/D aggregator
/// siblings). Split 2026-07-03 (fn-debt decomp); bodies verbatim.
pub(super) fn declare_intrinsic_batches(
    module: &mut Module,
    fn_table: &mut HashMap<String, FuncId>,
    ast: &crate::ast::Ast,
) -> (
    crate::ssa_lower_intrinsics_init_a::InitA,
    crate::ssa_lower_intrinsics_init_b::InitB,
    crate::ssa_lower_intrinsics_init_c::InitC,
    crate::ssa_lower_intrinsics_init_d::InitD,
) {
    // Pass 0 batch A — print / obj_capture / arr / str_a / num / str_b
    // (6 sub-systems, 76 FuncIds) declare via aggregator in
    // [`crate::ssa_lower_intrinsics_init_a`] (chunk-323 of the
    // ssa_lower.rs god-file + lower_inner god-fn decomp). The
    // `init_a.<group>.<field>` references appear directly in the
    // `Intrinsics { ... }` literal below; no local *_id vars are
    // needed because nothing between here and the literal reads them.
    // the batches declare about a thousand names: room for them up front
    // rather than a rehash at every doubling on the way
    fn_table.reserve(1 << 10);
    module.funcs.reserve(1 << 10);
    let init_a = crate::ssa_lower_intrinsics_init_a::declare(module, fn_table);
    // Pass 0 batch B — regex / date / fs / process / arr_any / object
    // (6 sub-systems, 121 FuncIds) declare via aggregator in
    // [`crate::ssa_lower_intrinsics_init_b`] (chunk-324 RFC continuation).
    let init_b = crate::ssa_lower_intrinsics_init_b::declare(module, fn_table);
    // Pass 0 batch C — any_substrate / print_freeze / bigint / weak /
    // map_set / runtime_misc (6 sub-systems, 123 FuncIds) declare via
    // aggregator in [`crate::ssa_lower_intrinsics_init_c`] (chunk-325
    // RFC continuation). Sibling also folds in the `gc` alias insert
    // and the `main_exit` / `process_on` declares that immediately
    // followed runtime_misc in the original Pass 0.
    let init_c = crate::ssa_lower_intrinsics_init_c::declare(module, fn_table);
    // a module binding spelled `gc` is the program's own value: its
    // reads and member reads must not resolve to the collector alias
    if crate::ast::toplevel_binds(ast, "gc") {
        fn_table.remove("gc");
    }
    // Pass 0 batch D — promise / substr / substr_trim_into /
    // arr_str_etc / str_extra / math / json_misc / throw (8
    // sub-systems, 170 FuncIds) declare via aggregator in
    // [`crate::ssa_lower_intrinsics_init_d`] (chunk-326 RFC final
    // batch). After this Pass 0 is fully drained from `lower_inner`.
    let mut init_d = crate::ssa_lower_intrinsics_init_d::declare(module, fn_table);
    crate::ssa_lower_member_obj_field::declare_deletable_accessor(module, fn_table);
    crate::ssa_lower_call_promise_static::declare_all_sync_proved(module, fn_table);
    crate::ssa_lower_call_class_synth_reify::static_cell::declare(ast, module, fn_table);
    // the element store's refusal probes, only where a store can meet one
    if ast.accessor_field_names.may_refuse_index_store() {
        crate::ssa_lower_index_assign_guards::declare(module, fn_table);
    }
    if declare_host_kernels(ast, module, fn_table) {
        use crate::ssa_lower_str_str_intrinsic::view_args::intrinsics::declare_twins;
        init_d.str_extra.str_arg.twins = Some(declare_twins(module, fn_table));
    }
    (init_a, init_b, init_c, init_d)
}

/// The kernels behind `crypto`, `process.env`, the host-asking
/// `process` members, the built-in `os`, `child_process` and
/// `util/types` modules and the text codec classes, each declared only
/// where the program names one of its callees: a declaration takes a
/// module function index that later symbol names spell. One walk over
/// the expressions answers all seven, and whether the program calls a
/// String method that can take a substring view argument (the answer);
/// the declaration order is fixed so symbol names stay stable.
fn declare_host_kernels(
    ast: &crate::ast::Ast,
    module: &mut Module,
    fn_table: &mut HashMap<String, FuncId>,
) -> bool {
    use crate::modules::load_builtin::PROCESS_END;
    use crate::ssa_lower_call_class_synth::{
        child_process, crypto, os, process_env, procx, text_codec, url, util_types,
    };
    use crate::ssa_lower_str_str_intrinsic::view_args::intrinsics::is_twin_method;
    let (mut crypto_used, mut env_used, mut os_used) = (false, false, false);
    let (mut child_process_used, mut util_types_used) = (false, false);
    let (mut url_used, mut url_printed) = (false, false);
    let mut procx_used = false;
    let mut text_codec_used = false;
    let mut twins_used = false;
    for e in &ast.exprs {
        // a member name is a method name, never in the runtime's reserved
        // spelling, so it is tested before the prefix test below
        let n = match e {
            crate::ast::Expr::Ident(n) => n,
            crate::ast::Expr::Member { name, .. } => {
                twins_used = twins_used || is_twin_method(name);
                continue;
            }
            _ => continue,
        };
        // every identifier below is in the runtime's reserved spelling:
        // most leave at the prefix
        if !n.starts_with("__torajs_") {
            continue;
        }
        match n.as_str() {
            crypto::RANDOM_FILL | crypto::RANDOM_UUID => crypto_used = true,
            process_env::ENV_PAIRS => env_used = true,
            os::TEXT | os::NUMBER => os_used = true,
            procx::TEXT | procx::NUMBER | PROCESS_END => procx_used = true,
            child_process::RUN | child_process::UTF8 => child_process_used = true,
            util_types::IS_PROMISE => util_types_used = true,
            url::INSPECT => url_printed = true,
            text_codec::LABEL
            | text_codec::ENCODE
            | text_codec::ENCODE_INTO
            | text_codec::ENCODED_LEN
            | text_codec::DECODE => text_codec_used = true,
            n if url::is_kernel(n) => url_used = true,
            _ => {}
        }
    }
    if crypto_used {
        crypto::declare(module, fn_table);
    }
    if env_used {
        process_env::declare(module, fn_table);
    }
    if os_used {
        os::declare(module, fn_table);
    }
    if child_process_used {
        child_process::declare(module, fn_table);
    }
    if util_types_used {
        util_types::declare(module, fn_table);
    }
    if url_used {
        url::declare(ast, module, fn_table);
    }
    if url_printed {
        url::declare_inspect(module, fn_table);
    }
    if procx_used {
        procx::declare(module, fn_table);
    }
    if text_codec_used {
        text_codec::declare(module, fn_table);
    }
    twins_used
}
