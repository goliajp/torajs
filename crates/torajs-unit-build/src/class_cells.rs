//! Whether a class cell leaves the class init that mints it: the
//! judgment a program's link makes before it offers the class register
//! calls for elision (`tr build`'s class register judgment), over the
//! program's own functions and, as the scan fact [`CELLS_ESCAPE`], over
//! the functions of a unit, whose code the link holds only as machine
//! code.

use std::collections::{HashMap, HashSet};

use torajs_core::ssa::{
    FuncId, Function, InstKind, Module, Operand, Terminator, ValueId, visit_value_operands,
};

/// The scan fact naming the functions of a unit in which a class cell
/// leaves its init: their unit indices, `u32` each, little-endian.
pub const CELLS_ESCAPE: &str = "class_cells_escape";

/// The [`CELLS_ESCAPE`] fact of the functions `funcs` (by unit index,
/// their `FuncId`s in `module`).
pub fn encode(module: &Module, funcs: &[FuncId]) -> Vec<u8> {
    (funcs.iter().enumerate())
        .filter(|(_, id)| first_escape(module, &module.funcs[id.0 as usize]).is_some())
        .flat_map(|(k, _)| (k as u32).to_le_bytes())
        .collect()
}

/// The prologue calls whose second operand, a cell taken by value, mints the taint.
const SEEDS: [&str; 2] = [
    "__torajs_anyv_proto_register",
    "__torajs_anyv_class_register",
];
/// Kernels a private cell may be handed to without escaping: the registers, the rc
/// traffic, the ctor-side registries a reader can only query with a cell it already
/// holds, the prologue's prototype-chain links between private cells.
const SINKS: [&str; 11] = [
    "__torajs_anyv_proto_register",
    "__torajs_anyv_class_register",
    "__torajs_class_watch",
    "__torajs_anyv_rc_dec",
    "__torajs_class_cell_release",
    "__torajs_anyv_rc_inc",
    "__torajs_anyv_ctorany_register",
    "__torajs_anyv_ctor_register",
    "__torajs_proto_link_fresh",
    "__torajs_genfn_chain",
    "__torajs_proto_chain_builtin",
];
/// Kernels whose result is the cell again (box / unbox).
const PASS_THROUGH: [&str; 4] = [
    "__torajs_anyv_box_from_pair",
    "__torajs_anyv_unbox_tag",
    "__torajs_anyv_unbox_value",
    "__torajs_anyv_unbox_value_owned",
];
/// The object-literal stores, insert-only and duplicate-capable (r503): a tainted value
/// written into the literal's init slot taints the literal (a class cell's `prototype`).
const CONTAINER_STORES: [&str; 2] = ["__torajs_dynobj_set_fresh", "__torajs_dynobj_set_fresh_dup"];

fn callee_name<'m>(module: &'m Module, kind: &InstKind) -> Option<&'m str> {
    match kind {
        InstKind::Call(fid, _) => Some(module.funcs[fid.0 as usize].name.as_str()),
        _ => None,
    }
}

