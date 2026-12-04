//! Element points — the interval lattice's key extended from "an SSA
//! value" to "the elements of an allocation site".
//!
//! A `number[]` whose elements are stored in i64 slots reads back
//! through `LoadDyn`, whose transfer function has nothing to say: the
//! load is opaque, so the value comes out `full_i64`, so the `sitofp`
//! that feeds an accumulator is never exact, so the accumulator never
//! demotes. The elements have a range — every value written into them
//! has one — and the load is the one place it cannot be seen.
//!
//! This module finds the arrays whose element range can be stated, and
//! the loads that read them. It is a textbook allocation-site heap
//! abstraction (Cousot); `interval/mod.rs` then runs the element point
//! through the same Kleene ascent as any other multi-def cell, because
//! that is exactly what it is — a cell whose defs are stores rather
//! than instructions.
//!
//! # The direction that matters
//!
//! `torajs-arr` exports on the order of 135 entry points. Asking of
//! each "does it write elements?" is a shape where missing one is
//! silent-wrong: the fact would be narrower than the values that
//! actually land in the slots, the accumulator would demote on a
//! promise nothing keeps, and the program would quietly compute the
//! wrong number.
//!
//! So the question is asked the other way. An allocation is tracked
//! only when EVERY use of it — and of the data pointer loaded out of
//! it — is one of the handful of shapes listed below. A runtime
//! function nobody taught this module about therefore makes the
//! analysis give up on that array rather than assume it harmless, and
//! a new one added tomorrow does the same without anyone remembering
//! to come here. This mirrors `rc_peephole::collect_unescaped_slots`
//! for stack slots; the difference is that an array must survive
//! passing through `arr_reserve`, so the opening has to be by name
//! rather than "no call at all".
//!
//! # What the length may do
//!
//! The fact claims to cover every in-bounds slot, so a length that
//! advances past slots nobody wrote would break it. `__torajs_arr_alloc`
//! sets `len = 0` whatever capacity it is handed and `__torajs_arr_reserve`
//! does not touch it, so length only moves through a `Store` at
//! `ARR_LEN_OFF`. Every lowering that emits one
//! (`grep -rn 'InstKind::Store(.*ARR_LEN_OFF' crates/torajs-core/src`:
//! array literal, `Array.of`, `Object.keys` / `.values` / `.entries`,
//! the substr→str materializer, and the pre-reserved push loop's
//! writeback) stores a count of slots it has just filled. Any other
//! route to the length goes through a runtime call, and an
//! unrecognized call takes the array out of the analysis.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{
    ANY_SLOT_TAG_HEAP, BinOp, FuncId, Function, InstKind, Operand, Terminator, ValueId,
    visit_value_operands,
};

use super::elem_alias::classify_values;
use super::elem_defs::Defs;
use super::elem_header;
use super::elem_kernels::*;

/// The element points of one function.
pub(super) struct ElemPoints {
    /// Class representative → the operands written into its elements,
    /// in a deterministic order (the fixpoint joins them every round,
    /// and a `HashMap` iteration would leak its order into the
    /// artifact).
    pub(super) writes: Vec<(ValueId, Vec<Operand>)>,
    /// Element-load result → its class representative.
    pub(super) reads: HashMap<ValueId, ValueId>,
}

pub(super) fn name_of(names: &[String], f: FuncId) -> &str {
    names.get(f.0 as usize).map(String::as_str).unwrap_or("")
}

pub(super) fn val(op: &Operand) -> Option<ValueId> {
    match op {
        Operand::Value(v) => Some(*v),
        _ => None,
    }
}

/// Track every allocation in `func` whose every use is admitted.
/// `callee_names` is index-aligned with `Module::funcs`; an empty
/// slice means no call can be recognized, so nothing is tracked.
pub(super) fn collect(func: &Function, callee_names: &[String]) -> ElemPoints {
    let Some(mut a) = analyze(func, callee_names, false) else {
        return ElemPoints {
            writes: Vec::new(),
            reads: HashMap::default(),
        };
    };
    let live = &a.classes.live;
    let ordered: Vec<(ValueId, Vec<Operand>)> = a
        .roots
        .iter()
        .filter(|r| live.contains(r))
        .filter_map(|r| a.writes.remove(r).map(|w| (*r, w)))
        .collect();
    a.reads.retain(|_, r| live.contains(r));
    ElemPoints {
        writes: ordered,
        reads: a.reads,
    }
}

