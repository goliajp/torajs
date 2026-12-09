//! The void entry of a closure literal handed to a `=> void` position.
//!
//! TS lets a value-returning function stand where `=> void` is
//! expected (`each(xs, (x) => [x])`), and every typed call through
//! that position calls the cell's native entry under the void face and
//! ignores the result. The body still returns its value +1 owned, so a
//! heap result leaked on every call.
//!
//! The body keeps its value return: the boxed entry calls it by name,
//! so a call through `any` still sees the value. What changes
//! is the native entry the cell is minted with: `fn_addr` holds
//! `__void_<name>` — the body's parameters, a call to the body, and the
//! release of what it returned.
//!
//! That is sound only while no typed call reads a return off the
//! cell's native entry. A read through `any` takes the boxed entry,
//! and a cast keeps the void call. TS also lets a `=> void` value into
//! a `=> any` / `=> unknown` slot; the boxed-entry census routes most
//! such slots through the boxed entry, but a generic's specialization
//! (`apply<unknown>(f)` with `apply<R>(g: () => R)`) calls through the
//! native one. So a check round that admits any such widening clears
//! `void_slot_value_fns`
//! (`check_type_of_call_callback_subtype::void_widen`), and the
//! program keeps every value-returning entry.
//!
//! A self-named function expression is left alone: its own name is a
//! typed value face of the same cell, and a call through it reads
//! `fn_addr`.

use crate::ssa::id_hash::HashMap;

use crate::ast::{Ast, Stmt};
use crate::ssa::{self, FuncId, InstKind, Module, Operand, Terminator, Type};
use crate::ssa_lower::{Intrinsics, intern_fn_sig};

const PREFIX: &str = "__void_";

/// Synthesize the void entry of every lifted closure that needs one.
pub(crate) fn synthesize(
    ast: &Ast,
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    fn_sigs: &mut crate::ssa::FnSigs,
    fn_sig_ids: &mut HashMap<FuncId, ssa::SigId>,
    arr_layouts: &ssa::ArrLayouts,
    intr: &Intrinsics,
) {
    if ast.void_slot_value_fns.is_empty() {
        return;
    }
    for stmt in &ast.stmts {
        let Stmt::FnDecl { name, .. } = stmt else {
            continue;
        };
        if !ast.void_slot_value_fns.contains(name) || ast.closure_self_names.contains_key(name) {
            continue;
        }
        let Some(&body) = fn_table.get(name) else {
            continue;
        };
        let (params, ret) = fn_sigs[fn_sig_ids[&body].0 as usize].clone();
        let Some(release) = release_fn(ret, intr) else {
            continue;
        };
        let entry_name = format!("{PREFIX}{name}");
        let fid = FuncId(module.funcs.len() as u32);
        let sig = intern_fn_sig(fn_sigs, params.clone(), Type::Void);
        fn_table.insert(entry_name.clone(), fid);
        fn_sig_ids.insert(fid, sig);
        let mut f = ssa::Function::new(&entry_name, Type::Void);
        let args: Vec<Operand> = (params.iter().enumerate())
            .map(|(i, &ty)| Operand::Value(f.add_param(ty, &format!("a{i}"))))
            .collect();
        let blk = f.add_block();
        // the flag a throw sets outlives the entry, entered only through
        // its address by calls that check after it
        let (r, group) = f.call_user(blk, body, args, Some(ret)).split();
        group.forwarded(&mut f);
        // the universal release walks a typed array's slots by the
        // element kind the block carries, which only an array crossing
        // into the any world has stamped
        let elem = match ret {
            Type::Arr(id) => Some(arr_layouts[id.0 as usize]),
            _ => None,
        };
        if let Some(elem) = elem.filter(|e| !e.elems_release_nothing()) {
            let chain = crate::ssa_lower_arr_kind_mark::arr_kind_chain_of(arr_layouts, &elem, 0);
            if chain != 0 {
                let mark = vec![Operand::Value(r), Operand::ConstI64(chain as i64)];
                f.append_void(blk, InstKind::call(intr.arr_mark_kind, mark));
            }
        }
        f.append_void(blk, InstKind::call(release, vec![Operand::Value(r)]));
        f.set_term(blk, Terminator::Ret(None));
        module.funcs.push(f);
    }
}

/// The body a void entry named `entry` calls, by name.
pub(crate) fn body_of(entry: &str) -> Option<&str> {
    entry.strip_prefix(PREFIX)
}

/// The void entry minted for `name`, if it has one.
pub(crate) fn entry_of(ast: &Ast, fn_table: &crate::ssa::FnTable, name: &str) -> Option<FuncId> {
    if !ast.void_slot_value_fns.contains(name) {
        return None;
    }
    fn_table.get(&format!("{PREFIX}{name}")).copied()
}

/// The release of one owned `ty`, the way an env slot releases its
/// capture; `None` when `ty` owns nothing. Must agree with what
/// `emit_drop_value` does for a value of `ty`: a type it releases that
/// this answers `None` for leaks, one it leaves alone that this
/// releases is freed twice.
fn release_fn(ty: Type, intr: &Intrinsics) -> Option<crate::ssa::Kernel> {
    match ty {
        Type::Any => Some(intr.any_box_drop),
        Type::Substr => Some(intr.substr_drop),
        Type::Vec(_) => None,
        t if t.is_copy() => None,
        _ => Some(intr.value_drop_heap),
    }
}
