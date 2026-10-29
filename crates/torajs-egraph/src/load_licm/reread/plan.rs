//! Which loops `reread` takes for an array, and which header words it
//! keeps in cells there (see the parent module doc).

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{
    BinOp, BlockId, Function, HEADER_FLAGS_COLLECTOR, InstKind, Operand, Terminator, Type, ValueId,
    visit_value_operands,
};

use super::super::{ARR_CAP_HEAD_OFF, ARR_DATA_PTR_OFF, ARR_LEN_OFF};
use crate::interval::elem::ArrayClasses;

use super::callees::{BORROW, Callees, HEADER_READ_ONLY, HEADER_WRITE, INERT};
use super::owned::Owned;

pub(super) const ARR_WORD_OFF: u64 = 0;

/// What one cell holds: the header word at `off` read as `ty`, or for
/// the flags word, that word under one flag `mask`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Word {
    pub(super) off: u64,
    pub(super) ty: Type,
    pub(super) mask: Option<i64>,
}

pub(super) fn names_array(op: &Operand, a: ValueId, classes: &ArrayClasses) -> bool {
    match op {
        Operand::Value(v) => classes.class.get(v) == Some(&a) || classes.base.get(v) == Some(&a),
        _ => false,
    }
}

/// Which arrays a loop is planned for: one the header discipline
/// tracks (only the typed store's kernels write its header), or one
/// the function owns but script code may reach (`owned`), whose
/// `apart` holds the frame slots and globals.
#[derive(Clone, Copy)]
pub(super) enum Mode<'m> {
    Tracked,
    Owned {
        o: &'m Owned,
        apart: &'m HashSet<ValueId>,
    },
}

/// What one loop instruction does to A's header words.
enum Effect {
    /// A call after which the words are read again.
    Kernel,
    /// Something the loop cannot be taken with.
    Refuse,
    /// A store through A into the word at this offset.
    Stores(u64),
    Other,
}

fn effect(
    kind: &InstKind,
    a: ValueId,
    classes: &ArrayClasses,
    callees: &Callees,
    mode: Mode,
) -> Effect {
    let through_a =
        |p: &Operand| matches!(p, Operand::Value(p) if classes.class.get(p) == Some(&a));
    match (mode, kind) {
        (Mode::Tracked, InstKind::Call(f, args))
            if args.iter().any(|x| names_array(x, a, classes)) =>
        {
            let k = callees.of(f.0);
            if k & HEADER_WRITE != 0 {
                Effect::Kernel
            } else if k & HEADER_READ_ONLY != 0 {
                Effect::Other
            } else {
                Effect::Refuse
            }
        }
        (Mode::Tracked, InstKind::CallIndirect(_, c, args))
            if names_array(c, a, classes) || args.iter().any(|x| names_array(x, a, classes)) =>
        {
            Effect::Refuse
        }
        (Mode::Tracked, InstKind::RcDecAny(v)) if names_array(v, a, classes) => Effect::Refuse,
        (Mode::Owned { o, .. }, InstKind::Call(f, args)) => {
            let k = callees.of(f.0);
            if k & BORROW == 0 && args.iter().any(|x| o.names(x)) {
                Effect::Refuse
            } else if k & INERT != 0 {
                Effect::Other
            } else {
                Effect::Kernel
            }
        }
        (Mode::Owned { .. }, InstKind::CallIndirect(..)) => Effect::Kernel,
        (Mode::Owned { o, .. }, InstKind::RcDecAny(v)) if o.names(v) => Effect::Refuse,
        (Mode::Owned { .. }, InstKind::Suspend(..) | InstKind::Vec(_)) => Effect::Refuse,
        // a narrower store (the flags half-word) dirties the whole
        // word it lands in
        (_, InstKind::Store(_, p, off)) if through_a(p) => Effect::Stores(off & !7),
        (_, InstKind::StoreDyn(_, p, _) | InstKind::StoreDynScaled8(_, p, _)) if through_a(p) => {
            Effect::Refuse
        }
        (
            Mode::Owned { apart, .. },
            InstKind::Store(_, p, _)
            | InstKind::StoreDyn(_, p, _)
            | InstKind::StoreDynScaled8(_, p, _),
        ) if !matches!(p, Operand::Value(v) if apart.contains(v)) => Effect::Refuse,
        _ => Effect::Other,
    }
}

