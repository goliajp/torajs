//! What the header passes (`load_licm`, `len_promote`) admit on top of
//! the element analysis' escape discipline.
//!
//! An array literal the escape verifier keeps in the frame is born as
//! an `alloca_bytes` cell, not through `__torajs_arr_alloc`: lowering
//! writes its header word, props slot and data pointer itself, the
//! data pointer aiming at the cell's own inline slots (`cell + 40`).
//! Those birth stores, and that address, are the only uses this module
//! adds for such a cell; everything else it meets goes through the
//! same discipline as a heap array.
//!
//! The typed element store's cold arms hand the array to three
//! kernels. None of them keeps the pointer or frees the cell, but each
//! may rewrite the header: the grow writes length, capacity, head and
//! data pointer, the refusal and the revive may grow the props bag and
//! the index flags. They are admitted only here, where a header word
//! read after one of them is read again (`load_licm::reread`); the
//! element analysis still drops an array that reaches them, as it
//! cannot bound the value the grow writes.
//!
//! An `any[]` read whose key is not an array index goes to
//! `__torajs_any_index_get_keyed`. It is admitted the same way, with
//! one difference: the read walks the prototype chain, and an accessor
//! found there runs with the array as its receiver (§10.1.8.1
//! OrdinaryGet), free to keep it. After that the array's address is no
//! longer private to the function, so any call may write its header
//! ([`ArrayClasses::leaked`]). The `any[]` indexed write
//! `__torajs_arr_set_any_grow` grows the array and may run a setter
//! (§10.1.9.2 OrdinarySetWithOwnDescriptor) the same way, and an array
//! born with slot holes is leaked from its birth: the read of a hole
//! goes up the chain too.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::dominator::DominatorTree;
use torajs_core::ssa::loop_analysis::NaturalLoop;
use torajs_core::ssa::{BinOp, Function, InstKind, Module, Operand, Type, ValueId};

use super::elem::{ArrayClasses, array_classes, name_of, val};
use super::elem_defs::Defs;
use super::elem_kernels::{ARR_DATA_PTR_OFF, ARR_HEADER_WORD_OFF, HOLEY_ALLOC_CALLS};

/// The header's size; a frame cell's inline slots start here.
pub(crate) const ARR_CELL_SIZE: u64 = 40;
/// The props-bag slot.
pub(crate) const ARR_PROPS_OFF: u64 = 24;

/// The typed element store's cold-arm kernels, the `any[]` keyed read
/// and the `any[]` indexed write (see the module doc).
pub(crate) const HEADER_WRITE_CALLS: &[&str] = &[
    "__torajs_arr_typed_set_grow",
    "__torajs_arr_index_check_store",
    "__torajs_arr_index_revive_idx",
    "__torajs_any_index_get_keyed",
    "__torajs_arr_set_any_grow",
];

/// The header kernels that may hand the array to user code.
const LEAKING_CALLS: &[&str] = &["__torajs_any_index_get_keyed", "__torajs_arr_set_any_grow"];

/// Runtime calls that run no user code, so cannot write the header of
/// even a leaked array: the any lanes' NaN-box encode and decodes, the
/// release of a short string an unbox materialized, the `any[]` read's
/// hole test (it reads the flags and three runtime words), and the uncaught
/// exit, which does not return. The uncaught end runs the queued jobs
/// first, but it does not return either, so no read in its caller
/// comes after them.
pub(crate) const NO_USER_CODE_CALLS: &[&str] = &[
    "__torajs_anyv_box_from_pair",
    "__torajs_anyv_unbox_tag",
    "__torajs_anyv_unbox_value",
    "__torajs_anyv_unbox_settle",
    "__torajs_arr_hole_is_undefined",
    "__torajs_uncaught_end",
    "__torajs_uncaught_exit",
];

/// [`array_classes`] of each function, computed the first time a header
/// pass asks and kept for the passes after it. That is sound only while
/// no pass between two queries makes a new name for an array (a copy,
/// an identity call, a data-pointer load or advance of a tracked value)
/// or a use of one the analysis would not admit. What the header passes
/// do to a function leaves every input of the analysis as it was:
///
/// - `load_licm` only moves loads and flag tests to a preheader; the
///   analysis reads definitions and uses, never positions.
/// - `len_promote` turns a length load into a copy of its cell and a
///   length store into a definition of the cell, and adds length loads
///   and stores through the root. The cell's first definition is a
///   copy of a length load's result, and a length word names no array,
///   so the cell joins no class and a copy of it names nothing. A value
///   the cell is handed that names an array was a length store's value
///   before and is a copy's source now; the analysis takes that array
///   out of `live` for either use, a store of a pointer through itself
///   included. Stores at the length offset through a name are
///   admitted, and the split exit blocks hold only those.
/// - `load_licm::reread` runs last.
///
/// So the classes the first pass computed are the ones each later pass
/// would compute again.
///
/// The dominator tree and natural loops of a function ride along the
/// same way: `load_licm` leaves the ones it computed for `reread`, as it
/// moves instructions between existing blocks and never changes an
/// edge.
pub(crate) struct HeaderClasses {
    classes: Vec<Option<Option<ArrayClasses>>>,
    shapes: Vec<Option<LoopShape>>,
}