/// Which values name each tracked array (`class`: the array itself,
/// `base`: its data pointer, both keyed to the allocation root) and
/// which roots stay fully tracked once every use has been admitted
/// (`live`). A live root's address never leaves the function's SSA:
/// nothing but the admitted instructions can read or write it.
pub(crate) struct ArrayClasses {
    pub(crate) class: HashMap<ValueId, ValueId>,
    pub(crate) base: HashMap<ValueId, ValueId>,
    pub(crate) live: HashSet<ValueId>,
    /// Roots a header kernel may have handed to user code (header
    /// passes only, `elem_header`). Every use is still admitted, but
    /// once user code has the array, a call naming no name of it may
    /// write its header: the passes read the words again after every
    /// call (`load_licm::reread`) or leave the array alone.
    pub(crate) leaked: HashSet<ValueId>,
    /// The keys of `class` and `base`, by value id.
    pub(crate) named: Vec<bool>,
}

/// The escape discipline of [`collect`] on its own, for the header
/// passes (`load_licm`, `len_promote`), which also track frame-cell
/// array literals and admit the typed store's header kernels
/// (`elem_header`).
pub(crate) fn array_classes(func: &Function, callee_names: &[String]) -> Option<ArrayClasses> {
    analyze(func, callee_names, true).map(|a| a.classes)
}

pub(super) struct Analysis {
    roots: Vec<ValueId>,
    pub(super) classes: ArrayClasses,
    writes: HashMap<ValueId, Vec<Operand>>,
    reads: HashMap<ValueId, ValueId>,
}

/// `header`: track for the header passes only — see [`array_classes`].
pub(super) fn analyze(func: &Function, callee_names: &[String], header: bool) -> Option<Analysis> {
    if callee_names.is_empty() {
        return None;
    }
    // a root is an allocation's result or, for the header passes, a
    // frame cell: a function with neither has none
    let some_root = func
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .any(|i| match &i.kind {
            InstKind::Call(f, _) => allocates(name_of(callee_names, (*f).fid()), header),
            InstKind::AllocaBytes(n) => header && *n >= elem_header::ARR_CELL_SIZE,
            _ => false,
        });
    if !some_root {
        return None;
    }

    let defs = Defs::of(func);

    // Roots: a single definition, and it is an allocation.
    let mut roots: Vec<ValueId> = defs
        .iter()
        .filter(|(_, ds)| match ds {
            [InstKind::Call(f, _)] => allocates(name_of(callee_names, (*f).fid()), header),
            _ => false,
        })
        .map(|(v, _)| v)
        .collect();
    let stack = if header {
        elem_header::frame_cell_roots(func, &defs)
    } else {
        HashSet::default()
    };
    roots.extend(stack.iter().copied());
    if roots.is_empty() {
        return None;
    }
    roots.sort_by_key(|v| v.0);

    let seeds = elem_header::inline_data_ptrs(&defs, &stack);
    let (class, base) = classify_values(&defs, &roots, callee_names, &seeds);
    let mut scan = Scan {
        class: &class,
        base: &base,
        names: callee_names,
        record: !header,
        live: roots.iter().copied().collect(),
        tracked: dense_set(class.keys().chain(base.keys())),
        writes: HashMap::default(),
        reads: HashMap::default(),
        consumed: Vec::new(),
        kill: Vec::new(),
    };

    for block in &func.blocks {
        for inst in &block.insts {
            // an instruction naming no tracked value neither admits nor
            // kills
            if !scan.names_tracked(&inst.kind) {
                continue;
            }
            if header
                && elem_header::admitted(
                    inst.result,
                    &inst.kind,
                    &class,
                    &base,
                    &stack,
                    callee_names,
                )
            {
                continue;
            }
            scan.inst(inst.result, &inst.kind);
        }
        // A value that leaves the function is out of reach.
        let escaping = match &block.term {
            Terminator::Ret(Some(op)) => val(op),
            Terminator::CondBr { cond, .. } => val(cond),
            _ => None,
        };
        if let Some(v) = escaping {
            for m in [class.get(&v), base.get(&v)].into_iter().flatten() {
                scan.live.remove(m);
            }
        }
    }
    let Scan {
        live,
        writes,
        reads,
        tracked: named,
        ..
    } = scan;
    let leaked = if header {
        elem_header::leaked_roots(func, &class, callee_names)
    } else {
        HashSet::default()
    };
    Some(Analysis {
        roots,
        classes: ArrayClasses {
            class,
            base,
            live,
            leaked,
            named,
        },
        writes,
        reads,
    })
}

