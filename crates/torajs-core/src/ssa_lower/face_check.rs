//! `TORAJS_FACE_CHECK=1`: a run-time check that every indirect call
//! reaching a function whose address the program takes passes and reads
//! the values in the representation that function was compiled for.
//! Off, the module is not touched.
//!
//! Each `call_indirect` stores, just before the call, the callee address
//! it jumps to, its own signature class and its site number in three
//! hidden globals. Each function whose address some `fn_addr` takes
//! opens with a call of a check function: when the stored address is
//! its own, the check clears it and compares the stored class with the
//! classes it is compatible with, printing a violation line to stderr
//! when none matches. Another caller's leftovers name another address,
//! so a direct call, or a call the runtime makes, is never judged.
//!
//! Compatible means equal representations (`i1`, `i32`, `i64`, `f64`,
//! a boxed `any`, a pointer): the return unless the site discards it,
//! and every parameter the callee declares, which may not outnumber
//! the arguments the site passes. Only calls that run are checked, so
//! a clean run bounds the violations from below.
//!
//! The build prints one `FACECHECK site` line per call site and one
//! `FACECHECK fn` line per checked function; a violating call prints
//! `-(7770000000000000000 + site * 1000000 + callee)`.

use crate::ssa::{DataId, GlobalTarget};
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::ssa::{
    BinOp, BlockId, FuncId, Function, IPred, Inst, InstKind, Module, Operand, Terminator, Type,
    ValueId, visit_terminator_values, visit_value_operands,
};

const ADDR: &str = "__torajs_face_check_addr";
const CLASS: &str = "__torajs_face_check_class";
const SITE: &str = "__torajs_face_check_site";
const COUNT: &str = "__torajs_face_check_count";
/// violation lines printed per run at most
const LIMIT: i64 = 256;
const MARK: i64 = 7_770_000_000_000_000_000;

pub(crate) fn instrument(module: &mut Module) {
    if std::env::var("TORAJS_FACE_CHECK").as_deref() != Ok("1") {
        return;
    }
    let find = |n: &str| {
        module
            .kernel_named(n)
            .unwrap_or_else(|| panic!("face check: `{n}` is not declared"))
    };
    // the four globals go in last; until they are sorted in with the
    // rest, these are the ids they are pushed at
    let cell = |k: u32| DataId(module.data_globals.len() as u32 + k);
    let rt = Runtime {
        print: find("__torajs_print_i64"),
        to_err: find("__torajs_io_sink_to_stderr"),
        to_out: find("__torajs_io_sink_to_stdout"),
        addr: cell(0),
        class: cell(1),
        site: cell(2),
        count: cell(3),
    };
    let callees = address_taken(module);
    let sites = call_sites(module);
    let mut report = String::new();
    // a site's class: its signature and whether it reads the return
    let mut classes: BTreeMap<(u32, bool), i64> = BTreeMap::new();
    for s in &sites {
        let next = classes.len() as i64 + 1;
        classes.entry((s.sig, s.discards)).or_insert(next);
    }
    for (n, s) in sites.iter().enumerate() {
        let (ps, r) = &module.signatures[s.sig as usize];
        report.push_str(&format!(
            "FACECHECK site {} in {} sig={:?}->{:?} discards={}\n",
            n + 1,
            module.funcs[s.func].name.as_str(),
            ps,
            r,
            s.discards
        ));
    }
    // the check functions, one per set of compatible classes
    let mut checks: HashMap<Vec<i64>, crate::ssa::RtBody> = HashMap::new();
    let mut entries: Vec<(FuncId, Type, crate::ssa::RtBody)> = Vec::new();
    for (&fid, &addr_ty) in &callees {
        let fid = FuncId(fid);
        let f = &module.funcs[fid.0 as usize];
        let own: Vec<Type> = f.params.iter().map(|&p| f.value_type(p)).collect();
        let ok: Vec<i64> = (classes.iter())
            .filter(|((sig, discards), _)| {
                let (ps, r) = &module.signatures[*sig as usize];
                compatible((ps, *r, *discards), (&own, f.ret))
            })
            .map(|(_, &k)| k)
            .collect();
        report.push_str(&format!(
            "FACECHECK fn {} {} sig={:?}->{:?}\n",
            fid.0,
            f.name.as_str(),
            own,
            f.ret
        ));
        let check = match checks.get(&ok) {
            Some(&c) => c,
            None => {
                let name = format!("__torajs_face_check_{}", checks.len());
                let c = crate::ssa::RtBody::push(module, check_fn(name, &ok, &rt));
                let switch = crate::ssa::throw_ledger::switch_from_env();
                if switch > 0 {
                    let f = &module.funcs[c.fid().0 as usize];
                    let strays =
                        crate::ssa_lower::throw_settle::reconcile::rt_body_strays(module, f);
                    assert!(
                        switch < 2 || strays == 0,
                        "{strays} calls of a runtime body reach user code"
                    );
                    if strays > 0 {
                        eprintln!(
                            "THROW-SETTLE\tR4\t0\t{}\trt-body-call\t-\t{strays}\t0",
                            f.name.as_str()
                        );
                    }
                }
                checks.insert(ok, c);
                c
            }
        };
        entries.push((fid, addr_ty, check));
    }
    for (n, s) in sites.iter().enumerate().rev() {
        let k = classes[&(s.sig, s.discards)];
        mark_site(&mut module.funcs[s.func], s, (k, n as i64 + 1), &rt);
    }
    for (fid, addr_ty, check) in entries {
        open_with_check(&mut module.funcs[fid.0 as usize], fid, addr_ty, check);
    }
    for name in [ADDR, CLASS, SITE, COUNT] {
        module.data_globals.push(crate::ssa::DataGlobal {
            kind: crate::ssa::DataGlobalKind::Binding,
            name: name.to_string(),
            ty: Type::I64,
        });
    }
    let perm = crate::ssa::sort_data_globals(&mut module.data_globals);
    crate::ssa::remap_data_ids(module, &perm);
    eprint!("{report}");
}

