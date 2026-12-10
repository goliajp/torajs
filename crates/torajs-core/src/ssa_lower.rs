#![allow(dead_code)] // step 2: minimum-scope lowerer; some helpers used by step 2.x onward

// AST → SSA lowerer (P3.5.a step 2).
//
// Scope of this step: just enough to lower fib40.tora.ts. That means:
//   - Top-level `Stmt::FnDecl` → `ssa::Function`
//   - `Stmt::If { else? }` → CondBr with no-else fall-through to merge block
//   - `Stmt::Return(expr?)` → Terminator::Ret
//   - `Stmt::Block`, `Stmt::Expr` (for chained calls)
//   - `Expr::Number` (i64 only — no f64 narrowing yet), `Bool`, `Ident`
//   - `Expr::BinOp` for the arith / compare / bitwise ops in the AST
//   - `Expr::Call { callee: Ident("...") }` resolving to a same-module FnDecl
//
// Deferred to step 2.x:
//   - `Stmt::LetDecl` + `Stmt::While` + `Expr::Assign` (need phi nodes)
//   - f64 numeric narrowing (number → f64 vs i64)
//   - `console.log(...)` at top level + a synthesized `main()` (step 3 wires
//     this when the Inkwell backend lands; right now `tr ssa` ignores
//     non-FnDecl top-level statements)
//   - Member-call resolution (only `Ident("...")` callees handled here)
//
// On unsupported shapes we panic with a clear message — labs material, not a
// user-facing tool yet. Will switch to a Result<_, LowerError> path when this
// is wired into a full `tr build` driver.

use std::collections::HashMap;

pub(crate) mod alias_hazard;
pub(crate) mod call_hold;
mod face_check;
mod global_slots;
pub(crate) mod inline_elem;
pub(crate) mod inline_push;
pub(crate) mod prereserve_state;
pub(crate) mod proofs;
pub(crate) mod push_recv_hold;
mod raise_class_check;
#[cfg(debug_assertions)]
mod scalar_slot_check;
pub mod shell_request;
pub(crate) mod throw_calls;
pub(crate) mod throw_settle;

use crate::ast::{Ast, ExprId};
use crate::check::CheckArtifacts;
use crate::ssa::{InstKind, Module, Operand, TargetFacts, Type, ValueId};
pub(crate) use crate::ssa_lower_ctx_struct::LowerCtx;
pub(crate) use crate::ssa_lower_deep_clone::deep_clone_stmt;
pub(crate) use crate::ssa_lower_env_drop_and_ret_ty::{effective_ret_ty, synthesize_env_drop};
use crate::ssa_lower_inner::lower_inner;
pub(crate) use crate::ssa_lower_intrinsics::Intrinsics;
pub(crate) use crate::ssa_lower_synthesize_main::{declare_intrinsic, synthesize_main};
pub(crate) use global_slots::GlobalSlots;
pub(crate) use prereserve_state::PreReserveState;

/// Phase 2B refcount: every heap-allocated Obj reserves a 32-byte
/// header:
///   offset 0  — universal heap header (refcount u32 + type_tag u16 + flags u16)
///   offset 8  — class tag (u64-slot; low 32 bits = per-class id, high
///               32 reserved)
///   offset 16 — vtable pointer (per-class const global; null for plain
///               `type` aliases)
///   offset 24 — props dynobj ptr (RFC 20260714-struct-dynamic-props
///               blade 1 — lazily-allocated expando/tombstone shadow;
///               NULL = no dynamic property was ever written. Same
///               +24 slot Arr (`ARR_PROPS_OFF`) and Closure
///               (`CLOSURE_PROPS_OFF`) carry, so the three growable
///               cells share one convention. Fixed offset — an
///               anonymous struct (class_tag 0, no layout row) still
///               reaches its props without a table lookup.)
/// Field 0 lives at `OBJ_HEADER_SIZE`, field i at
/// `OBJ_HEADER_SIZE + i*8`. Closure env layout is unaffected — it has
/// its own fn-ptr header at offset 0 and lives in a separate alloc path.
///
/// Runtime mirrors that must move in lockstep (each self-documents):
/// `torajs-anyvalue/src/arg_struct_coerce.rs` OBJ_HEADER_SIZE,
/// `torajs-promise/src/layout.rs` ALLSETTLED_OBJ_HEADER_SIZE,
/// `torajs-throw/src/uncaught.rs` + `torajs-meta/src/error_to_string.rs`
/// OBJ_MESSAGE_OFF / OBJ_NAME_OFF.
pub(crate) const OBJ_HEADER_SIZE: u64 = torajs_abi::obj::FIELDS_OFF as u64;
pub(crate) const OBJ_CLASS_TAG_OFF: u64 = torajs_abi::obj::CLASS_TAG_OFF as u64;