/// The escape scan of one body: which roots stay live, and for the
/// interval analyses (`record`) the element writes and reads. The
/// header passes read the classes alone.
struct Scan<'a> {
    class: &'a HashMap<ValueId, ValueId>,
    base: &'a HashMap<ValueId, ValueId>,
    names: &'a [String],
    record: bool,
    live: HashSet<ValueId>,
    /// the keys of `class` and `base`, by value id
    tracked: Vec<bool>,
    writes: HashMap<ValueId, Vec<Operand>>,
    reads: HashMap<ValueId, ValueId>,
    /// per-instruction scratch, kept to reuse its allocation
    consumed: Vec<ValueId>,
    kill: Vec<ValueId>,
}

impl Scan<'_> {
    fn names_tracked(&self, kind: &InstKind) -> bool {
        let mut named = false;
        visit_value_operands(kind, |v| {
            named |= self.tracked.get(v.0 as usize) == Some(&true);
        });
        named
    }

    /// Admit or kill what `kind`, which names a tracked value, does.
    fn inst(&mut self, result: Option<ValueId>, kind: &InstKind) {
        let (class, base, names) = (self.class, self.base, self.names);
        // Operands this instruction is allowed to name; everything else it
        // mentions is an escape.
        let mut consumed = std::mem::take(&mut self.consumed);
        let mut kill = std::mem::take(&mut self.kill);
        consumed.clear();
        kill.clear();
        let lands_in = |rep: ValueId, m: &HashMap<ValueId, ValueId>| {
            result.and_then(|r| m.get(&r).copied()) == Some(rep)
        };

        match kind {
            InstKind::Call(f, args) => {
                let n = name_of(names, (*f).fid());
                if let Some(recv) = args.first().and_then(val)
                    && let Some(&rep) = class.get(&recv)
                {
                    consumed.push(recv);
                    if IDENTITY_CALLS.contains(&n) {
                        if !lands_in(rep, class) {
                            kill.push(rep);
                        }
                    } else if IDENTITY_PUSH_CALLS.contains(&n)
                        || IDENTITY_PUSH_PAIR_CALLS.contains(&n)
                    {
                        if !lands_in(rep, class) {
                            kill.push(rep);
                        } else if IDENTITY_PUSH_CALLS.contains(&n) {
                            self.write(rep, args.get(1));
                        } else {
                            self.write(rep, None);
                        }
                    } else if VOID_PUSH_CALLS.contains(&n) {
                        self.write(rep, args.get(1));
                    } else if HOLE_WRITE_CALLS.contains(&n) {
                        self.write(rep, None);
                    } else if !VOID_INERT_CALLS.contains(&n) {
                        kill.push(rep);
                    }
                }
            }
            InstKind::Load(_, ptr, off) => {
                if let Some(p) = val(ptr) {
                    if let Some(&rep) = class.get(&p) {
                        consumed.push(p);
                        match *off {
                            ARR_HEADER_WORD_OFF | ARR_HEADER_FLAGS_OFF | ARR_LEN_OFF
                            | ARR_CAP_HEAD_OFF => {}
                            ARR_DATA_PTR_OFF if lands_in(rep, base) => {}
                            _ => kill.push(rep),
                        }
                    } else if let Some(&rep) = base.get(&p) {
                        consumed.push(p);
                        if let Some(r) = result.filter(|_| self.record) {
                            self.reads.insert(r, rep);
                        }
                    }
                }
            }
            InstKind::Store(value, ptr, off) if val(value) != val(ptr) => {
                if let Some(p) = val(ptr) {
                    if let Some(&rep) = class.get(&p) {
                        consumed.push(p);
                        if !matches!(*off, ARR_LEN_OFF | ARR_CAP_HEAD_OFF) {
                            kill.push(rep);
                        }
                    } else if let Some(&rep) = base.get(&p) {
                        consumed.push(p);
                        self.write(rep, Some(value));
                    }
                }
            }
            InstKind::LoadDyn(_, b, _) | InstKind::LoadDynScaled8(_, b, _) => {
                if let Some(p) = val(b)
                    && let Some(&rep) = base.get(&p)
                {
                    consumed.push(p);
                    if let Some(r) = result.filter(|_| self.record) {
                        self.reads.insert(r, rep);
                    }
                }
            }
            InstKind::StoreDyn(value, b, _) | InstKind::StoreDynScaled8(value, b, _) => {
                if let Some(p) = val(b)
                    && let Some(&rep) = base.get(&p)
                {
                    consumed.push(p);
                    self.write(rep, Some(value));
                }
            }
            // Comparing the pointer reads neither an element nor the
            // pointer's target, and yields a bool.
            InstKind::ICmp(_, a, b) => {
                consumed.extend(val(a));
                consumed.extend(val(b));
            }
            InstKind::Copy(_, op)
            | InstKind::Identity(op)
            | InstKind::BoxAny(ANY_SLOT_TAG_HEAP, op)
            | InstKind::BinOp(BinOp::Add, op, _) => {
                if let Some(s) = val(op) {
                    if let Some(&rep) = class.get(&s) {
                        consumed.push(s);
                        if !lands_in(rep, class) {
                            kill.push(rep);
                        }
                    } else if let Some(&rep) = base.get(&s) {
                        consumed.push(s);
                        if !lands_in(rep, base) {
                            kill.push(rep);
                        }
                    }
                }
            }
            _ => {}
        }

        visit_value_operands(kind, |v| {
            if !consumed.contains(&v) {
                kill.extend(class.get(&v).copied());
                kill.extend(base.get(&v).copied());
            }
        });
        for rep in &kill {
            self.live.remove(rep);
        }
        self.consumed = consumed;
        self.kill = kill;
    }

    fn write(&mut self, rep: ValueId, op: Option<&Operand>) {
        if self.record {
            record_write(&mut self.writes, rep, op);
        }
    }
}