struct Runtime {
    print: crate::ssa::Kernel,
    to_err: crate::ssa::Kernel,
    to_out: crate::ssa::Kernel,
    /// the data globals named `ADDR`, `CLASS`, `SITE` and `COUNT`
    addr: DataId,
    class: DataId,
    site: DataId,
    count: DataId,
}

struct Site {
    func: usize,
    block: usize,
    idx: usize,
    sig: u32,
    discards: bool,
}

/// The functions with a body some `fn_addr` takes the address of, with
/// the type that address carries.
fn address_taken(module: &Module) -> BTreeMap<u32, Type> {
    let mut out = BTreeMap::new();
    for f in &module.funcs {
        for b in &f.blocks {
            for i in &b.insts {
                if let (InstKind::FnAddr(fid), Some(r)) = (&i.kind, i.result)
                    && !module.funcs[fid.0 as usize].blocks.is_empty()
                {
                    out.entry(fid.0).or_insert(f.value_type(r));
                }
            }
        }
    }
    out
}

fn call_sites(module: &Module) -> Vec<Site> {
    let mut out = Vec::new();
    for (fi, f) in module.funcs.iter().enumerate() {
        let mut used: HashSet<ValueId> = HashSet::new();
        for b in &f.blocks {
            for i in &b.insts {
                visit_value_operands(&i.kind, |v| {
                    used.insert(v);
                });
            }
            visit_terminator_values(&b.term, |v| {
                used.insert(v);
            });
        }
        for (bi, b) in f.blocks.iter().enumerate() {
            for (ii, i) in b.insts.iter().enumerate() {
                if let InstKind::CallIndirect(_, sig, _, _) = &i.kind {
                    let discards = i.result.is_none_or(|r| !used.contains(&r));
                    out.push(Site {
                        func: fi,
                        block: bi,
                        idx: ii,
                        sig: sig.0,
                        discards,
                    });
                }
            }
        }
    }
    out
}

/// The representation a value of `t` travels in.
fn repr(t: Type) -> Type {
    match t {
        Type::I64 | Type::F64 | Type::I32 | Type::Bool | Type::Void | Type::Any => t,
        Type::Inline(_) | Type::Vec(_) => t,
        _ => Type::Ptr,
    }
}

