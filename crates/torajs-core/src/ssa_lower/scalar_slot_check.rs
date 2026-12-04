//! Debug builds only: a scan of the lowered module for a value of SSA
//! type `any` standing where a typed scalar is read. A box's bits are
//! not the scalar's encoding (a boxed `false` is 6, which every boolean
//! reader takes as true; a boxed number is tagged), so such a value
//! marks a lowering entry that skipped its conversion, whatever entry
//! it is.
//!
//! Seen: stores into `boolean` / `i64` / `f64` stack slots, `boolean`
//! parameters of direct and indirect calls, branch conditions, the
//! boolean widening, and the return of a function answering `boolean`.
//! Not seen: stores into heap cells (array data, object fields, closure
//! captures), whose entries assert on their own.

use std::collections::HashMap;

use crate::ssa::{Function, InstKind, Module, Operand, Terminator, Type, ValueId};

pub(super) fn check(module: &Module) {
    for f in &module.funcs {
        if let Some(why) = first_raw_any(module, f) {
            panic!("ssa-lower: `{}` {why}", f.name.as_str());
        }
    }
}

fn first_raw_any(module: &Module, f: &Function) -> Option<String> {
    let slots: HashMap<ValueId, Type> = (f.blocks.iter().flat_map(|b| &b.insts))
        .filter_map(|i| match (i.result, &i.kind) {
            (Some(r), InstKind::Alloca(ty)) => Some((r, *ty)),
            _ => None,
        })
        .collect();
    let is_any = |op: &Operand| matches!(op, Operand::Value(v) if f.value_type(*v) == Type::Any);
    let bool_param = |params: &mut dyn Iterator<Item = Type>, args: &[Operand]| {
        (params.zip(args)).position(|(p, a)| p == Type::Bool && is_any(a))
    };
    for b in &f.blocks {
        for inst in &b.insts {
            match &inst.kind {
                InstKind::Store(v, Operand::Value(p), 0) if is_any(v) => {
                    if let Some(ty) = slots.get(p)
                        && matches!(ty, Type::Bool | Type::I64 | Type::F64)
                    {
                        return Some(format!("stores an any value into a {} slot", ty.as_str()));
                    }
                }
                InstKind::Call(fid, args) => {
                    let callee = &module.funcs[fid.0 as usize];
                    let mut params = callee.params.iter().map(|p| callee.value_type(*p));
                    if let Some(i) = bool_param(&mut params, args) {
                        let name = callee.name.as_str();
                        return Some(format!(
                            "passes an any value to boolean parameter {i} of `{name}`"
                        ));
                    }
                }
                InstKind::CallIndirect(_, sig, _, args) => {
                    let mut params = module.signatures[sig.0 as usize].0.iter().copied();
                    if let Some(i) = bool_param(&mut params, args) {
                        return Some(format!(
                            "passes an any value to boolean parameter {i} of an indirect call"
                        ));
                    }
                }
                InstKind::ZExtBoolToI64(v) if is_any(v) => {
                    return Some("widens an any value as a boolean".to_string());
                }
                _ => {}
            }
        }
        match &b.term {
            Terminator::CondBr { cond, .. } if is_any(cond) => {
                return Some("branches on an any value".to_string());
            }
            Terminator::Ret(Some(v)) if f.ret == Type::Bool && is_any(v) => {
                return Some("returns an any value as a boolean".to_string());
            }
            _ => {}
        }
    }
    None
}
