//! The `__vd_` declarations ([`super::vd`]): declared before any body
//! is lowered, and bound once every body is.
//!
//! A declaration `__vd_<C>__<m>` exists for each open class `C` and
//! each slot name `m` some class on `C`'s ancestor chain (`C` included)
//! declares with a plain body, on that body's signature. Each one a
//! call names is bound in `Module::vd_binds`: to that body when no
//! class below `C` declares `m` (the call costs what a direct call
//! does), otherwise to `__vdt_<m>`, a body that reads slot `m` of its
//! receiver's vtable and calls through it, one per slot name and
//! signature.

use std::collections::{BTreeSet, HashMap};

use super::devirt::declared_below;
use super::vd::decl_name;
use crate::ast::Ast;
use crate::ssa::{BinOp, FnTable, FuncId, Function, InstKind, Module, Operand, SigId};
use crate::ssa::{Terminator, Type};
use crate::ssa_lower::OBJ_VTABLE_OFF;

const TRAMPOLINE_PREFIX: &str = "__vdt_";

/// Each open class, slot name and the plain body the class resolves
/// the name to, in a fixed order.
fn pairs(ast: &Ast, fn_table: &FnTable) -> Vec<(String, String, FuncId)> {
    let open: BTreeSet<&String> = ast.units.open.iter().collect();
    let slots: BTreeSet<&String> = ast.method_index.keys().collect();
    let mut out = Vec::new();
    for c in open {
        for m in &slots {
            if let Some(body) = resolve(ast, fn_table, c, m) {
                out.push((c.clone(), (*m).clone(), body));
            }
        }
    }
    out
}

/// The plain `__cm_<X>__<m>` body the first class `X` up from `class`
/// declaring `m` has; a generic declarer has none.
fn resolve(ast: &Ast, fn_table: &FnTable, class: &str, m: &str) -> Option<FuncId> {
    let mut cur = Some(class.to_string());
    while let Some(c) = cur {
        if let Some(&fid) = fn_table.get(&format!("__cm_{c}__{m}")) {
            return Some(fid);
        }
        if ast.method_owners.get(m).is_some_and(|o| o.contains(&c)) {
            return None;
        }
        cur = ast.class_parents.get(&c).cloned().flatten();
    }
    None
}

/// Declare every `__vd_` pair; nothing when the switch is off.
pub(crate) fn declare(
    ast: &Ast,
    module: &mut Module,
    fn_table: &mut FnTable,
    fn_sigs: &crate::ssa::FnSigs,
    fn_sig_ids: &mut crate::ssa::id_hash::HashMap<FuncId, SigId>,
) {
    if !ast.units.vd {
        return;
    }
    for (c, m, body) in pairs(ast, fn_table) {
        let sig = fn_sig_ids[&body];
        let (params, ret) = &fn_sigs[sig.0 as usize];
        let name = decl_name(&c, &m);
        let mut f = Function::new(name.as_str(), *ret);
        for ty in params {
            f.add_unnamed_param(*ty);
        }
        let fid = module.add_function(f);
        fn_table.insert(name, fid);
        fn_sig_ids.insert(fid, sig);
    }
}

/// Bind every `__vd_` declaration a body calls (module doc); runs once
/// every body is lowered and `module.signatures` is final.
pub(crate) fn bind(
    ast: &Ast,
    module: &mut Module,
    fn_table: &FnTable,
    fn_sig_ids: &crate::ssa::id_hash::HashMap<FuncId, SigId>,
) {
    if !ast.units.vd {
        return;
    }
    let decls: HashMap<FuncId, (String, String, FuncId)> = (pairs(ast, fn_table).into_iter())
        .map(|(c, m, body)| (fn_table[&decl_name(&c, &m)], (c, m, body)))
        .collect();
    let called: BTreeSet<u32> = (module.funcs.iter())
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.insts)
        .filter_map(|i| match i.kind {
            InstKind::Call(g, _) if decls.contains_key(&g) => Some(g.0),
            _ => None,
        })
        .collect();
    let mut trampolines: HashMap<(String, u32), FuncId> = HashMap::new();
    for d in called.into_iter().map(FuncId) {
        let (class, m, body) = &decls[&d];
        let owners = ast.method_owners.get(m).map_or(&[][..], Vec::as_slice);
        let sig = fn_sig_ids[&d];
        let target = if declared_below(&ast.class_parents, class, owners) {
            let key = (m.clone(), sig.0);
            if let Some(&t) = trampolines.get(&key) {
                t
            } else {
                let t = trampoline(module, ast.method_index[m], m, sig, trampolines.len());
                trampolines.insert(key, t);
                t
            }
        } else {
            assert_eq!(
                fn_sig_ids.get(body),
                Some(&sig),
                "{}: bound to a body on another signature",
                module.func_name(d)
            );
            *body
        };
        module.vd_binds.push((d, target));
    }
}

/// `__vdt_<m>`: read slot `idx` of the receiver's vtable, add the
/// table base back and call through it on signature `sig`, every
/// argument passed on; the `n`th made, so a second signature for `m`
/// gets a name of its own.
fn trampoline(module: &mut Module, idx: u32, m: &str, sig: SigId, n: usize) -> FuncId {
    let (params, ret) = module.signatures[sig.0 as usize].clone();
    let name = match module
        .funcs
        .iter()
        .any(|f| f.name == *format!("{TRAMPOLINE_PREFIX}{m}"))
    {
        false => format!("{TRAMPOLINE_PREFIX}{m}"),
        true => format!("{TRAMPOLINE_PREFIX}{m}__{n}"),
    };
    let mut f = Function::new(name.as_str(), ret);
    let argv: Vec<Operand> = (params.iter())
        .map(|t| Operand::Value(f.add_unnamed_param(*t)))
        .collect();
    let b = f.add_block();
    let vt = f.append_inst(
        b,
        InstKind::Load(Type::Ptr, argv[0], OBJ_VTABLE_OFF),
        Type::Ptr,
        None,
    );
    let rel = f.append_inst(
        b,
        InstKind::Load(Type::I64, Operand::Value(vt), u64::from(idx) * 8),
        Type::I64,
        None,
    );
    let at = InstKind::BinOp(BinOp::Add, Operand::Value(vt), Operand::Value(rel));
    let fn_ptr = f.append_inst(b, at, Type::Ptr, None);
    let call = InstKind::CallIndirect(sig, Operand::Value(fn_ptr), argv);
    let r = f.append_inst(b, call, ret, None);
    let r = (ret != Type::Void).then_some(Operand::Value(r));
    f.set_term(b, Terminator::Ret(r));
    module.add_function(f)
}
