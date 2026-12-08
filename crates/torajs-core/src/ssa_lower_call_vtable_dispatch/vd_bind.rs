//! The `__vd_` declarations ([`super::vd`]): declared before any body
//! is lowered, and bound once every body is.
//!
//! A declaration `__vd_<C>__<m>` exists for each open class `C` and
//! each slot name `m` whose body in `C`'s vtable row has a signature,
//! on that signature. Each one a call names is bound in
//! `Module::vd_binds`: to that body when every instance a receiver of
//! `C` may hold runs it (the call costs what a direct call does),
//! otherwise to `__vdt_<m>`, a body that reads slot `m` of its
//! receiver's vtable and calls through it, one per slot name and
//! signature. A receiver of `C` holds instances of `C`'s descendants
//! and of each class the checker admitted into it by its members
//! (`Ast::class_crossings`); a program that admits other values into a
//! class type (`Ast::class_open`) may hold any class's.

use std::collections::{BTreeSet, HashMap};

use super::devirt::declared_below;
use super::vd::decl_name;
use crate::ast::{Ast, method_owner_is_in_chain as at_or_below};
use crate::check_assignable::class_crossing::held;
use crate::ssa::{BinOp, FnTable, FuncId, Function, InstKind, Module, Operand, SigId};
use crate::ssa::{Terminator, Type};
use crate::ssa_lower::OBJ_VTABLE_OFF;
use crate::ssa_lower_module_metadata_vtables::row_bodies;

const TRAMPOLINE_PREFIX: &str = "__vdt_";

/// The body a class row holds in a method's slot.
type RowBody<'a> = dyn Fn(&str, &str) -> Option<FuncId> + 'a;

/// Each open class, slot name and the body the class's vtable row holds
/// in that slot, in a fixed order.
fn pairs(ast: &Ast, fn_table: &FnTable) -> Vec<(String, String, FuncId)> {
    let open: BTreeSet<&String> = ast.units.open.iter().collect();
    let slots: BTreeSet<&String> = ast.method_index.keys().collect();
    let row_body = row_bodies(ast, fn_table);
    let mut out = Vec::new();
    for c in open {
        for m in &slots {
            if let Some(body) = row_body(c, m) {
                out.push((c.clone(), (*m).clone(), body));
            }
        }
    }
    out
}

/// Declare every `__vd_` pair whose body has a signature; nothing when
/// the switch is off.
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
        let Some(&sig) = fn_sig_ids.get(&body) else {
            continue;
        };
        let (params, ret) = &fn_sigs[sig.0 as usize];
        let name = decl_name(&c, &m);
        let mut f = Function::new(name.as_str(), *ret);
        for ty in params {
            f.add_unnamed_param(*ty);
        }
        f.origin = crate::ssa::FnOrigin::VD_DECL;
        let fid = module.add_function(f);
        fn_table.insert(name, fid);
        fn_sig_ids.insert(fid, sig);
    }
}

/// Why a declaration binds where it does: `Direct` when every instance a
/// receiver of the class may hold runs the body for the method (module
/// doc), otherwise the first reason one may not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    Direct,
    /// `Ast::class_open`: the program admits other values into a class type
    Open,
    /// a descendant declares the method
    Overridden,
    /// a class admitted by its members runs another body
    Crossing,
}

fn one_body(ast: &Ast, row_body: &RowBody<'_>, (class, m): (&str, &str), body: FuncId) -> Held {
    let parents = &ast.class_parents;
    let owners = ast.method_owners.get(m).map_or(&[][..], Vec::as_slice);
    if ast.class_open {
        return Held::Open;
    }
    if declared_below(parents, class, owners) {
        return Held::Overridden;
    }
    let held = held(parents, &ast.class_crossings, class);
    let one = (held.iter())
        .filter(|h| !at_or_below(parents, class, h.as_str()))
        .all(|h| row_body(h, m) == Some(body));
    if one { Held::Direct } else { Held::Crossing }
}

/// Bind every `__vd_` declaration a body calls (module doc); runs once
/// every body is lowered and `module.signatures` is final. A unit
/// compiled on its own binds none: the program that links it does.
pub(crate) fn bind(
    ast: &Ast,
    module: &mut Module,
    fn_table: &FnTable,
    fn_sig_ids: &crate::ssa::id_hash::HashMap<FuncId, SigId>,
) {
    if !ast.units.vd || ast.units.unit.is_some() {
        return;
    }
    let decls: HashMap<FuncId, (String, String, FuncId)> = (pairs(ast, fn_table).into_iter())
        .filter_map(|(c, m, body)| Some((*fn_table.get(&decl_name(&c, &m))?, (c, m, body))))
        .collect();
    let called: BTreeSet<u32> = (module.funcs.iter())
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.insts)
        .filter_map(|i| match &i.kind {
            InstKind::Call(g, _) if decls.contains_key(&g.fid()) => Some(g.fid().0),
            _ => None,
        })
        .collect();
    let row_body = row_bodies(ast, fn_table);
    let mut trampolines: HashMap<(String, u32), FuncId> = HashMap::new();
    let diag = std::env::var("TORAJS_VD_DIAG").as_deref() == Ok("1");
    for d in called.into_iter().map(FuncId) {
        let (class, m, body) = &decls[&d];
        let sig = fn_sig_ids[&d];
        let held = one_body(ast, &row_body, (class, m), *body);
        if diag {
            eprintln!("[vd] {} {held:?}", decl_name(class, m));
        }
        let target = if held == Held::Direct {
            *body
        } else if let Some(&t) = trampolines.get(&(m.clone(), sig.0)) {
            t
        } else {
            let t = trampoline(module, ast.method_index[m], m, sig, trampolines.len());
            trampolines.insert((m.clone(), sig.0), t);
            t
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
    // the body bound to the declaration answers, and throws, to the
    // declaration's caller
    let callee = (sig, Operand::Value(fn_ptr));
    let unknown = crate::ssa::Callee::Unknown;
    let (r, group) = f
        .call_user_indirect(b, callee, argv, Some(ret), unknown)
        .split();
    group.forwarded(&mut f);
    let r = (ret != Type::Void).then_some(Operand::Value(r));
    f.set_term(b, Terminator::Ret(r));
    module.add_function(f)
}
