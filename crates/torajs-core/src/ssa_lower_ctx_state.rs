//! Small `LowerCtx<'a>` ctx-state query helpers extracted from
//! `ssa_lower.rs` chunk 402 — Path A.3-batch23.
//!
//! Leaf methods that inspect or route based on the current lowering
//! context (main-fn vs. nested fn / block open status / while-loop
//! fast-path), plus the shared pre-body binding-set prime:
//!
//! - `prime_body_binding_sets(body)` — escape-capture / deque /
//!   escape-obj set prime shared by `lower_fn` and
//!   `synthesize_main` (deduped from their identical walks).
//! - `num_width_local_key(name) -> SlotKey` — W1 map key for a let
//!   binding: `Global` for top-level bindings (regardless of Pass
//!   1.5 promotion), `Local` for nested-fn locals.
//! - `cur_open() -> bool` — true iff current block still has the
//!   default `Unreachable` terminator (used by caller sites after
//!   lowering a sub-statement to decide whether a fall-through Br
//!   is still needed).
//! - `try_lower_while_fast(prev, s) -> bool` — 12-c-1 route through
//!   `lower_while_inner` with the let-zero counter derived from
//!   `prev`; returns true iff `s` was a While that got fast-lowered.

use std::collections::HashMap;

use crate::ast::{Ast, ExprId, Stmt};
use crate::ssa::Terminator;
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_push_loop_detect::let_counter_zero_name;
use crate::ssa_lower_while_push_fast::lower_while_inner;

/// The whole-program scans every function body's lowering reads. They
/// depend only on the AST and the checker's final types, so the module
/// computes them once instead of once per function.
pub(crate) struct ModuleScans {
    /// Init ExprIds of defineProperty-receiver `let` declarations
    /// (`crate::dynobj_degrade`): an unannotated ObjectLit `LetDecl`
    /// in the set lowers through the dynobj-init lane (binding type
    /// `any`), mirroring the checker's `dynobj_degraded`.
    pub(crate) dynobj_degraded: std::collections::HashSet<ExprId>,
    /// Cross-type widened let inits (`crate::let_widen`), mirroring
    /// the checker's set.
    pub(crate) cross_type_widened: std::collections::HashSet<ExprId>,
    /// What this module might monkey-patch onto a builtin prototype.
    /// The checker's gate covers every call site it types; the routes
    /// that never type their arguments (`console.log`) leave the callee
    /// unrecorded, so the any-method-call arm consults this directly.
    pub(crate) proto_shadow: crate::builtin_proto_shadow::ShadowSet,
    /// The functions whose return type the program wrote
    /// (`Ast::ret_written_at`), by name.
    pub(crate) written_ret_fns: std::collections::HashSet<String>,
    /// The value form each async function that suspends over a frame
    /// stamps its result with (`SuspendFn::ret_repr`), by the id its
    /// callers call; known to the module body only, which lowers after
    /// them (`ssa_lower_fn::suspend::in_place`).
    pub(crate) frame_result_reprs: HashMap<crate::ssa::FuncId, i64>,
    /// The sentinel name sets `undef_f64_fields::prime` settles, filled
    /// by the first body that primes (the invariant is stated there).
    pub(crate) sentinel_sets: std::cell::OnceCell<crate::undef_f64_fields::SentinelSets>,
    /// The owned copies tail calls through a held callee enter
    /// (`ssa_lower_tail_call::own`), declared after the boxed adapters.
    pub(crate) tail_own: crate::ssa_lower_tail_call::own::TailOwn,
    /// The lifted bodies whose boxed adapter hands a receiver of another
    /// layout to the twin (`ssa_lower_boxed_entry::synthesize_boxed_entries`).
    pub(crate) receiver_rerouted: std::collections::HashSet<crate::ssa::FuncId>,
    /// The bindings a namespace object's field names (`Ast::ns_binding_fields`).
    pub(crate) ns_field_bindings: std::collections::HashSet<String>,
    /// Set once a body releases a function-typed value: only then can
    /// the module hold a closure release to settle
    /// (`ssa_lower_emit_drop_value::closure::settle_releases`).
    pub(crate) closure_releases: std::cell::Cell<bool>,
    /// How many stand-in tag tests the bodies left
    /// (`ssa_lower_emit_drop_value::tag_gate`).
    pub(crate) tag_gates: std::cell::Cell<usize>,
    /// The injected `process` object's end (`load_builtin::PROCESS_END`),
    /// looked up once by the module body, which alone calls it.
    pub(crate) process_end: Option<crate::ssa::FuncId>,
    /// The top-level function names whose value leaves a call or
    /// member-base position (`ssa_lower_member_fn_intro::restricted`),
    /// filled by the first `caller` / `arguments` access.
    pub(crate) fn_value_escapes: std::cell::OnceCell<std::collections::HashSet<String>>,
    /// The classes whose instances may answer a `Symbol.toStringTag`,
    /// filled by the first class instance `.toString()` call.
    pub(crate) to_string_tag:
        std::cell::OnceCell<crate::ssa_lower_call_universal_methods::to_string_tag::TagClasses>,
    /// Whether a replace callback may reach `compile`, read with the
    /// types (`ast::regex_compile_reach::compile_reachable_typed`),
    /// filled by the first replace with a callback.
    pub(crate) replace_compile_reach: std::cell::OnceCell<bool>,
    /// The addresses and lookups that decide which shells the module
    /// asks for (`Module::shell_requests`).
    pub(crate) shell_notes: crate::ssa_lower::shell_request::ShellNotes,
}