/// The class tag of a `Tag::Obj` cell as an I64 compare operand: the
/// low 32 bits of the +8 slot. The backend's integer Load is always 8
/// bytes wide, and the high half is not the tag's — the private-element
/// install cursor lives at +12 — so every compiler-side reader masks.
pub(crate) fn load_obj_class_tag(ctx: &mut LowerCtx<'_>, obj: Operand) -> ValueId {
    let slot = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Load(Type::I64, obj, OBJ_CLASS_TAG_OFF),
        Type::I64,
        None,
    );
    ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BinOp(
            crate::ssa::BinOp::And,
            Operand::Value(slot),
            Operand::ConstI64(0xFFFF_FFFF),
        ),
        Type::I64,
        None,
    )
}
pub(crate) const OBJ_VTABLE_OFF: u64 = torajs_abi::obj::VTABLE_OFF as u64;
/// Inline props-dynobj slot (blade 1). NULL until the first dynamic
/// write through the `any` lane; blade 2 wires the write side.
pub(crate) const OBJ_PROPS_OFF: u64 = torajs_abi::obj::PROPS_OFF as u64;
/// A Promise cell's expando-bag slot — NULL until an any-lane store
/// (`p.then = g`) lands on the cell. Mirrors
/// `torajs_anyvalue::member_get_layout::PROMISE_PROPS_OFF` (the
/// any-lane reader) and `method_call_promise::P_PROPS_OFF` (the
/// own-`then` probe's kernel): the typed chain gates its probe call
/// on this slot inline, so a cell nothing ever patched pays one load.
pub(crate) const PROMISE_PROPS_OFF: u64 = 32;

/// Array cell offsets (`torajs_abi::arr`) as IR constants. Logical
/// index i lives at `data + (head + i) * 8`; sites on a possibly
/// shifted array (index, drop walk, inc walk, pop) add `head * 8`,
/// sites on a freshly allocated array (head = 0) skip the load.
pub(crate) const ARR_LEN_OFF: u64 = torajs_abi::arr::ARR_LEN_OFF as u64;
/// The packed `cap: u32, head: u32` word.
pub(crate) const ARR_CAP_HEAD_OFF: u64 = torajs_abi::arr::ARR_CAP_OFF as u64;
const ARR_HEAD_OFF: u64 = torajs_abi::arr::ARR_HEAD_OFF as u64;
/// Inline `props_dynobj` slot; NULL when no `arr.x = v` was ever
/// written.
#[allow(dead_code)]
pub(crate) const ARR_PROPS_OFF: u64 = torajs_abi::arr::ARR_PROPS_OFF as u64;
/// Data-pointer field: the slots live behind it, so the cell is fixed
/// across grow.
pub const ARR_DATA_PTR_OFF: u64 = torajs_abi::arr::ARR_DATA_PTR_OFF as u64;
/// Fixed cell size; a fresh array's data pointer targets the inline
/// slots that start here.
pub(crate) const ARR_CELL_SIZE: u64 = torajs_abi::arr::ARR_CELL_SIZE as u64;

/// Phase 2C refcount: Closure env layout:
///
///   offset 0  — universal heap header (refcount u32 + type_tag u16 + flags u16)
///   offset 8  — fn_addr (entry point, native env-first signature)
///   offset 16 — drop_fn  (per-closure cleanup, populated in Pass 2.5)
///   offset 24 — props_dynobj  (T-27 — Function as Object property bag,
///                              NULL until first `f.x = v` write; lazy-
///                              alloc'd dynobj per ECMAScript §10.2)
///   offset 32 — boxed_entry  (Any-method-call RFC 20260704 C3 — the
///                             synthesized `(env, argv, argc) -> AnyValue`
///                             dual entry for dynamic any-world calls;
///                             V8 JSFunction code-entry analogue. 0 =
///                             not dynamically callable)
///   offset 40 — trace_fn  (RFC 20260717 closure-env-cycle — the
///                          per-closure `__env_trace_<fn>` twin of
///                          drop_fn the cycle collector walks capture
///                          slots through; CPython tp_traverse shape.
///                          0 = stub until Pass 2.5 synthesis lands)
///   offset 48 — cap0
///   offset 56 — cap1
///   ...
///
/// `__torajs_obj_alloc` stays the underlying allocator (plain malloc);
/// the lowerer writes the universal header at the closure construction
/// site via `emit_obj_header_init` adapted for type_tag=CLOSURE.
pub const CLOSURE_FN_ADDR_OFF: u64 = torajs_abi::closure::FN_ADDR_OFF as u64;
pub const CLOSURE_DROP_FN_OFF: u64 = torajs_abi::closure::DROP_FN_OFF as u64;
pub(crate) const CLOSURE_PROPS_OFF: u64 = torajs_abi::closure::PROPS_OFF as u64;
pub(crate) const CLOSURE_BOXED_ENTRY_OFF: u64 = torajs_abi::closure::BOXED_ENTRY_OFF as u64;
pub(crate) const CLOSURE_TRACE_FN_OFF: u64 = torajs_abi::closure::TRACE_FN_OFF as u64;
pub(crate) const CLOSURE_CAP_BASE_OFF: u64 = torajs_abi::closure::CAPTURES_OFF as u64;

