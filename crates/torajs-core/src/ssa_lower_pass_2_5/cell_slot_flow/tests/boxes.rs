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
    // the declaring side: boxes an `any` payload and stores the
    // box into the env it builds for the closure
    let mut m = module();
    m.funcs.push(Function::new("__closure_0", Type::Void));
    body(&mut m, |f, entry| {
        let v = any(f, entry);
        let bx = f.append_inst(entry, InstKind::Call(FuncId(1), vec![v]), Type::Ptr, None);
        let env = f.append_inst(
            entry,
            InstKind::Call(FuncId(0), vec![Operand::ConstI64(56)]),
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
    assert_eq!(open_sids(&m, &envs).0, vec![false, false, true]);
    assert_eq!(open(&m), vec![false, false, false]);
}