fn compatible(
    (site_ps, site_ret, discards): (&[Type], Type, bool),
    (own_ps, own_ret): (&[Type], Type),
) -> bool {
    let ret = discards || site_ret == Type::Void || repr(site_ret) == repr(own_ret);
    let params = own_ps.len() <= site_ps.len()
        && own_ps
            .iter()
            .zip(site_ps)
            .all(|(a, b)| repr(*a) == repr(*b));
    ret && params
}

fn global(f: &mut Function, b: BlockId, idx: usize, data: DataId) -> ValueId {
    f.insert_inst(
        b,
        idx,
        InstKind::GlobalRef(GlobalTarget::Data(data)),
        Type::Ptr,
    )
}

fn insert_void(f: &mut Function, b: BlockId, idx: usize, kind: InstKind) {
    f.blocks[b.0 as usize].insts.insert(
        idx,
        Inst {
            result: None,
            kind,
            origin: None,
        },
    );
}

/// Ahead of the site's call: its callee address, class and number.
fn mark_site(f: &mut Function, s: &Site, (class, site): (i64, i64), rt: &Runtime) {
    let b = BlockId(s.block as u32);
    let InstKind::CallIndirect(_, _, callee, _) = &f.blocks[s.block].insts[s.idx].kind else {
        unreachable!("face check: site moved");
    };
    let callee = *callee;
    let at = s.idx;
    // inserted back to front at `at`, so they run in reverse order
    for (data, value) in [
        (rt.site, Operand::ConstI64(site)),
        (rt.class, Operand::ConstI64(class)),
    ] {
        let g = global(f, b, at, data);
        insert_void(f, b, at + 1, InstKind::Store(value, Operand::Value(g), 0));
    }
    let addr = f.insert_inst(b, at, InstKind::PtrToInt(callee), Type::I64);
    let g = global(f, b, at + 1, rt.addr);
    let op = Operand::Value(addr);
    insert_void(f, b, at + 2, InstKind::Store(op, Operand::Value(g), 0));
}

/// The function's first instructions hand its own address to `check`.
fn open_with_check(f: &mut Function, fid: FuncId, addr_ty: Type, check: crate::ssa::RtBody) {
    let b = BlockId(0);
    let a = f.insert_inst(b, 0, InstKind::FnAddr(fid), addr_ty);
    let ai = f.insert_inst(b, 1, InstKind::PtrToInt(Operand::Value(a)), Type::I64);
    let args = vec![Operand::Value(ai), Operand::ConstI64(i64::from(fid.0))];
    insert_void(f, b, 2, InstKind::call(check, args));
}

