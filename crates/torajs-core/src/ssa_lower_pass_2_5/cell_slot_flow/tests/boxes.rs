//! A capture box carries the payload its allocator is handed into the
//! box the closure's capture list types.

use super::*;

/// A boxed capture of layout 2 neither function reads as a cell:
/// the box is typed by the closure's capture list on both sides.
#[test]
fn a_capture_box_is_typed_by_the_closures_capture_list() {
    let mut m = module();
    // the closure body: loads the box from its env and writes an
    // `any` into it
    let mut clo = Function::new("__closure_0", Type::Void);
    let p0 = clo.add_param(Type::Ptr, "__env");
    let entry = clo.add_block();
    let slot = clo.append_inst(entry, InstKind::Alloca(Type::Ptr), Type::Ptr, None);
    clo.append_void(
        entry,
        InstKind::Store(Operand::Value(p0), Operand::Value(slot), 0),
    );
    let env = clo.append_inst(
        entry,
        InstKind::Load(Type::Ptr, Operand::Value(slot), 0),
        Type::Ptr,
        None,
    );
    let bx = clo.append_inst(
        entry,
        InstKind::Load(Type::Ptr, Operand::Value(env), CLOSURE_CAP_BASE_OFF),
        Type::Ptr,
        None,
    );
    let v = any(&mut clo, entry);
    clo.append_void(entry, InstKind::Store(v, Operand::Value(bx), 0));
    clo.set_term(entry, Terminator::Ret(None));
    let clo_id = FuncId(m.funcs.len() as u32);
    m.funcs.push(clo);
    let mut envs = EnvLayouts::new();
    envs.insert(clo_id, vec![(Type::Obj(StructId(2)), true)]);
    assert_eq!(open_sids(&m, &envs).0, vec![false, false, true]);
    assert_eq!(boxing_side(BOX_ALLOCS[0], &envs), vec![false, false, true]);
    let none = EnvLayouts::new();
    assert_eq!(boxing_side(BOX_ALLOCS[0], &none), vec![false, false, false]);
}

/// Every capture-box allocator, whatever payload kind it records, hands
/// its argument to the box the closure's capture list types.
#[test]
fn every_capture_box_allocator_carries_its_payload_into_the_box() {
    let mut envs = EnvLayouts::new();
    envs.insert(FuncId(6), vec![(Type::Obj(StructId(2)), true)]);
    for name in BOX_ALLOCS {
        assert_eq!(boxing_side(name, &envs), vec![false, false, true], "{name}");
    }
}

/// The declaring side: boxes an `any` payload through the allocator
/// `alloc` and stores the box into the env it builds for the closure
/// (function 6).
fn boxing_side(alloc: &str, envs: &EnvLayouts) -> Vec<bool> {
    let mut m = module();
    m.funcs.push(Function::new("__closure_0", Type::Void));
    let clo_id = FuncId(6);
    let alloc = match m.funcs.iter().position(|f| f.name.as_str() == alloc) {
        Some(i) => FuncId(i as u32),
        None => {
            let mut decl = Function::new(alloc, Type::Ptr);
            decl.add_param(Type::I64, "n");
            m.funcs.push(decl);
            FuncId(m.funcs.len() as u32 - 1)
        }
    };
    body(&mut m, |f, entry| {
        let v = any(f, entry);
        let bx = f.append_inst(
            entry,
            InstKind::Call(crate::ssa::CallTarget::post_settle(alloc), vec![v]),
            Type::Ptr,
            None,
        );
        let env = f.append_inst(
            entry,
            InstKind::Call(
                crate::ssa::CallTarget::post_settle(FuncId(0)),
                vec![Operand::ConstI64(56)],
            ),
            Type::Ptr,
            None,
        );
        let fa = f.append_inst(entry, InstKind::FnAddr(clo_id), Type::Ptr, None);
        f.append_void(
            entry,
            InstKind::Store(Operand::Value(fa), Operand::Value(env), CLOSURE_FN_ADDR_OFF),
        );
        f.append_void(
            entry,
            InstKind::Store(
                Operand::Value(bx),
                Operand::Value(env),
                CLOSURE_CAP_BASE_OFF,
            ),
        );
    });
    open_sids(&m, envs).0
}
