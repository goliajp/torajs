//! The per-variant adapter + env-drop synthesis of
//! [`super`]/`ssa_lower_promise_thunk` — split out when RFC
//! 20260810-indirect-argc-abi S1's hidden-argc slot grew the parent
//! past the 500-line cap (same child-module shape as
//! `ssa_lower_boxed_entry/build.rs`).

use crate::ssa::id_hash::HashMap;

use crate::ssa::{self, FuncId, InstKind, Module, Operand, Terminator, Type};
use crate::ssa_lower::{CLOSURE_CAP_BASE_OFF, CLOSURE_FN_ADDR_OFF};

/// One adapter: `(env, v_bits: i64) -> i64`. Loads the wrapped
/// callback from capture slot 0, bit-casts the value in per the
/// param face, calls it (closure inners pass their own env first),
/// bit-casts the result out per the ret face.
pub(super) fn build_thunk(
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    fn_sigs: &mut crate::ssa::FnSigs,
    fn_sig_ids: &mut HashMap<FuncId, ssa::SigId>,
    inner_closure: bool,
    p: bool,
    r: bool,
) -> (FuncId, ssa::SigId) {
    let name = format!(
        "__pthunk_{}_{}{}",
        if inner_closure { "c" } else { "f" },
        u8::from(p),
        u8::from(r)
    );
    let fid = FuncId(module.funcs.len() as u32);
    // S1 (RFC 20260810-indirect-argc-abi) — the thunk is itself an
    // `__env`-first entry (the promise runtime calls it through
    // `ThenClosureFn`), so it carries the hidden I64 argc at
    // position 1 like every lifted closure.
    let own_sig =
        crate::ssa_lower::intern_fn_sig(fn_sigs, vec![Type::Ptr, Type::I64, Type::I64], Type::I64);
    fn_table.insert(name.clone(), fid);
    fn_sig_ids.insert(fid, own_sig);
    let mut f = ssa::Function::new(&name, Type::I64);
    let env = f.add_param(Type::Ptr, "__env");
    let _argc = f.add_param(Type::I64, "__torajs_argc");
    let v = f.add_param(Type::I64, "v");
    let entry = f.add_block();
    let inner = f.append_inst(
        entry,
        InstKind::Load(Type::Ptr, Operand::Value(env), CLOSURE_CAP_BASE_OFF),
        Type::Ptr,
        None,
    );
    let p_ty = if p { Type::F64 } else { Type::I64 };
    let r_ty = if r { Type::F64 } else { Type::I64 };
    let v_in = if p {
        Operand::Value(f.append_inst(
            entry,
            InstKind::BitCastI64ToF64(Operand::Value(v)),
            Type::F64,
            None,
        ))
    } else {
        Operand::Value(v)
    };
    let (exit, raw) = if inner_closure {
        call_inner_closure(&mut f, fn_sigs, entry, inner, v_in, (p_ty, r_ty))
    } else {
        let callee_sig = crate::ssa_lower::intern_fn_sig(fn_sigs, vec![p_ty], r_ty);
        let callee = (callee_sig, Operand::Value(inner));
        let unknown = crate::ssa::Callee::Unknown;
        // the thunk hands the answer, and a throw, to the reaction job
        let (v, group) = f
            .call_user_indirect(entry, callee, vec![v_in], Some(r_ty), unknown)
            .split();
        group.forwarded(&mut f);
        (entry, v)
    };
    let out = if r {
        f.append_inst(
            exit,
            InstKind::BitCastF64ToI64(Operand::Value(raw)),
            Type::I64,
            None,
        )
    } else {
        raw
    };
    f.set_term(exit, Terminator::Ret(Some(Operand::Value(out))));
    module.funcs.push(f);
    (fid, own_sig)
}