/// The taint closure over one fn: seeds are the cells the register
/// kernels take; taint flows forward through every derivation and
/// backward through the aliases (a box's payload, a slot a tainted
/// load came from, a value stored into a tainted slot). Answers the
/// first use a private cell must not have, `None` when there is
/// none.
pub(crate) fn first_escape(module: &Module, f: &Function) -> Option<String> {
    let defs: HashMap<ValueId, &InstKind> = f
        .blocks
        .iter()
        .flat_map(|b| b.insts.iter())
        .filter_map(|i| i.result.map(|r| (r, &i.kind)))
        .collect();
    let mut tainted: HashSet<ValueId> = HashSet::new();
    for b in &f.blocks {
        for i in &b.insts {
            if let InstKind::Call(_, args) = &i.kind
                && callee_name(module, &i.kind).is_some_and(|n| SEEDS.contains(&n))
                && let Some(Operand::Value(cell)) = args.get(1)
            {
                tainted.insert(*cell);
            }
        }
    }
    if tainted.is_empty() {
        return None;
    }
    let is_slot = |v: &Operand| match v {
        Operand::Value(p) => matches!(
            defs.get(p),
            Some(InstKind::Alloca(_) | InstKind::AllocaBytes(_))
        ),
        _ => false,
    };
    loop {
        let before = tainted.len();
        for b in &f.blocks {
            for i in &b.insts {
                let mut reads = Vec::new();
                visit_value_operands(&i.kind, |v| reads.push(v));
                let read_tainted = reads.iter().any(|v| tainted.contains(v));
                let result_tainted = i.result.is_some_and(|r| tainted.contains(&r));
                match &i.kind {
                    InstKind::Call(_, args) => {
                        let name = callee_name(module, &i.kind).unwrap_or("");
                        if read_tainted {
                            if PASS_THROUGH.contains(&name) {
                                if let Some(r) = i.result {
                                    tainted.insert(r);
                                }
                            } else if CONTAINER_STORES.contains(&name) {
                                if let Some(Operand::Value(slot)) = args.first() {
                                    tainted.insert(*slot);
                                }
                            } else if !SINKS.contains(&name) {
                                return Some(format!("handed to `{name}`"));
                            }
                        }
                        if result_tainted && PASS_THROUGH.contains(&name) {
                            tainted.extend(reads.iter().copied());
                        }
                    }
                    InstKind::CallIndirect(..) if read_tainted => {
                        return Some("handed to an indirect call".into());
                    }
                    InstKind::Store(val, ptr, _) => {
                        let val_tainted = matches!(val, Operand::Value(v) if tainted.contains(v));
                        let ptr_tainted = matches!(ptr, Operand::Value(p) if tainted.contains(p));
                        if val_tainted {
                            if is_slot(ptr) {
                                if let Operand::Value(p) = ptr {
                                    tainted.insert(*p);
                                }
                            } else if !ptr_tainted {
                                return Some("stored through a non-local pointer".into());
                            }
                        }
                        if ptr_tainted && let Operand::Value(v) = val {
                            tainted.insert(*v);
                        }
                    }
                    InstKind::StoreDyn(val, ..) | InstKind::StoreDynScaled8(val, ..) if matches!(val, Operand::Value(v) if tainted.contains(v)) =>
                    {
                        return Some("stored through a dynamic index".into());
                    }
                    InstKind::ICmp(..) | InstKind::FCmp(..) => {}
                    InstKind::Load(_, ptr, _) => {
                        if read_tainted && let Some(r) = i.result {
                            tainted.insert(r);
                        }
                        if result_tainted && let Operand::Value(p) = ptr {
                            tainted.insert(*p);
                        }
                    }
                    InstKind::Select(_, _, t, e) => {
                        if read_tainted && let Some(r) = i.result {
                            tainted.insert(r);
                        }
                        if result_tainted {
                            for o in [t, e] {
                                if let Operand::Value(v) = o {
                                    tainted.insert(*v);
                                }
                            }
                        }
                    }
                    _ => {
                        if read_tainted && let Some(r) = i.result {
                            tainted.insert(r);
                        }
                        if result_tainted {
                            tainted.extend(reads.iter().copied());
                        }
                    }
                }
            }
            if let Terminator::Ret(Some(Operand::Value(v))) = &b.term
                && tainted.contains(v)
            {
                return Some("returned".into());
            }
        }
        if tainted.len() == before {
            return None;
        }
    }
}

/// Do every class's cells stay inside their prologue, in every fn, a linked unit's too
/// ([`crate::back::units::unit_cells_private`])?
pub fn class_cells_stay_private(module: &Module) -> bool {
    let diag = std::env::var_os("TORAJS_CLASS_ELIDE_DIAG").is_some();
    let unit = crate::back::units::unit_cells_private(module);
    unit && module.funcs.iter().all(|f| match first_escape(module, f) {
        None => true,
        Some(why) => {
            if diag {
                eprintln!("[class-elide] escape in {}: {why}", f.name);
            }
            false
        }
    })
}