/// The header word `kind` loads from A, as (offset, type).
pub(super) fn word_load(
    kind: &InstKind,
    a: ValueId,
    classes: &ArrayClasses,
) -> Option<(u64, Type)> {
    match kind {
        InstKind::Load(ty, Operand::Value(p), off)
            if classes.class.get(p) == Some(&a)
                && matches!(
                    *off,
                    ARR_WORD_OFF | ARR_LEN_OFF | ARR_CAP_HEAD_OFF | ARR_DATA_PTR_OFF
                ) =>
        {
            Some((*off, *ty))
        }
        _ => None,
    }
}

/// What A gets in one loop: its cells, and the (block, index) of each
/// call after which the words are read again, in the order of the
/// loop's blocks.
pub(super) struct Plan {
    pub(super) cells: Vec<Word>,
    pub(super) kernels: Vec<(BlockId, usize)>,
}

/// A's plan in the loop made of `blocks` (ascending), or `None` when
/// the loop is not this pass's (see the module doc).
pub(super) fn plan(
    func: &Function,
    blocks: &[BlockId],
    a: ValueId,
    classes: &ArrayClasses,
    callees: &Callees,
    masks: &HashMap<ValueId, Vec<(BlockId, i64)>>,
    mode: Mode,
) -> Option<Plan> {
    let mut kernels = Vec::new();
    let mut stored: HashSet<u64> = HashSet::default();
    let mut cells: Vec<Word> = Vec::new();
    let mut unmasked_word = false;
    for &b in blocks {
        for (i, inst) in func.blocks[b.0 as usize].insts.iter().enumerate() {
            match effect(&inst.kind, a, classes, callees, mode) {
                Effect::Kernel => kernels.push((b, i)),
                Effect::Refuse => return None,
                Effect::Stores(off) => {
                    stored.insert(off);
                }
                Effect::Other => {
                    let Some((off, ty)) = word_load(&inst.kind, a, classes) else {
                        continue;
                    };
                    let mut add = |w: Word| {
                        if !cells.contains(&w) {
                            cells.push(w);
                        }
                    };
                    if off != ARR_WORD_OFF {
                        add(Word {
                            off,
                            ty,
                            mask: None,
                        });
                        continue;
                    }
                    // the flags word, only as masked flag tests in the loop
                    match inst.result.and_then(|r| masks.get(&r)) {
                        Some(uses)
                            if ty == Type::I64
                                && uses.iter().all(|(u, _)| {
                                    blocks.binary_search_by_key(&u.0, |b| b.0).is_ok()
                                }) =>
                        {
                            for &(_, k) in uses {
                                add(Word {
                                    off,
                                    ty,
                                    mask: Some(k),
                                });
                            }
                        }
                        _ => unmasked_word = true,
                    }
                }
            }
        }
    }
    cells.retain(|w| !stored.contains(&w.off) && !(w.off == ARR_WORD_OFF && unmasked_word));
    // a tracked array's loop with no kernel is load_licm's
    let owned = matches!(mode, Mode::Owned { .. });
    ((!kernels.is_empty() || owned) && !cells.is_empty()).then_some(Plan { cells, kernels })
}

/// Values every use of which masks them to flag bits the cycle
/// collector never flips (`and v, K << 48`), with each use's block and
/// mask.
pub(super) fn flag_masks(func: &Function) -> HashMap<ValueId, Vec<(BlockId, i64)>> {
    let flags_only =
        |k: u64| k & 0xffff_ffff_ffff == 0 && (k >> 48) & u64::from(HEADER_FLAGS_COLLECTOR) == 0;
    let mut ok: HashMap<ValueId, Vec<(BlockId, i64)>> = HashMap::default();
    let mut bad = vec![false; func.values.len()];
    for (bi, block) in func.blocks.iter().enumerate() {
        for inst in &block.insts {
            match &inst.kind {
                InstKind::BinOp(BinOp::And, Operand::Value(v), Operand::ConstI64(k))
                    if flags_only(*k as u64) =>
                {
                    ok.entry(*v).or_default().push((BlockId(bi as u32), *k));
                }
                k => visit_value_operands(k, |v| bad[v.0 as usize] = true),
            }
        }
        match &block.term {
            Terminator::CondBr {
                cond: Operand::Value(v),
                ..
            }
            | Terminator::Ret(Some(Operand::Value(v))) => bad[v.0 as usize] = true,
            _ => {}
        }
    }
    ok.retain(|v, _| !bad[v.0 as usize]);
    ok
}