/// The wrapped closure's call, appended at `entry`: the block the
/// result is read in, and the result. A cell carrying
/// `FLAG_CLOSURE_RECV_FIRST` (a named function or fn-expr whose body
/// reads `this`) takes a boxed receiver between the hidden argc and
/// the value; a reaction job calls its handler with an undefined
/// `this` (§27.2.2.1), so that arm passes the undefined box, as the
/// runtime's own reaction call does (torajs-promise `closure_abi`).
fn call_inner_closure(
    f: &mut ssa::Function,
    fn_sigs: &mut crate::ssa::FnSigs,
    entry: ssa::BlockId,
    inner: ssa::ValueId,
    v_in: Operand,
    (p_ty, r_ty): (Type, Type),
) -> (ssa::BlockId, ssa::ValueId) {
    let cell = Operand::Value(inner);
    let fnp = f.append_inst(
        entry,
        InstKind::Load(Type::Ptr, cell, CLOSURE_FN_ADDR_OFF),
        Type::Ptr,
        None,
    );
    let fnp = Operand::Value(fnp);
    let out = f.append_inst(entry, InstKind::Alloca(r_ty), Type::Ptr, None);
    let is_recv = crate::ssa_lower_call_recv_gate::append_recv_first_test(f, entry, cell);
    let (recv_blk, plain_blk, done) = (f.add_block(), f.add_block(), f.add_block());
    f.set_term(
        entry,
        Terminator::CondBr {
            cond: is_recv,
            then_blk: recv_blk,
            else_blk: plain_blk,
        },
    );
    // S1 — the closure entry takes the hidden argc after its env; the
    // thunk always delivers exactly one value.
    let undef = f.append_inst(
        recv_blk,
        InstKind::BoxAny(5, Operand::ConstI64(0)),
        Type::Any,
        None,
    );
    let arms = [
        (
            recv_blk,
            vec![Type::Any, p_ty],
            vec![Operand::Value(undef), v_in],
        ),
        (plain_blk, vec![p_ty], vec![v_in]),
    ];
    for (blk, user_tys, user_args) in arms {
        let tys = [vec![Type::Ptr, Type::I64], user_tys].concat();
        let sig = crate::ssa_lower::intern_fn_sig(fn_sigs, tys, r_ty);
        let args = [vec![cell, Operand::ConstI64(1)], user_args].concat();
        let unknown = crate::ssa::Callee::Unknown;
        let (v, group) = f
            .call_user_indirect(blk, (sig, fnp), args, Some(r_ty), unknown)
            .split();
        group.forwarded(f);
        f.append_void(
            blk,
            InstKind::Store(Operand::Value(v), Operand::Value(out), 0),
        );
        f.set_term(blk, Terminator::Br(done));
    }
    let v = f.append_inst(
        done,
        InstKind::Load(r_ty, Operand::Value(out), 0),
        r_ty,
        None,
    );
    (done, v)
}

/// Env-drop for a wrap env: cycle-buffer scrub first (a closure-inner
/// wrap is collector-visitable once its trace_fn is set — a buffered
/// candidate that normal-drops here would leave a dangling buffer
/// entry, same protection as every other drop shape), then closure
/// inners release their captured callback ref; both variants free the
/// `PTHUNK_ENV_SIZE` block.
pub(super) fn build_env_drop(
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    fn_sigs: &mut crate::ssa::FnSigs,
    fn_sig_ids: &mut HashMap<FuncId, ssa::SigId>,
    obj_drop_sized_id: crate::ssa::Kernel,
    value_drop_heap_id: Option<crate::ssa::Kernel>,
    cycle_unbuffer_id: crate::ssa::Kernel,
) -> (FuncId, ssa::SigId) {
    let name = if value_drop_heap_id.is_some() {
        "__pthunk_env_drop_c"
    } else {
        "__pthunk_env_drop_f"
    };
    let fid = FuncId(module.funcs.len() as u32);
    let sig = crate::ssa_lower::intern_fn_sig(fn_sigs, vec![Type::Ptr], Type::Void);
    fn_table.insert(name.to_string(), fid);
    fn_sig_ids.insert(fid, sig);
    let mut f = ssa::Function::new(name, Type::Void);
    let env = f.add_param(Type::Ptr, "env");
    let entry = f.add_block();
    f.append_void(
        entry,
        InstKind::call(cycle_unbuffer_id, vec![Operand::Value(env)]),
    );
    if let Some(drop_heap) = value_drop_heap_id {
        let inner = f.append_inst(
            entry,
            InstKind::Load(Type::Ptr, Operand::Value(env), CLOSURE_CAP_BASE_OFF),
            Type::Ptr,
            None,
        );
        f.append_void(
            entry,
            InstKind::call(drop_heap, vec![Operand::Value(inner)]),
        );
    }
    f.append_void(
        entry,
        InstKind::call(
            obj_drop_sized_id,
            vec![
                Operand::Value(env),
                Operand::ConstI64(super::PTHUNK_ENV_SIZE),
            ],
        ),
    );
    f.set_term(entry, Terminator::Ret(None));
    crate::ssa::RtBody::mark(&mut f);
    module.funcs.push(f);
    (fid, sig)
}

/// Shared cap0 trace for closure-inner wraps (RFC 20260717 residual ①)
/// — the knife-2 synthesis over a single by-value Closure capture
/// yields exactly the wrap env's shape, so the trace-body contract
/// stays single-sourced.
pub(super) fn build_env_trace(
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    fn_sigs: &mut crate::ssa::FnSigs,
    fn_sig_ids: &mut HashMap<FuncId, ssa::SigId>,
) -> (FuncId, ssa::SigId) {
    let name = "__pthunk_env_trace";
    let fid = FuncId(module.funcs.len() as u32);
    let sig =
        crate::ssa_lower::intern_fn_sig(fn_sigs, vec![Type::Ptr, Type::Ptr, Type::Ptr], Type::Void);
    fn_table.insert(name.to_string(), fid);
    fn_sig_ids.insert(fid, sig);
    let visit_sig = crate::ssa_lower::intern_fn_sig(
        fn_sigs,
        vec![Type::I64, Type::Ptr, Type::Ptr, Type::Ptr],
        Type::Void,
    );
    let cap_sig = crate::ssa_lower::intern_fn_sig(fn_sigs, vec![Type::I64], Type::I64);
    let f = crate::ssa_lower_env_trace::synthesize_env_trace(
        name,
        &[(Type::Closure(cap_sig), false)],
        visit_sig,
    );
    module.funcs.push(f);
    (fid, sig)
}