/// A function's dominator tree and natural loops.
pub(crate) type LoopShape = (DominatorTree, Vec<NaturalLoop>);

impl HeaderClasses {
    pub(crate) fn new(module: &Module) -> Self {
        Self {
            classes: module.funcs.iter().map(|_| None).collect(),
            shapes: module.funcs.iter().map(|_| None).collect(),
        }
    }

    /// Leave the shape of the function at `index` for the next pass.
    pub(crate) fn keep_shape(&mut self, index: usize, shape: LoopShape) {
        self.shapes[index] = Some(shape);
    }

    /// The shape a pass before left for the function at `index`.
    pub(crate) fn take_shape(&mut self, index: usize) -> Option<LoopShape> {
        self.shapes[index].take()
    }

    /// The classes of `func`, the function at `index` of the module.
    pub(crate) fn of(
        &mut self,
        index: usize,
        func: &Function,
        names: &[String],
    ) -> Option<&ArrayClasses> {
        self.classes[index]
            .get_or_insert_with(|| array_classes(func, names))
            .as_ref()
    }
}

/// The roots some [`LEAKING_CALLS`] kernel is handed, and the roots
/// born with slot holes ([`HOLEY_ALLOC_CALLS`]).
pub(super) fn leaked_roots(
    func: &Function,
    class: &HashMap<ValueId, ValueId>,
    names: &[String],
) -> HashSet<ValueId> {
    func.blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter_map(|i| match &i.kind {
            InstKind::Call(f, args) if LEAKING_CALLS.contains(&name_of(names, *f)) => args
                .first()
                .and_then(val)
                .and_then(|a| class.get(&a).copied()),
            InstKind::Call(f, _) if HOLEY_ALLOC_CALLS.contains(&name_of(names, *f)) => {
                i.result.filter(|r| class.get(r) == Some(r))
            }
            _ => None,
        })
        .collect()
}

/// Frame-cell array literals: a single `alloca_bytes` def typed as an
/// array, large enough for the header.
pub(super) fn frame_cell_roots(func: &Function, defs: &Defs) -> HashSet<ValueId> {
    defs.iter()
        .filter(|(v, ds)| {
            matches!(ds, [InstKind::AllocaBytes(n)] if *n >= ARR_CELL_SIZE)
                && matches!(func.value_type(*v), Type::Arr(_))
        })
        .map(|(v, _)| v)
        .collect()
}

/// `cell + 40` of a frame cell: its inline data pointer, as (value,
/// cell) pairs to seed the data-pointer map with.
pub(super) fn inline_data_ptrs(defs: &Defs, stack: &HashSet<ValueId>) -> Vec<(ValueId, ValueId)> {
    // ascending value id, as the table walks
    defs.iter()
        .filter_map(|(v, ds)| match ds {
            [InstKind::BinOp(BinOp::Add, Operand::Value(c), Operand::ConstI64(k))]
                if *k as u64 == ARR_CELL_SIZE && stack.contains(c) =>
            {
                Some((v, *c))
            }
            _ => None,
        })
        .collect()
}

/// Whether `kind` is one of the uses this module adds: a frame cell's
/// birth stores and inline address, or a header kernel handed a
/// tracked array and nothing else tracked.
pub(super) fn admitted(
    result: Option<ValueId>,
    kind: &InstKind,
    class: &HashMap<ValueId, ValueId>,
    base: &HashMap<ValueId, ValueId>,
    stack: &HashSet<ValueId>,
    names: &[String],
) -> bool {
    let frame = |p: &Operand| {
        val(p)
            .and_then(|p| class.get(&p).copied())
            .filter(|r| stack.contains(r))
    };
    let tracked =
        |op: &Operand| val(op).is_some_and(|v| class.contains_key(&v) || base.contains_key(&v));
    match kind {
        InstKind::Store(v, p, off) => frame(p).is_some_and(|rep| match *off {
            ARR_HEADER_WORD_OFF | ARR_PROPS_OFF => {
                matches!(v, Operand::ConstI64(_) | Operand::ConstPtrNull)
            }
            ARR_DATA_PTR_OFF => val(v).and_then(|b| base.get(&b)) == Some(&rep),
            _ => false,
        }),
        InstKind::BinOp(BinOp::Add, p, Operand::ConstI64(k)) if *k as u64 == ARR_CELL_SIZE => {
            frame(p).is_some_and(|rep| result.and_then(|r| base.get(&r)) == Some(&rep))
        }
        InstKind::Call(f, args) => {
            args.first()
                .and_then(val)
                .is_some_and(|a| class.contains_key(&a))
                && HEADER_WRITE_CALLS.contains(&name_of(names, *f))
                && !args[1..].iter().any(tracked)
        }
        _ => false,
    }
}
