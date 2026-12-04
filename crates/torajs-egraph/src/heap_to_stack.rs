//! Heap-to-stack promotion of non-escaping header cells — the SSA
//! analogue of LLVM Attributor's HeapToStack / HotSpot's scalar
//! replacement entry step. After inlining + devirt a closure env or
//! object literal whose every use sits in one function (the
//! `loopSum` env once `add` is inlined) still pays `obj_alloc` +
//! `obj_drop_sized`, and — worse — its captured fields reach the loop
//! as opaque heap loads, so the interval analysis sees `offset` as
//! Top and float demotion refuses the accumulator. Turning the cell
//! into an `alloca_bytes` hands its fields to the slot passes
//! (`slot_forward` / `mem2reg` / `phi_promote`), which forward the
//! stored constant into the loop.
//!
//! A candidate is `%b = call obj_alloc(N)` with every use of `%b` in
//! this allowlist (anything else keeps the heap cell):
//!
//! * address position of a constant-offset `Load` / `Store` (never
//!   the stored value)
//! * `icmp eq|ne %b, x` against anything but `%b` — a fresh
//!   allocation equals no other pointer, so it folds to a constant
//! * the paired `obj_drop_sized(%b, N)` — the free itself, deleted
//! * the paired `obj_free_cell(%b)` — the same free for a cell whose
//!   static slot cannot size it (an open sid, pass 2.5's settlement):
//!   the cell says what it is at run time, so no size needs to agree
//! * a runtime seam that is a no-op for a cell the runtime never saw:
//!   the unbuffer seams check `FLAG_BUFFERED` (only `cycle_buffer`
//!   sets it, and `%b` never reaches it), `weakref_target_dying`
//!   looks up a registry `%b` was never entered into, and the props
//!   seams release the expando bag at +24 — admitted only when every
//!   store into that word is a null constant
//!
//! * the field-write guard's slow leg `field_set_exotic(%b, name, ..)`
//!   where the guard's test of FROZEN / EXOTIC_FIELD dominates it: the
//!   bits' other writers take the cell as an argument (`obj_freeze`,
//!   `obj_flag_exotic_field`), which rejects it; the payload it carries
//!   escapes as usual, and its answer folds to 1, the store the leg
//!   would have let through. A set leg outside a guard is itself a
//!   writer and keeps the cell on the heap (`legs`)
//!
//! * the field-read guard's slow leg `field_get_exotic(%b, name)`,
//!   under the same test of EXOTIC_FIELD: the call goes, leaving the
//!   bare slot load behind a header test no writer can make true
//!
//! The same allowlist applies to the candidate's aliases through
//! unescaped stack slots (`owners`): the inliner's return slot and a
//! `let` slot carry the cell or null across a join, and a load from
//! them names the cell. Comparisons fold only on the candidate itself
//! — an alias may be null.
//!
//! The refcount header stays in memory: the inlined rc_dec still
//! counts it down and runs the field drops, only the final free is
//! gone. Frame slots are per-instruction, so an allocation inside a
//! loop reuses one slot — sound because every copy of `%b` goes
//! through a slot the stale-alias check proves dead when the
//! allocation runs again, so no previous iteration's cell is
//! reachable.
//!
//! Runs after inlining + devirt (which expose the single-function
//! shape) and before `slot_forward`. `TORAJS_HEAP_TO_STACK_OFF=1`
//! skips (bisect gate).

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{FuncId, Function, IPred, InstKind, Module, Operand, Terminator, ValueId};

use crate::rc_peephole::visit_value_operands;

mod apply;
mod legs;
mod owners;

