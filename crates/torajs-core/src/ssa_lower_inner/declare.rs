//! Pass 0 of `lower_inner`: the four intrinsic-declare batches.

use crate::ssa::Module;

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
    fn_table: &mut crate::ssa::FnTable,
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
/// `util/types` modules, the text codec classes, `atob` / `btoa`, the
/// timer globals, `crypto.subtle` and the compression stream classes,
/// each declared only where the program names one of its callees: a
/// declaration takes a module function index that later
/// symbol names spell. One walk over the expressions answers them all,
/// and whether the program calls a String method that can take a
/// substring view argument (the answer); the declaration order is fixed
/// so symbol names stay stable.
fn declare_host_kernels(
    ast: &crate::ast::Ast,
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
) -> bool {
    use crate::ssa_lower_str_str_intrinsic::view_args::intrinsics::is_twin_method;
    let mut used = HostKernels::default();
    for e in &ast.exprs {
        // a member name is a method name, never in the runtime's reserved
        // spelling, so it is tested before the prefix test below
        let n = match e {
            crate::ast::Expr::Ident(n) => n,
            crate::ast::Expr::Member { name, .. } => {
                used.twins = used.twins || is_twin_method(name);
                used.for_each |= name == "forEach";
                continue;
            }
            crate::ast::Expr::String(s) => {
                used.timer_spelled |= crate::ssa_lower_call_timers::is_timer_spelling(s.as_bytes());
                used.for_each |= s == "forEach";
                continue;
            }
            _ => continue,
        };
        // every identifier below is in the runtime's reserved spelling:
        // most leave at the prefix
        if !n.starts_with("__torajs_") {
            used.timers |= crate::ssa_lower_call_timers::is_timer_name(n);
            used.immediates |= crate::ssa_lower_call_timers::is_immediate_name(n);
            used.global_this |= n == "globalThis";
            continue;
        }
        used.mark(n);
    }
    let twins = used.twins;
    used.declare(ast, module, fn_table);
    twins
}

/// The host-kernel groups a program names a callee of.
#[derive(Default)]
struct HostKernels {
    crypto: bool,
    env: bool,
    os: bool,
    child_process: bool,
    util_types: bool,
    clone_kernels: u8,
    url: bool,
    url_printed: bool,
    net: bool,
    fetch_abort: bool,
    blob: bool,
    procx: bool,
    next_tick: bool,
    report: bool,
    text_codec: bool,
    btoa: bool,
    atob: bool,
    timers: bool,
    immediates: bool,
    /// a string literal spells a timer name
    timer_spelled: bool,
    global_this: bool,
    subtle: crate::ssa_lower_call_class_synth::subtle::Groups,
    import_meta: bool,
    flate: crate::ssa_lower_call_class_synth::flate::Groups,
    import_meta_beside: bool,
    static_bytes: bool,
    /// a `forEach` member: a Map / Set walk's throw path closes its
    /// cursor through `ssa_lower_call_map_foreach::CURSOR_CLOSE`
    for_each: bool,
    // not a group: a call of a String method that can take a substring
    // view argument, whose `_v` twins the caller declares
    twins: bool,
}

impl HostKernels {
    /// Note the group of `n`, an identifier in the runtime's reserved
    /// spelling, when it names a host kernel.
    fn mark(&mut self, n: &str) {
        use crate::modules::load_builtin::PROCESS_END;
        use crate::ssa_lower_call_class_synth::{
            base64, blob, child_process, clone_kernels, crypto, net, next_tick, os, process_env,
            procx, text_codec, url, util_types,
        };
        match n {
            crypto::RANDOM_FILL | crypto::RANDOM_UUID => self.crypto = true,
            process_env::ENV_PAIRS => self.env = true,
            os::TEXT | os::NUMBER => self.os = true,
            procx::TEXT | procx::NUMBER | PROCESS_END => self.procx = true,
            next_tick::KERNEL => self.next_tick = true,
            n if crate::ssa_lower_call_class_synth::report::is_kernel(n) => self.report = true,
            child_process::RUN | child_process::UTF8 => self.child_process = true,
            util_types::IS_PROMISE => self.util_types = true,
            n if clone_kernels::bit(n) != 0 => self.clone_kernels |= clone_kernels::bit(n),
            url::INSPECT => self.url_printed = true,
            n if text_codec::is_kernel(n) => self.text_codec = true,
            base64::BTOA_VALID | base64::BTOA => self.btoa = true,
            base64::ATOB_VALID | base64::ATOB => self.atob = true,
            n if url::is_kernel(n) => self.url = true,
            n if self.subtle.mark(n) => {}
            n if self.flate.mark(n) => {}
            n if net::is_kernel(n) => self.net = true,
            crate::ssa_lower_call_class_synth::fetch::ABORTABLE
            | crate::ssa_lower_call_class_synth::fetch::ABORT
            | crate::ssa_lower_call_class_synth::fetch::BODY => self.fetch_abort = true,
            blob::INSTALL => self.blob = true,
            crate::ssa_lower_call_class_synth::import_meta::URL => self.import_meta = true,
            crate::ssa_lower_call_class_synth::import_meta::PATH
            | crate::ssa_lower_call_class_synth::import_meta::DIR => self.import_meta_beside = true,
            crate::ssa_lower_call_class_synth::static_bytes::KERNEL => self.static_bytes = true,
            _ => {}
        }
    }