impl ModuleScans {
    pub(crate) fn of(ast: &Ast, expr_types: &HashMap<ExprId, crate::check::Type>) -> Self {
        ModuleScans {
            dynobj_degraded: crate::dynobj_degrade::collect_dynobj_degraded_inits(ast),
            cross_type_widened: crate::let_widen::collect_cross_type_widen_inits(
                ast,
                Some(expr_types),
            ),
            proto_shadow: crate::builtin_proto_shadow::collect_shadowed_builtin_methods(ast),
            written_ret_fns: (ast.stmts.iter())
                .filter_map(|s| match s {
                    Stmt::FnDecl { name, span, .. } if ast.fn_ret_written(name, *span) => {
                        Some(name.clone())
                    }
                    _ => None,
                })
                .collect(),
            frame_result_reprs: HashMap::new(),
            sentinel_sets: std::cell::OnceCell::new(),
            tail_own: Default::default(),
            receiver_rerouted: Default::default(),
            ns_field_bindings: (ast.ns_binding_fields.iter())
                .filter_map(|e| match ast.get_expr(*e) {
                    crate::ast::Expr::Ident(n) => Some(n.clone()),
                    _ => None,
                })
                .collect(),
            closure_releases: std::cell::Cell::new(false),
            tag_gates: std::cell::Cell::new(0),
            process_end: None,
            fn_value_escapes: std::cell::OnceCell::new(),
            to_string_tag: std::cell::OnceCell::new(),
            replace_compile_reach: std::cell::OnceCell::new(),
            shell_notes: Default::default(),
        }
    }
}