const OBJ_ALLOC: &str = "__torajs_obj_alloc";
const OBJ_DROP_SIZED: &str = "__torajs_obj_drop_sized";
const OBJ_FREE_CELL: &str = "__torajs_obj_free_cell";
/// The typed field store's and field read's slow legs.
const FIELD_LEGS: [&str; 2] = [
    "__torajs_obj_field_set_exotic",
    "__torajs_obj_field_get_exotic",
];
/// Seams that only touch runtime state `%b` cannot be in.
const INERT_SEAMS: &[&str] = &["__torajs_weakref_target_dying"];
/// Seams that release the expando bag at `PROPS_OFF`.
const PROPS_SEAMS: &[&str] = &[
    "__torajs_closure_drop_props_slow",
    "__torajs_obj_props_drop_slow",
    "__torajs_obj_buffer_slow",
];
/// `OBJ_PROPS_OFF` / `CLOSURE_PROPS_OFF` in torajs-core `ssa_lower.rs`.
const PROPS_OFF: u64 = 24;
/// Frame budget per promoted cell (LLVM HeapToStack's default is 128;
/// a closure env with a few captures or a small literal fits).
const MAX_BYTES: i64 = 256;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HeapToStackStats {
    /// `obj_alloc` calls rewritten to `alloca_bytes`.
    pub promoted: u32,
    /// Allocation candidates kept on the heap by a use outside the
    /// allowlist.
    pub rejected: u32,
    /// Pointer comparisons folded to constants.
    pub cmps_folded: u32,
    /// `obj_drop_sized` / seam / field-guard calls deleted.
    pub calls_removed: u32,
    /// Stack slots that carry a promoted cell (or null) across a join.
    pub slots_followed: u32,
}

struct Fids {
    alloc: FuncId,
    drop_sized: Option<FuncId>,
    free_cell: Option<FuncId>,
    legs: HashSet<FuncId>,
    inert: HashSet<FuncId>,
    props: HashSet<FuncId>,
}

pub fn promote_module(module: &mut Module) -> HeapToStackStats {
    let mut stats = HeapToStackStats::default();
    let fid = |name: &str| crate::func_ids::find(module, name);
    let Some(alloc) = fid(OBJ_ALLOC) else {
        return stats;
    };
    let fids = Fids {
        alloc,
        drop_sized: fid(OBJ_DROP_SIZED),
        free_cell: fid(OBJ_FREE_CELL),
        legs: FIELD_LEGS.iter().filter_map(|n| fid(n)).collect(),
        inert: INERT_SEAMS.iter().filter_map(|n| fid(n)).collect(),
        props: PROPS_SEAMS.iter().filter_map(|n| fid(n)).collect(),
    };
    for func in module.funcs.iter_mut() {
        if !func.is_declaration() {
            promote_in_function(func, &fids, &mut stats);
        }
    }
    stats
}

fn promote_in_function(func: &mut Function, fids: &Fids, stats: &mut HeapToStackStats) {
    let mut cands = candidates(func, fids.alloc);
    if cands.is_empty() {
        return;
    }
    let owners::Owners {
        owner,
        slot_owner,
        mut bad,
        members,
    } = owners::follow(func, &cands);
    let own = |op: &Operand| match op {
        Operand::Value(v) => owner.get(v).copied(),
        _ => None,
    };
    let mut props_seam_users: HashSet<ValueId> = HashSet::default();
    let mut props_dirty: HashSet<ValueId> = HashSet::default();
    let mut legs_seen = false;
    let mark = |op: &Operand, bad: &mut HashSet<ValueId>| bad.extend(own(op));
    for block in &func.blocks {
        for inst in &block.insts {
            match &inst.kind {
                InstKind::Load(_, _, _) | InstKind::Identity(_) => {}
                InstKind::Store(val, ptr, off) => {
                    // a store of the cell is admitted only into its own slot
                    if let Some(c) = own(val)
                        && !(*off == 0
                            && matches!(ptr, Operand::Value(s) if slot_owner.get(s) == Some(&c)))
                    {
                        bad.insert(c);
                    }
                    if let Some(c) = own(ptr)
                        && touches_props(*off)
                        && !(*off == PROPS_OFF && is_null(val))
                    {
                        props_dirty.insert(c);
                    }
                }
                InstKind::ICmp(IPred::Eq | IPred::Ne, a, c) if a != c => {}
                InstKind::Call(f, args) => match args.as_slice() {
                    // every member of the group the release names has
                    // the size it frees
                    [b, Operand::ConstI64(n)]
                        if Some(f.fid()) == fids.drop_sized
                            && own(b).is_some_and(|c| {
                                members[&c].iter().all(|m| cands.get(m) == Some(n))
                            }) => {}
                    [b] if Some(f.fid()) == fids.free_cell && own(b).is_some() => {}
                    [Operand::Value(_)] if fids.inert.contains(f) => {}
                    [b] if fids.props.contains(f) => props_seam_users.extend(own(b)),
                    [b, rest @ ..] if fids.legs.contains(f) && own(b).is_some() => {
                        legs_seen = true;
                        rest.iter().for_each(|a| mark(a, &mut bad))
                    }
                    _ => args.iter().for_each(|a| mark(a, &mut bad)),
                },
                other => visit_value_operands(other, |v| mark(&Operand::Value(v), &mut bad)),
            }
        }
        match &block.term {
            Terminator::Ret(Some(op)) => mark(op, &mut bad),
            Terminator::CondBr { cond, .. } => mark(cond, &mut bad),
            Terminator::Br(_) | Terminator::Ret(None) | Terminator::Unreachable => {}
        }
    }
    bad.extend(props_seam_users.intersection(&props_dirty));
    if legs_seen {
        bad.extend(legs::unguarded(func, &fids.legs, &owner));
    }
    stats.rejected += bad.len() as u32;
    cands.retain(|v, _| !bad.contains(&owner[v]));
    if cands.is_empty() {
        return;
    }
    stats.slots_followed += slot_owner
        .values()
        .filter(|c| cands.contains_key(c))
        .count() as u32;
    let owner: HashMap<ValueId, ValueId> = owner
        .into_iter()
        .filter(|(_, c)| cands.contains_key(c))
        .collect();
    apply::apply(func, &cands, &owner, fids, stats);
}