/// M3 — generic call-site retargeting. For each `Expr::Call` whose ExprId
/// is a generic call site, the typechecker has already inferred the
/// concrete type args; this map remembers the **specialized fn name** the
/// monomorphization pre-pass picked for that call site, so the lowerer's
/// `Expr::Call` arm rewrites the callee to point at the specialized fn.
pub(crate) type CallRetargets = HashMap<ExprId, String>;

/// V3-18 m2.b — per-namespace known-own-property table for the
/// hasOwnProperty / propertyIsEnumerable subset stub. Only literal-
/// string keys land in this lookup; runtime keys default to `false`.
/// T-28 — lower with the per-Call arity-pad map. Pads missing trailing
/// args with ANY_UNDEF Any-box operands at the call site for fns whose
/// trailing missing params are Type::Any. ssa_lower's Expr::Call arm
/// reads this and emits the padding before invoking the callee. The
/// module records `target`.
pub fn lower_with_arity(_ast: &Ast, artifacts: &CheckArtifacts, target: TargetFacts) -> Module {
    let (
        _generic_call_sites,
        expr_types,
        arity_pad_count,
        _demoted_cm_rewrites,
        contextual_any,
        mono,
        global_spellings,
    ) = artifacts;
    crate::ssa_lower_fn::suspend::assert_every_await_suspends(mono);
    crate::ssa_lower_assign::assert_guarded_writes(&mono.mono_ast);
    crate::boundary_census::begin();
    let mut module = crate::check_assignable::lit_pin::lowering(&mono.mono_ast, || {
        lower_inner(
            expr_types,
            arity_pad_count,
            contextual_any,
            mono,
            global_spellings,
            target,
        )
    });
    #[cfg(debug_assertions)]
    scalar_slot_check::check(&module);
    raise_class_check::check(&mono.mono_ast, &module);
    face_check::instrument(&mut module);
    crate::boundary_census::finish(&mono.mono_ast, expr_types);
    module
}

pub use crate::ssa_lower_boxed_entry::arg_slot_lossy;
/// What a field of a new instance of a value class holds.
pub use crate::ssa_lower_pass_0_5::value_class_census::FieldInit as ValueFieldInit;
/// The classes pass 0.5's value-class census admits, by name, sorted.
pub use crate::ssa_lower_pass_0_5::{
    constructor_reaches_code, value_class_inits, value_class_names, value_class_verdicts,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct LocalInfo {
    /// Pointer to the alloca slot — Type::Ptr.
    pub(crate) slot: ValueId,
    /// Type of the slot's *contents* (what Load returns).
    pub(crate) ty: Type,
    /// True after the binding's value has been consumed. Drop emission at
    /// fn-end skips moved locals.
    pub(crate) moved: bool,
    /// True if the binding never owned its heap value — it aliases a
    /// reference whose canonical owner lives elsewhere: non-Copy
    /// params (caller owns), closure captures (env owns), for-of
    /// bindings (the iterated container / iterator step owns),
    /// alias-init lets (`let v = o.f` / cross-scope `let n = s` —
    /// source owns). Distinct from `moved`: an owned local becomes
    /// `moved: true` when consumed, but `borrowed` is set at birth
    /// and never changes. `Stmt::Return` uses it to retain (+1) a
    /// returned borrow so the caller receives the owned reference
    /// the call-result convention promises.
    pub(crate) borrowed: bool,
    /// Lexical scope depth this binding was declared at. 0 = fn-root,
    /// each enclosing `Block` increments. Used by M1.3 to (a) drop
    /// inner-block locals at the closing `}` and (b) prevent cross-
    /// scope `let n = s` from transferring ownership (would dangle the
    /// outer-scope reference); see LetDecl in lower_stmt for the rule.
    pub(crate) scope_depth: usize,
    /// True when `slot` is a CAPTURE BOX (a byref cell the env shares),
    /// not a plain alloca. Per binding, because the name-keyed
    /// `boxed_noncopy_lets` mark could not tell an inner plain `let x`
    /// from the boxed outer `x` it shadows: the inner binding inherited
    /// the mark, its capture write took the byref path on a bare alloca,
    /// and the program died with EXC_ARM_DA_ALIGN before its first line
    /// (rotation 639, test262 `for-in/for-of scope-body-lex-open`).
    pub(crate) boxed: bool,
    /// The box (`boxed`) was allocated as a Copy box and keeps that
    /// kind for life, so every release of it is inline
    /// (`ssa_lower_drops::box_release`). Decided once, at the boxing
    /// site; a box opened ahead of its declaration never has it.
    pub(crate) copy_box: bool,
}

pub(crate) use crate::ssa_lower_free_helpers::{count_capture_groups, decode_env_ann};
pub(crate) use crate::ssa_lower_interners::{intern_arr_layout, intern_fn_sig};
pub(crate) use crate::ssa_lower_parse_type::parse_type;

// P11.1-S2-a build-time encoding lives on `ssa::StringLiteral` as
// `StringLiteral::encode_from_str` — see crates/torajs-core/src/
// ssa/module_methods.rs.