impl<'a> LowerCtx<'a> {
    /// Prime the per-body binding sets shared by `lower_fn` and
    /// `synthesize_main` before any statement lowers:
    /// escape-captured lets (T-15.g.5 — a top-level `let` captured by
    /// a later closure must not stack-alloc), the mutated-capture
    /// mirror, deque-unsafe Array bindings (11-A1) and escape-bound
    /// Obj bindings (11-A2-a).
    ///
    /// Returns the body-scoped assigned-name set so `lower_fn` can
    /// hand it to `materialize_fn_params`: a non-Copy param that the
    /// body reassigns must copy-in an owned stake (the reassignment
    /// clears `moved` at compile time while firing only on a runtime
    /// branch — a default-param guard — so the borrow convention
    /// cannot stay balanced on the explicit-argument path).
    pub(crate) fn prime_body_binding_sets<'s>(
        &mut self,
        body: impl Iterator<Item = &'s Stmt> + Clone,
    ) -> std::collections::HashSet<String> {
        let mut scan = crate::ssa_lower_closure_captures::ClosureScan::default();
        for s in body.clone() {
            crate::ssa_lower_closure_captures::collect_closure_captures_in_stmt(
                self.ast, s, &mut scan,
            );
        }
        crate::ssa_lower_lit::prime_regex_stakes(self, &scan.regexes);
        self.escape_captured_lets.extend(scan.captures);
        // Scoped to this body + the closures it constructs — a
        // same-named assignment in an unrelated scope must not
        // promote this fn's never-written binding to a capture
        // box (RFC 20260731-mono-closure-clone 刀 2).
        let assigned = crate::ssa_lower_closure_captures::collect_assigned_names_scoped(
            self.ast,
            body.clone(),
            &scan.fn_names,
        );
        if !self.escape_captured_lets.is_empty() {
            self.mutated_captured_lets = assigned.clone();
        }
        // The pre-reserve proof asks the same question of array
        // bindings: a name this body writes may denote a different
        // array by the time the loop runs.
        self.prereserve.prime_reassigned(&assigned);
        for s in body.clone() {
            crate::ssa_lower_deque_escape::collect_deque_arr_names_in_stmt(
                self.ast,
                s,
                &mut self.deque_arrs,
            );
        }
        if self.is_main_fn {
            // a named fn reaches a top-level array by name and may
            // shift it between any two of main's reads
            let refs = crate::ast_refs::toplevel_binding_refs(self.ast);
            self.deque_arrs.extend(refs.named_fn_refs);
        }
        for s in body {
            crate::ssa_lower_obj_escape::collect_escape_obj_let_names_in_stmt(
                self.ast,
                s,
                &mut self.escape_obj_lets,
            );
        }
        assigned
    }

    /// W1 — the num_width SlotKey for a let binding in the current fn.
    /// Top-level bindings key as Global regardless of whether Pass 1.5
    /// promoted them (the analysis keys every top-level let that way).
    pub(crate) fn num_width_local_key(&self, name: &str) -> crate::num_width::SlotKey {
        if self.is_main_fn {
            crate::num_width::SlotKey::Global(name.to_string())
        } else {
            crate::num_width::SlotKey::Local(self.f.name.to_string(), name.to_string())
        }
    }

    /// The num_width SlotKey of the scalar `let` binding whose
    /// initializer is `init`: the declaration's own key where the
    /// analysis keyed the name's same-named declarations apart.
    pub(crate) fn num_width_decl_key(
        &self,
        name: &str,
        init: crate::ast::ExprId,
    ) -> crate::num_width::SlotKey {
        if self.is_main_fn {
            return self.num_width_local_key(name);
        }
        self.num_f64_slots.decl_key(&self.f.name, name, init)
    }

    /// True iff the current block hasn't been terminated yet (still has the
    /// default `Unreachable` placeholder). Used after lowering a sub-statement
    /// to decide whether we still need to emit a fall-through Br.
    pub(crate) fn cur_open(&self) -> bool {
        matches!(
            self.f.blocks[self.cur_block.0 as usize].term,
            Terminator::Unreachable
        )
    }

    /// 12-c-1 — route `while` through [`lower_while_inner`] with the
    /// let-zero counter derived from `prev`. Returns `true` iff `s`
    /// was a While; caller lowers non-Whiles normally. See the module
    /// doc on [`crate::ssa_lower_while_push_fast`].
    pub(crate) fn try_lower_while_fast(&mut self, prev: Option<&Stmt>, s: &Stmt) -> bool {
        let Stmt::While { cond, body } = s else {
            return false;
        };
        let counter = let_counter_zero_name(self.ast, prev);
        self.proofs.forget_lets();
        lower_while_inner(self, *cond, body, counter.as_deref());
        self.proofs.forget_lets();
        true
    }
}