/// `%b = call obj_alloc(N)` with N within the frame budget.
fn candidates(func: &Function, alloc: FuncId) -> HashMap<ValueId, i64> {
    let mut cands = HashMap::default();
    for block in &func.blocks {
        for inst in &block.insts {
            if let (InstKind::Call(f, args), Some(r)) = (&inst.kind, inst.result)
                && f.fid() == alloc
                && let [Operand::ConstI64(n)] = args.as_slice()
                && (1..=MAX_BYTES).contains(n)
            {
                cands.insert(r, *n);
            }
        }
    }
    cands
}

/// An 8-byte store at `off` writes some byte of the props word.
fn touches_props(off: u64) -> bool {
    off + 8 > PROPS_OFF && off < PROPS_OFF + 8
}

fn is_null(op: &Operand) -> bool {
    matches!(op, Operand::ConstPtrNull | Operand::ConstI64(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_core::ssa::{BinOp, Block, BlockId, Inst, Type, ValueInfo};

    fn decl(name: &str) -> Function {
        Function {
            name: name.into(),
            params: vec![],
            ret: Type::Void,
            blocks: vec![],
            values: vec![],
            current_origin: None,
            origin: Default::default(),
        }
    }

    fn val(r: u32, kind: InstKind) -> Inst {
        Inst {
            result: Some(ValueId(r)),
            kind,
            origin: None,
        }
    }

    fn void(kind: InstKind) -> Inst {
        Inst {
            result: None,
            kind,
            origin: None,
        }
    }

    const B: Operand = Operand::Value(ValueId(0));

    /// fids: 0 obj_alloc · 1 obj_drop_sized · 2 closure_drop_props_slow
    /// · 3 weakref_target_dying · 4 an unrelated callee · 6 obj_free_cell
    fn module_with(body: Vec<Inst>) -> Module {
        let main = Function {
            name: "main".into(),
            params: vec![],
            ret: Type::I64,
            blocks: vec![Block {
                id: BlockId(0),
                insts: body,
                term: Terminator::Ret(Some(Operand::Value(ValueId(1)))),
            }],
            values: vec![
                ValueInfo {
                    ty: Type::Ptr,
                    name: None
                };
                3
            ],
            current_origin: None,
            origin: Default::default(),
        };
        Module {
            funcs: vec![
                decl(OBJ_ALLOC),
                decl(OBJ_DROP_SIZED),
                decl("__torajs_closure_drop_props_slow"),
                decl("__torajs_weakref_target_dying"),
                decl("__torajs_other"),
                main,
                decl(OBJ_FREE_CELL),
            ],
            ..Default::default()
        }
    }

    fn cell(props: Operand, tail: Vec<Inst>) -> Vec<Inst> {
        let mut v = vec![
            val(
                0,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                    vec![Operand::ConstI64(56)],
                ),
            ),
            void(InstKind::Store(Operand::ConstI32(1), B, 0)),
            void(InstKind::Store(props, B, PROPS_OFF)),
            void(InstKind::Store(Operand::ConstI64(2), B, 48)),
            val(1, InstKind::Load(Type::I64, B, 48)),
            val(2, InstKind::ICmp(IPred::Eq, B, Operand::ConstPtrNull)),
            void(InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(3)),
                vec![B],
            )),
            void(InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(2)),
                vec![B],
            )),
            void(InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(1)),
                vec![B, Operand::ConstI64(56)],
            )),
        ];
        v.extend(tail);
        v
    }

    #[test]
    fn closure_env_shape_promotes() {
        let mut m = module_with(cell(Operand::ConstPtrNull, vec![]));
        let stats = promote_module(&mut m);
        assert_eq!(stats.promoted, 1);
        assert_eq!(stats.cmps_folded, 1);
        assert_eq!(stats.calls_removed, 3);
        let insts = &m.funcs[5].blocks[0].insts;
        assert!(matches!(insts[0].kind, InstKind::AllocaBytes(56)));
        assert!(!insts.iter().any(|i| matches!(i.kind, InstKind::Call(..))));
    }

    #[test]
    fn a_release_by_the_cell_promotes_too() {
        let mut body = cell(Operand::ConstPtrNull, vec![]);
        body.pop();
        body.push(void(InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(6)),
            vec![B],
        )));
        let mut m = module_with(body);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.calls_removed), (1, 3));
        let insts = &m.funcs[5].blocks[0].insts;
        assert!(matches!(insts[0].kind, InstKind::AllocaBytes(56)));
        assert!(!insts.iter().any(|i| matches!(i.kind, InstKind::Call(..))));
    }

    /// the leg tail behind the header test of `bits`: block 0 branches
    /// on `(load i32 %b +4 & bits) != 0` to block 1, which holds the
    /// insts after the cell body, and around it to block 2
    fn behind_test(mut m: Module, bits: u32) -> Module {
        let main = &mut m.funcs[5];
        let tail = main.blocks[0].insts.split_off(9);
        main.blocks[0].insts.extend([
            val(10, InstKind::Load(Type::I32, B, 4)),
            val(
                11,
                InstKind::BinOp(
                    BinOp::And,
                    Operand::Value(ValueId(10)),
                    Operand::ConstI32(bits as i32),
                ),
            ),
            val(
                12,
                InstKind::ICmp(IPred::Ne, Operand::Value(ValueId(11)), Operand::ConstI32(0)),
            ),
        ]);
        let ret = std::mem::replace(
            &mut main.blocks[0].term,
            Terminator::CondBr {
                cond: Operand::Value(ValueId(12)),
                then_blk: BlockId(1),
                else_blk: BlockId(2),
            },
        );
        main.blocks.push(Block {
            id: BlockId(1),
            insts: tail,
            term: ret.clone(),
        });
        main.blocks.push(Block {
            id: BlockId(2),
            insts: vec![],
            term: ret,
        });
        let i32_info = ValueInfo {
            ty: Type::I32,
            name: None,
        };
        main.values.resize(13, i32_info);
        m
    }

    /// the field-write leg on the cell behind its guard is never reached
    /// (nothing passed the cell to a header-bit writer); its answer
    /// folds to the store it would have let through
    fn with_field_leg(payload: Operand) -> Module {
        let leg = vec![
            Operand::ConstPtrNull,
            Operand::ConstI64(4),
            payload,
            Operand::ConstI64(1),
        ];
        let tail = vec![
            val(
                3,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(7)),
                    [vec![B], leg].concat(),
                ),
            ),
            val(
                4,
                InstKind::ICmp(IPred::Ne, Operand::Value(ValueId(3)), Operand::ConstI64(0)),
            ),
        ];
        let mut m = module_with(cell(Operand::ConstPtrNull, tail));
        m.funcs.push(decl(FIELD_LEGS[0]));
        let i64_info = ValueInfo {
            ty: Type::I64,
            name: None,
        };
        m.funcs[5].values.resize(5, i64_info);
        m
    }

    #[test]
    fn field_set_leg_on_the_cell_folds_to_the_store() {
        let mut m = behind_test(with_field_leg(Operand::ConstI64(9)), legs::LEG_BITS);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.calls_removed), (1, 4));
        let insts = &m.funcs[5].blocks[1].insts;
        assert!(!insts.iter().any(|i| matches!(i.kind, InstKind::Call(..))));
        assert!(insts.iter().any(|i| matches!(
            i.kind,
            InstKind::ICmp(IPred::Ne, Operand::ConstI64(1), Operand::ConstI64(0))
        )));
    }

    #[test]
    fn field_set_leg_carrying_the_cell_as_payload_stays_on_heap() {
        let mut m = behind_test(with_field_leg(B), legs::LEG_BITS);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.rejected), (0, 1));
    }

    /// a set leg no guard dominates — an object literal's any-lane
    /// store into a slot's sidecar — raises the bit itself, so the
    /// frame cell would lose the value it parks
    #[test]
    fn unguarded_field_set_leg_stays_on_heap() {
        let mut m = with_field_leg(Operand::ConstI64(9));
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.rejected), (0, 1));
    }

    /// a test that also passes on a bit a store can raise does not
    /// guard the leg
    #[test]
    fn field_set_leg_behind_a_wider_test_stays_on_heap() {
        // torajs_rc::flags::FLAG_OBJ_ABSENT_FIELD, raised by the literal's own store
        let wider = legs::LEG_BITS | (1 << (11 + 16));
        let mut m = behind_test(with_field_leg(Operand::ConstI64(9)), wider);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.rejected), (0, 1));
    }

    /// the field-read leg on the cell is as dead as the write leg; a
    /// cell passed as its name operand still escapes
    fn with_read_leg(name: Operand) -> Module {
        let tail = vec![val(
            3,
            InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(7)),
                vec![B, name],
            ),
        )];
        let mut m = module_with(cell(Operand::ConstPtrNull, tail));
        m.funcs.push(decl(FIELD_LEGS[1]));
        let i64_info = ValueInfo {
            ty: Type::I64,
            name: None,
        };
        m.funcs[5].values.resize(4, i64_info);
        behind_test(m, (legs::FLAG_OBJ_EXOTIC_FIELD as u32) << 16)
    }

    #[test]
    fn field_read_leg_on_the_cell_goes() {
        let mut m = with_read_leg(Operand::ConstPtrNull);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.calls_removed), (1, 4));
        let insts = &m.funcs[5].blocks[1].insts;
        assert!(!insts.iter().any(|i| matches!(i.kind, InstKind::Call(..))));
    }

    #[test]
    fn field_read_leg_naming_the_cell_stays_on_heap() {
        let mut m = with_read_leg(B);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.rejected), (0, 1));
    }

    #[test]
    fn pointer_handed_to_other_call_stays_on_heap() {
        let tail = vec![void(InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(4)),
            vec![B],
        ))];
        let mut m = module_with(cell(Operand::ConstPtrNull, tail));
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.rejected), (0, 1));
    }

    fn function_of(blocks: Vec<Block>, n_values: usize) -> Module {
        let mut m = module_with(vec![]);
        m.funcs[5].blocks = blocks;
        m.funcs[5].values = vec![
            ValueInfo {
                ty: Type::Ptr,
                name: None
            };
            n_values
        ];
        m
    }

    #[test]
    fn a_cell_carried_through_a_slot_promotes() {
        // the inliner's return slot: the cell goes in, an alias comes
        // out and is dropped, the slot ends null
        let slot = Operand::Value(ValueId(3));
        let alias = Operand::Value(ValueId(4));
        let body = vec![
            val(
                0,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                    vec![Operand::ConstI64(56)],
                ),
            ),
            void(InstKind::Store(Operand::ConstI32(1), B, 0)),
            val(3, InstKind::Alloca(Type::Ptr)),
            void(InstKind::Store(Operand::ConstPtrNull, slot, 0)),
            void(InstKind::Store(B, slot, 0)),
            val(4, InstKind::Load(Type::Ptr, slot, 0)),
            void(InstKind::Store(Operand::ConstI64(2), alias, 48)),
            val(1, InstKind::Load(Type::I64, alias, 48)),
            val(2, InstKind::ICmp(IPred::Eq, alias, Operand::ConstPtrNull)),
            void(InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(1)),
                vec![alias, Operand::ConstI64(56)],
            )),
            void(InstKind::Store(Operand::ConstPtrNull, slot, 0)),
        ];
        let block = Block {
            id: BlockId(0),
            insts: body,
            term: Terminator::Ret(Some(Operand::Value(ValueId(1)))),
        };
        let mut m = function_of(vec![block], 5);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.slots_followed), (1, 1));
        assert_eq!((stats.calls_removed, stats.cmps_folded), (1, 0));
    }

    /// Two cells through one return slot (a callee with two `return`
    /// sites): `size_b` is the second cell's size, the release frees 56.
    fn two_cells_one_slot(size_b: i64) -> Module {
        let slot = Operand::Value(ValueId(3));
        let alias = Operand::Value(ValueId(4));
        let body = vec![
            val(
                0,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                    vec![Operand::ConstI64(56)],
                ),
            ),
            val(
                5,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                    vec![Operand::ConstI64(size_b)],
                ),
            ),
            val(3, InstKind::Alloca(Type::Ptr)),
            void(InstKind::Store(Operand::ConstPtrNull, slot, 0)),
            void(InstKind::Store(B, slot, 0)),
            void(InstKind::Store(Operand::Value(ValueId(5)), slot, 0)),
            val(4, InstKind::Load(Type::Ptr, slot, 0)),
            val(1, InstKind::Load(Type::I64, alias, 48)),
            void(InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(1)),
                vec![alias, Operand::ConstI64(56)],
            )),
            void(InstKind::Store(Operand::ConstPtrNull, slot, 0)),
        ];
        let block = Block {
            id: BlockId(0),
            insts: body,
            term: Terminator::Ret(Some(Operand::Value(ValueId(1)))),
        };
        function_of(vec![block], 6)
    }

    #[test]
    fn cells_sharing_a_slot_promote_together() {
        let mut m = two_cells_one_slot(56);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.rejected), (2, 0));
        assert_eq!(stats.calls_removed, 1);
    }

    #[test]
    fn a_group_with_a_mismatched_size_stays_on_the_heap() {
        let mut m = two_cells_one_slot(64);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.rejected), (0, 1));
    }

    #[test]
    fn a_previous_iterations_alias_keeps_the_heap_cell() {
        // `let last = null; for (…) { use(last); last = new C() }`
        let slot = Operand::Value(ValueId(3));
        let blocks = vec![
            Block {
                id: BlockId(0),
                insts: vec![
                    val(3, InstKind::Alloca(Type::Ptr)),
                    void(InstKind::Store(Operand::ConstPtrNull, slot, 0)),
                ],
                term: Terminator::Br(BlockId(1)),
            },
            Block {
                id: BlockId(1),
                insts: vec![
                    val(4, InstKind::Load(Type::Ptr, slot, 0)),
                    val(
                        0,
                        InstKind::Call(
                            torajs_core::ssa::CallTarget::post_settle(FuncId(0)),
                            vec![Operand::ConstI64(56)],
                        ),
                    ),
                    void(InstKind::Store(B, slot, 0)),
                ],
                term: Terminator::CondBr {
                    cond: Operand::ConstBool(true),
                    then_blk: BlockId(1),
                    else_blk: BlockId(2),
                },
            },
            Block {
                id: BlockId(2),
                insts: vec![],
                term: Terminator::Ret(None),
            },
        ];
        let mut m = function_of(blocks, 5);
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.rejected), (0, 1));
    }

    #[test]
    fn live_props_bag_keeps_its_release() {
        // a non-null bag at +24 means the props seam has work to do
        let mut m = module_with(cell(Operand::Value(ValueId(2)), vec![]));
        let stats = promote_module(&mut m);
        assert_eq!((stats.promoted, stats.rejected), (0, 1));
    }
}