    /// Declare the named groups, in the fixed order: the first half
    /// here, the rest in [`Self::declare_late`].
    fn declare(
        self,
        ast: &crate::ast::Ast,
        module: &mut Module,
        fn_table: &mut crate::ssa::FnTable,
    ) {
        use crate::ssa_lower_call_class_synth::{
            child_process, clone_kernels, crypto, net, os, process_env, url, util_types,
        };
        if self.crypto {
            crypto::declare(module, fn_table);
        }
        if self.env {
            process_env::declare(module, fn_table);
        }
        if self.os {
            os::declare(module, fn_table);
        }
        if self.child_process {
            child_process::declare(module, fn_table);
        }
        if self.util_types {
            util_types::declare(module, fn_table);
        }
        if self.clone_kernels != 0 {
            clone_kernels::declare(module, fn_table, self.clone_kernels);
        }
        if self.url {
            url::declare(ast, module, fn_table);
        }
        if self.url_printed {
            url::declare_inspect(module, fn_table);
        }
        if self.net {
            net::declare(module, fn_table);
        }
        if self.fetch_abort {
            crate::ssa_lower_call_class_synth::fetch::declare_abort(module, fn_table);
        }
        self.declare_late(ast, module, fn_table);
    }

    /// The second half of [`Self::declare`], in the same fixed order.
    fn declare_late(
        self,
        ast: &crate::ast::Ast,
        module: &mut Module,
        fn_table: &mut crate::ssa::FnTable,
    ) {
        use crate::ssa_lower_call_class_synth::{base64, blob, flate, procx, subtle, text_codec};
        if self.blob {
            blob::declare(module, fn_table);
        }
        if self.procx {
            procx::declare(module, fn_table);
        }
        if self.next_tick {
            crate::ssa_lower_call_class_synth::next_tick::declare(module, fn_table);
        }
        if self.report {
            crate::ssa_lower_call_class_synth::report::declare(module, fn_table);
        }
        if self.text_codec {
            text_codec::declare(ast, module, fn_table);
        }
        if self.btoa {
            base64::declare(module, fn_table, false);
        }
        if self.atob {
            base64::declare(module, fn_table, true);
        }
        if self.timers {
            crate::ssa_lower_call_timers::declare(module, fn_table);
        }
        if self.immediates {
            crate::ssa_lower_call_timers::declare_immediates(module, fn_table);
        }
        if (self.timers || self.timer_spelled) && self.global_this {
            crate::ssa_lower_call_timers::declare_on_global(module, fn_table);
        }
        subtle::declare(module, fn_table, self.subtle);
        if self.import_meta {
            crate::ssa_lower_call_class_synth::import_meta::declare(module, fn_table);
        }
        flate::declare(module, fn_table, self.flate);
        if self.import_meta_beside {
            crate::ssa_lower_call_class_synth::import_meta::declare_beside(module, fn_table);
        }
        if self.static_bytes {
            crate::ssa_lower_call_class_synth::static_bytes::declare(module, fn_table);
        }
        if self.for_each {
            crate::ssa_lower_call_map_foreach::declare_cursor_close(module, fn_table);
        }
    }
}