/// The values of `vs` as a table by value id.
fn dense_set<'v>(vs: impl Iterator<Item = &'v ValueId> + Clone) -> Vec<bool> {
    let n = vs.clone().map(|v| v.0 as usize + 1).max().unwrap_or(0);
    let mut set = vec![false; n];
    for v in vs {
        set[v.0 as usize] = true;
    }
    set
}

fn record_write(writes: &mut HashMap<ValueId, Vec<Operand>>, rep: ValueId, op: Option<&Operand>) {
    match op {
        Some(o) => writes.entry(rep).or_default().push(*o),
        // A write whose value is not spelled out is a value nothing
        // can bound.
        None => {
            writes.entry(rep).or_default().push(Operand::ConstPtrNull);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{NumFact, analyze_function_with};
    use super::*;
    use torajs_core::ssa::{Block, BlockId, Inst, Type, ValueInfo};

    const ALLOC: u32 = 0;
    const RESERVE: u32 = 1;
    const PUSH: u32 = 2;
    const OTHER: u32 = 3;
    const TAIL_GUARD: u32 = 4;

    fn names() -> Vec<String> {
        vec![
            "__torajs_arr_alloc".into(),
            "__torajs_arr_reserve".into(),
            "__torajs_arr_push".into(),
            "user_fn".into(),
            "__torajs_arr_delete_tail_guard".into(),
        ]
    }

    fn inst(result: u32, kind: InstKind) -> Inst {
        Inst {
            result: Some(ValueId(result)),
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

    fn v(id: u32) -> Operand {
        Operand::Value(ValueId(id))
    }

    /// One straight-line block: alloc, take the data pointer, store
    /// `first` and `second` into elements, read one back at %5. Extra
    /// instructions are appended before the read.
    fn arr_fn(first: i64, second: i64, extra: Vec<Inst>) -> Function {
        let mut insts = vec![
            inst(
                0,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(ALLOC)),
                    vec![Operand::ConstI64(0)],
                ),
            ),
            inst(1, InstKind::Load(Type::Ptr, v(0), ARR_DATA_PTR_OFF)),
            void(InstKind::StoreDyn(
                Operand::ConstI64(first),
                v(1),
                Operand::ConstI64(0),
            )),
            void(InstKind::StoreDyn(
                Operand::ConstI64(second),
                v(1),
                Operand::ConstI64(8),
            )),
        ];
        insts.extend(extra);
        insts.push(inst(
            5,
            InstKind::LoadDyn(Type::I64, v(1), Operand::ConstI64(0)),
        ));
        Function {
            name: "f".into(),
            params: vec![],
            ret: Type::Void,
            blocks: vec![Block {
                id: BlockId(0),
                insts,
                term: Terminator::Ret(None),
            }],
            values: (0..8)
                .map(|i| ValueInfo {
                    ty: if i == 1 { Type::Ptr } else { Type::I64 },
                    name: None,
                })
                .collect(),
            current_origin: None,
            origin: Default::default(),
        }
    }

    #[test]
    fn length_store_of_the_array_itself_escapes() {
        let stored = |value: Operand| {
            let f = arr_fn(
                5,
                200,
                vec![void(InstKind::Store(value, v(0), ARR_LEN_OFF))],
            );
            array_classes(&f, &names())
                .unwrap()
                .live
                .contains(&ValueId(0))
        };
        assert!(stored(Operand::ConstI64(3)));
        assert!(!stored(v(0)));
    }

    #[test]
    fn element_read_joins_every_write() {
        let f = arr_fn(5, 200, vec![]);
        let facts = analyze_function_with(&f, &names());
        assert_eq!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
    }

    #[test]
    fn reserve_and_push_stay_in_the_class() {
        let mut f = arr_fn(5, 200, vec![]);
        f.blocks[0].insts.insert(
            1,
            inst(
                6,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(RESERVE)),
                    vec![v(0), Operand::ConstI64(4)],
                ),
            ),
        );
        f.blocks[0].insts.insert(
            2,
            inst(
                7,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(PUSH)),
                    vec![v(6), Operand::ConstI64(300)],
                ),
            ),
        );
        // the data pointer now comes off the pushed-through alias
        f.blocks[0].insts[3] = inst(1, InstKind::Load(Type::Ptr, v(7), ARR_DATA_PTR_OFF));
        let facts = analyze_function_with(&f, &names());
        assert_eq!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 300)));
    }

    #[test]
    fn an_unknown_call_takes_the_array_out() {
        let f = arr_fn(
            5,
            200,
            vec![void(InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(OTHER)),
                vec![v(0)],
            ))],
        );
        let facts = analyze_function_with(&f, &names());
        assert_ne!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
    }

    #[test]
    fn replacing_the_data_pointer_takes_the_array_out() {
        let f = arr_fn(
            5,
            200,
            vec![void(InstKind::Store(v(1), v(0), ARR_DATA_PTR_OFF))],
        );
        let facts = analyze_function_with(&f, &names());
        assert_ne!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
    }

    #[test]
    fn a_returned_array_takes_itself_out() {
        let mut f = arr_fn(5, 200, vec![]);
        f.blocks[0].term = Terminator::Ret(Some(v(0)));
        let facts = analyze_function_with(&f, &names());
        assert_ne!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
    }

    #[test]
    fn a_length_writeback_is_admitted() {
        let f = arr_fn(
            5,
            200,
            vec![void(InstKind::Store(
                Operand::ConstI64(2),
                v(0),
                ARR_LEN_OFF,
            ))],
        );
        let facts = analyze_function_with(&f, &names());
        assert_eq!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
    }

    // The two header-read spellings of the length / extensibility
    // guards. Rotation 623: the pre-reserve lane's frozen gate read
    // the flags half-word and lost the array here — the sum loop that
    // followed fell out of float demotion and the cell read +55%,
    // which three A/B rounds had attributed to the fill loop.
    #[test]
    fn a_header_word_read_keeps_the_array() {
        let f = arr_fn(
            5,
            200,
            vec![inst(
                6,
                InstKind::Load(Type::I64, v(0), ARR_HEADER_WORD_OFF),
            )],
        );
        let facts = analyze_function_with(&f, &names());
        assert_eq!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
    }

    #[test]
    fn a_header_flags_read_keeps_the_array() {
        let f = arr_fn(
            5,
            200,
            vec![inst(
                6,
                InstKind::Load(Type::I32, v(0), ARR_HEADER_FLAGS_OFF),
            )],
        );
        let facts = analyze_function_with(&f, &names());
        assert_eq!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
    }

    #[test]
    fn a_length_lock_raiser_keeps_the_array() {
        let f = arr_fn(
            5,
            200,
            vec![inst(
                6,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(TAIL_GUARD)),
                    vec![v(0)],
                ),
            )],
        );
        let facts = analyze_function_with(&f, &names());
        assert_eq!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
    }

    #[test]
    fn a_write_through_an_advanced_data_pointer_joins() {
        let f = arr_fn(
            5,
            200,
            vec![
                inst(6, InstKind::BinOp(BinOp::Add, v(1), Operand::ConstI64(16))),
                void(InstKind::StoreDynScaled8(
                    Operand::ConstI64(300),
                    v(6),
                    Operand::ConstI64(1),
                )),
            ],
        );
        let facts = analyze_function_with(&f, &names());
        assert_eq!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 300)));
    }

    #[test]
    fn a_data_pointer_moved_back_takes_the_array_out() {
        let f = arr_fn(
            5,
            200,
            vec![
                inst(6, InstKind::BinOp(BinOp::Add, v(1), Operand::ConstI64(-8))),
                void(InstKind::StoreDyn(
                    Operand::ConstI64(300),
                    v(6),
                    Operand::ConstI64(0),
                )),
            ],
        );
        let facts = analyze_function_with(&f, &names());
        assert_ne!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
        assert_ne!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 300)));
    }

    #[test]
    fn an_advanced_array_pointer_takes_the_array_out() {
        let f = arr_fn(
            5,
            200,
            vec![
                inst(6, InstKind::BinOp(BinOp::Add, v(0), Operand::ConstI64(16))),
                void(InstKind::StoreDyn(
                    Operand::ConstI64(300),
                    v(6),
                    Operand::ConstI64(0),
                )),
            ],
        );
        let facts = analyze_function_with(&f, &names());
        assert_ne!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
        assert_ne!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 300)));
    }

    /// `arr_fn`'s calls resolved against the `any[]` kernels: %0 is an
    /// `arr_alloc_any`.
    fn any_names() -> Vec<String> {
        vec![
            "__torajs_arr_alloc_any".into(),
            "__torajs_arr_push_any".into(),
            "__torajs_arr_get_any_tag".into(),
            "user_fn".into(),
        ]
    }

    /// No fact, or one that bounds nothing.
    fn unbounded(facts: &HashMap<ValueId, NumFact>, v: u32) -> bool {
        facts
            .get(&ValueId(v))
            .is_none_or(|f| *f == NumFact::full_i64())
    }

    #[test]
    fn an_any_element_read_carries_no_number() {
        let mut f = arr_fn(5, 200, vec![]);
        let read = f.blocks[0].insts.last_mut().unwrap();
        read.kind = InstKind::LoadDyn(Type::Any, v(1), Operand::ConstI64(0));
        f.values[5].ty = Type::Any;
        assert!(
            array_classes(&f, &any_names())
                .unwrap()
                .live
                .contains(&ValueId(0))
        );
        assert_eq!(
            analyze_function_with(&f, &any_names()).get(&ValueId(5)),
            None
        );
    }

    #[test]
    fn an_any_push_writes_the_box_not_the_tag() {
        let mut f = arr_fn(5, 5, vec![]);
        f.blocks[0].insts.insert(
            1,
            inst(
                7,
                InstKind::Call(
                    torajs_core::ssa::CallTarget::post_settle(FuncId(1)),
                    vec![v(0), Operand::ConstI64(3), Operand::ConstI64(5)],
                ),
            ),
        );
        f.blocks[0].insts[2] = inst(1, InstKind::Load(Type::Ptr, v(7), ARR_DATA_PTR_OFF));
        assert!(
            array_classes(&f, &any_names())
                .unwrap()
                .live
                .contains(&ValueId(0))
        );
        assert!(unbounded(&analyze_function_with(&f, &any_names()), 5));
    }

    #[test]
    fn an_any_pair_read_keeps_the_array_but_bounds_nothing() {
        let tag = inst(
            6,
            InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(2)),
                vec![v(0), Operand::ConstI64(0)],
            ),
        );
        let f = arr_fn(5, 200, vec![tag]);
        assert!(
            array_classes(&f, &any_names())
                .unwrap()
                .live
                .contains(&ValueId(0))
        );
        assert!(unbounded(&analyze_function_with(&f, &any_names()), 5));
    }

    #[test]
    fn only_a_heap_box_names_the_array() {
        let boxed = |tag: i64| {
            let f = arr_fn(
                5,
                200,
                vec![
                    inst(6, InstKind::BoxAny(tag, v(0))),
                    inst(
                        7,
                        InstKind::Call(
                            torajs_core::ssa::CallTarget::post_settle(FuncId(2)),
                            vec![v(6), Operand::ConstI64(0)],
                        ),
                    ),
                ],
            );
            array_classes(&f, &any_names())
                .unwrap()
                .live
                .contains(&ValueId(0))
        };
        assert!(boxed(ANY_SLOT_TAG_HEAP));
        assert!(!boxed(2));
    }

    #[test]
    fn an_array_born_with_holes_or_written_by_index_is_leaked() {
        let classes = |alloc: &str, extra: Vec<Inst>| {
            let mut names = any_names();
            names[0] = alloc.into();
            names[3] = "__torajs_arr_set_any_grow".into();
            let f = arr_fn(5, 200, extra);
            let c = array_classes(&f, &names).unwrap();
            let a = ValueId(0);
            (c.live.contains(&a), c.leaked.contains(&a))
        };
        assert_eq!(classes("__torajs_arr_alloc_any", vec![]), (true, false));
        for holey in [
            "__torajs_arr_alloc_any_holes",
            "__torajs_arr_alloc_any_filled_f64",
        ] {
            assert_eq!(classes(holey, vec![]), (true, true));
        }
        let set = inst(
            6,
            InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(3)),
                vec![
                    v(0),
                    Operand::ConstI64(0),
                    Operand::ConstI64(3),
                    Operand::ConstI64(1),
                ],
            ),
        );
        assert_eq!(classes("__torajs_arr_alloc_any", vec![set]), (true, true));
    }

    #[test]
    fn a_name_whose_source_has_a_higher_id_still_joins() {
        // %6 = copy %7 is met before %7 = copy %0 in value-id order
        let f = arr_fn(
            5,
            200,
            vec![
                inst(7, InstKind::Copy(Type::Ptr, v(0))),
                inst(6, InstKind::Copy(Type::Ptr, v(7))),
            ],
        );
        let c = array_classes(&f, &names()).unwrap();
        assert_eq!(c.class.get(&ValueId(6)), Some(&ValueId(0)));
        assert!(c.live.contains(&ValueId(0)));
    }

    #[test]
    fn without_callee_names_nothing_is_tracked() {
        let f = arr_fn(5, 200, vec![]);
        let facts = analyze_function_with(&f, &[]);
        assert_ne!(facts.get(&ValueId(5)), Some(&NumFact::new(5, 200)));
    }
}