/// `fn(addr, callee)`: when the stored address is `addr`, clear it and
/// report the stored class unless it is one of `ok`.
fn check_fn(name: String, ok: &[i64], rt: &Runtime) -> Function {
    let mut f = Function::new(name, Type::Void);
    let addr = f.add_param(Type::I64, "addr");
    let callee = f.add_param(Type::I64, "callee");
    let entry = f.add_block();
    let ret = f.add_block();
    f.set_term(ret, Terminator::Ret(None));
    let g = f.append_inst(
        entry,
        InstKind::GlobalRef(GlobalTarget::Data(rt.addr)),
        Type::Ptr,
        None,
    );
    let stored = f.append_inst(
        entry,
        InstKind::Load(Type::I64, Operand::Value(g), 0),
        Type::I64,
        None,
    );
    let mine = f.append_inst(
        entry,
        InstKind::ICmp(IPred::Eq, Operand::Value(stored), Operand::Value(addr)),
        Type::Bool,
        None,
    );
    let judge = f.add_block();
    f.set_term(entry, cond(mine, judge, ret));
    f.append_void(
        judge,
        InstKind::Store(Operand::ConstI64(0), Operand::Value(g), 0),
    );
    let gk = f.append_inst(
        judge,
        InstKind::GlobalRef(GlobalTarget::Data(rt.class)),
        Type::Ptr,
        None,
    );
    let class = f.append_inst(
        judge,
        InstKind::Load(Type::I64, Operand::Value(gk), 0),
        Type::I64,
        None,
    );
    let mut at = judge;
    for &k in ok {
        let hit = f.append_inst(
            at,
            InstKind::ICmp(IPred::Eq, Operand::Value(class), Operand::ConstI64(k)),
            Type::Bool,
            None,
        );
        let next = f.add_block();
        f.set_term(at, cond(hit, ret, next));
        at = next;
    }
    let gn = f.append_inst(
        at,
        InstKind::GlobalRef(GlobalTarget::Data(rt.count)),
        Type::Ptr,
        None,
    );
    let n = f.append_inst(
        at,
        InstKind::Load(Type::I64, Operand::Value(gn), 0),
        Type::I64,
        None,
    );
    let under = f.append_inst(
        at,
        InstKind::ICmp(IPred::Slt, Operand::Value(n), Operand::ConstI64(LIMIT)),
        Type::Bool,
        None,
    );
    let print = f.add_block();
    f.set_term(at, cond(under, print, ret));
    let bin = |f: &mut Function, op, a, b| {
        f.append_inst(print, InstKind::BinOp(op, a, b), Type::I64, None)
    };
    let n1 = bin(&mut f, BinOp::Add, Operand::Value(n), Operand::ConstI64(1));
    f.append_void(
        print,
        InstKind::Store(Operand::Value(n1), Operand::Value(gn), 0),
    );
    let gs = f.append_inst(
        print,
        InstKind::GlobalRef(GlobalTarget::Data(rt.site)),
        Type::Ptr,
        None,
    );
    let site = f.append_inst(
        print,
        InstKind::Load(Type::I64, Operand::Value(gs), 0),
        Type::I64,
        None,
    );
    let scaled = bin(
        &mut f,
        BinOp::Mul,
        Operand::Value(site),
        Operand::ConstI64(1_000_000),
    );
    let both = bin(
        &mut f,
        BinOp::Add,
        Operand::Value(scaled),
        Operand::Value(callee),
    );
    let marked = bin(
        &mut f,
        BinOp::Add,
        Operand::Value(both),
        Operand::ConstI64(MARK),
    );
    let line = bin(
        &mut f,
        BinOp::Sub,
        Operand::ConstI64(0),
        Operand::Value(marked),
    );
    f.append_void(print, InstKind::call(rt.to_err, Vec::new()));
    f.append_void(print, InstKind::call(rt.print, vec![Operand::Value(line)]));
    f.append_void(print, InstKind::call(rt.to_out, Vec::new()));
    f.set_term(print, Terminator::Br(ret));
    f
}

fn cond(c: ValueId, then_blk: BlockId, else_blk: BlockId) -> Terminator {
    Terminator::CondBr {
        cond: Operand::Value(c),
        then_blk,
        else_blk,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pointer_of_any_kind_is_one_representation() {
        let site = [Type::Ptr, Type::F64];
        assert!(compatible(
            (&site, Type::Bool, false),
            (&[Type::Str, Type::F64], Type::Bool)
        ));
        assert!(!compatible(
            (&site, Type::Bool, false),
            (&[Type::Ptr, Type::Any], Type::Bool)
        ));
    }

    #[test]
    fn a_discarded_return_is_never_read() {
        let site = [Type::Ptr];
        assert!(!compatible(
            (&site, Type::Bool, false),
            (&[Type::Ptr], Type::Any)
        ));
        assert!(compatible(
            (&site, Type::Bool, true),
            (&[Type::Ptr], Type::Any)
        ));
        assert!(compatible(
            (&site, Type::Void, false),
            (&[Type::Ptr], Type::Any)
        ));
    }

    #[test]
    fn the_callee_may_declare_fewer_parameters_not_more() {
        let site = [Type::Ptr, Type::Any];
        assert!(compatible(
            (&site, Type::Any, false),
            (&[Type::Ptr], Type::Any)
        ));
        assert!(!compatible(
            (&[Type::Ptr], Type::Any, false),
            (&site, Type::Any)
        ));
    }
}
