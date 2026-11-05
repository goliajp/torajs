//! The rewrite of one planned loop for one array: the cells read in
//! the preheader and again behind each kernel, the reads turned into
//! copies of their cells (or into the cells themselves), and the flag
//! tests moved onto the folded cells.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{
    BinOp, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId, ValueInfo,
};

use super::super::call_kinds::CallKinds;
use super::plan::{self, ARR_WORD_OFF, Word, header_kernel, word_load};
use super::{LoadRereadStats, cfg};
use crate::interval::elem::ArrayClasses;
use crate::slot_forward::{resolve, rewrite_operands};

/// One promoted loop: the blocks of its body, its header and the
/// preheader the first reads go to; and where the function uses each
/// header-word read.
pub(super) struct Site<'b> {
    pub(super) blocks: &'b [BlockId],
    pub(super) header: BlockId,
    pub(super) pre: BlockId,
    pub(super) uses: &'b HashMap<ValueId, Vec<BlockId>>,
}

/// The cells of one array in one loop, each with the word it holds,
/// and the loop's flags-word loads of the array.
struct Cells<'c> {
    a: ValueId,
    classes: &'c ArrayClasses,
    cells: Vec<(Word, ValueId)>,
    flag_loads: HashSet<ValueId>,
    /// some cell holds a masked flags word: the loads in `flag_loads`
    /// then go, each of their uses being one of those masks
    flags_cached: bool,
}

impl Cells<'_> {
    /// The cell `kind` reads, with its type.
    fn of(&self, kind: &InstKind) -> Option<(Type, ValueId)> {
        let w = match kind {
            InstKind::BinOp(BinOp::And, Operand::Value(r), Operand::ConstI64(k))
                if self.flags_cached && self.flag_loads.contains(r) =>
            {
                Word {
                    off: ARR_WORD_OFF,
                    ty: Type::I64,
                    mask: Some(*k),
                }
            }
            k => {
                let (off, ty) =
                    word_load(k, self.a, self.classes).filter(|(o, _)| *o != ARR_WORD_OFF)?;
                Word {
                    off,
                    ty,
                    mask: None,
                }
            }
        };
        (self.cells.iter())
            .find(|(x, _)| *x == w)
            .map(|(x, c)| (x.ty, *c))
    }

    /// `r` is a flags-word load that goes.
    fn drops(&self, r: Option<ValueId>) -> bool {
        self.flags_cached && r.is_some_and(|r| self.flag_loads.contains(&r))
    }
}

/// Where the loop reads the cells and calls the kernels.
struct Scan {
    /// read result → (block, index)
    reads: HashMap<ValueId, (BlockId, usize)>,
    /// block → indexes of the kernel calls in it
    rereads: HashMap<BlockId, Vec<usize>>,
    /// the blocks the rewrite changes
    touched: HashSet<BlockId>,
}

fn inst(result: Option<ValueId>, kind: InstKind) -> Inst {
    Inst {
        result,
        kind,
        origin: None,
    }
}

fn fresh(func: &mut Function, ty: Type) -> ValueId {
    let v = ValueId(func.values.len() as u32);
    func.values.push(ValueInfo { ty, name: None });
    v
}

pub(super) fn promote(
    func: &mut Function,
    site: &Site,
    a: ValueId,
    words: &[Word],
    classes: &ArrayClasses,
    kinds: &CallKinds,
    stats: &mut LoadRereadStats,
) {
    let uses = site.uses;
    let cells = cells(func, site.blocks, a, words, classes);
    let scan = scan(func, site.blocks, &cells, kinds);
    // the masked flag reads, by the mask of each
    let masked: HashMap<ValueId, i64> = (scan.reads.iter())
        .filter_map(
            |(r, &(b, i))| match &func.blocks[b.0 as usize].insts[i].kind {
                InstKind::BinOp(BinOp::And, _, Operand::ConstI64(k)) => Some((*r, *k)),
                _ => None,
            },
        )
        .collect();
    let plan::FlagTests {
        consts: tests,
        narrowed,
    } = plan::flag_tests(func, &masked, uses);
    let direct = cfg::direct_reads(func, site.header, &scan.reads, &scan.rereads, uses);
    let mut head = Vec::new();
    read_into(func, &cells, &tests, &mut head);
    func.blocks[site.pre.0 as usize].insts.extend(head);
    if !tests.is_empty() {
        fold_tests(func, &masked, &narrowed, &tests, uses);
    }
    let replace = rewrite(func, site.blocks, &scan, &cells, &direct, &tests, stats);
    if !replace.is_empty() {
        replace_uses(func, &replace, uses);
    }
    stats.cells_promoted += cells.cells.len() as u32;
    stats.reads_direct += replace.len() as u32;
}

/// A fresh cell per word of `words`, and the loop's flags-word loads
/// of A.
fn cells<'c>(
    func: &mut Function,
    blocks: &[BlockId],
    a: ValueId,
    words: &[Word],
    classes: &'c ArrayClasses,
) -> Cells<'c> {
    let cells: Vec<(Word, ValueId)> = words.iter().map(|&w| (w, fresh(func, w.ty))).collect();
    let flag_loads: HashSet<ValueId> = blocks
        .iter()
        .flat_map(|b| &func.blocks[b.0 as usize].insts)
        .filter(|i| word_load(&i.kind, a, classes).is_some_and(|(off, _)| off == ARR_WORD_OFF))
        .filter_map(|i| i.result)
        .collect();
    let flags_cached = cells.iter().any(|(w, _)| w.mask.is_some());
    Cells {
        a,
        classes,
        cells,
        flag_loads,
        flags_cached,
    }
}

fn scan(func: &Function, blocks: &[BlockId], cells: &Cells, kinds: &CallKinds) -> Scan {
    let mut out = Scan {
        reads: HashMap::default(),
        rereads: HashMap::default(),
        touched: HashSet::default(),
    };
    for &b in blocks {
        for (i, x) in func.blocks[b.0 as usize].insts.iter().enumerate() {
            if cells.of(&x.kind).is_some() {
                out.reads.extend(x.result.map(|r| (r, (b, i))));
            } else if header_kernel(&x.kind, cells.a, cells.classes, kinds) {
                out.rereads.entry(b).or_default().push(i);
            } else if !cells.drops(x.result) {
                continue;
            }
            out.touched.insert(b);
        }
    }
    out
}

/// Read every cell's word from A into the cell, appending to `out`; a
/// masked flags word is loaded once for all its masks, and a mask with
/// a constant in `tests` is cached folded against it.
fn read_into(func: &mut Function, cells: &Cells, tests: &HashMap<i64, i64>, out: &mut Vec<Inst>) {
    let root = Operand::Value(cells.a);
    let mut word: Option<ValueId> = None;
    for &(w, c) in &cells.cells {
        let t = match w.mask {
            None => {
                let t = fresh(func, w.ty);
                out.push(inst(Some(t), InstKind::Load(w.ty, root, w.off)));
                t
            }
            Some(k) => {
                let t = *word.get_or_insert_with(|| {
                    let t = fresh(func, Type::I64);
                    out.push(inst(Some(t), InstKind::Load(Type::I64, root, w.off)));
                    t
                });
                let m = fresh(func, Type::I64);
                let and = InstKind::BinOp(BinOp::And, Operand::Value(t), Operand::ConstI64(k));
                out.push(inst(Some(m), and));
                match tests.get(&k) {
                    Some(&c) => {
                        let x = fresh(func, Type::I64);
                        let xor =
                            InstKind::BinOp(BinOp::Xor, Operand::Value(m), Operand::ConstI64(c));
                        out.push(inst(Some(x), xor));
                        x
                    }
                    None => m,
                }
            }
        };
        out.push(inst(Some(c), InstKind::Copy(w.ty, Operand::Value(t))));
    }
}

/// Move the tests of the masked reads and of their narrower masks onto
/// the folded cells.
fn fold_tests(
    func: &mut Function,
    masked: &HashMap<ValueId, i64>,
    narrowed: &HashMap<ValueId, (i64, i64)>,
    tests: &HashMap<i64, i64>,
    uses: &HashMap<ValueId, Vec<BlockId>>,
) {
    let folded: HashMap<ValueId, i64> = (masked.iter())
        .filter_map(|(r, k)| Some((*r, *tests.get(k)?)))
        .collect();
    plan::test_against_folded(func, &folded, uses);
    let adjust: HashMap<ValueId, i64> = (narrowed.iter())
        .map(|(t, (k, n))| (*t, tests[k] & n))
        .collect();
    if !adjust.is_empty() {
        plan::narrowed_against_folded(func, &adjust, uses);
    }
}

/// Rewrite the touched blocks: drop the cached flags-word loads, turn
/// each read into a copy of its cell (or hand its uses the cell, for a
/// read in `direct`), and read the cells again behind each kernel run.
/// Returns the reads whose uses now name the cell.
fn rewrite(
    func: &mut Function,
    blocks: &[BlockId],
    scan: &Scan,
    cells: &Cells,
    direct: &HashSet<ValueId>,
    tests: &HashMap<i64, i64>,
    stats: &mut LoadRereadStats,
) -> HashMap<ValueId, Operand> {
    let mut replace: HashMap<ValueId, Operand> = HashMap::default();
    for &b in blocks.iter().filter(|b| scan.touched.contains(b)) {
        let old = std::mem::take(&mut func.blocks[b.0 as usize].insts);
        let kernels = scan.rereads.get(&b).map_or(&[][..], Vec::as_slice);
        let mut out = Vec::with_capacity(old.len());
        for (at, i) in old.into_iter().enumerate() {
            if cells.drops(i.result) {
                continue;
            }
            if let Some((ty, c)) = cells.of(&i.kind) {
                match i.result {
                    Some(r) if direct.contains(&r) => {
                        replace.insert(r, Operand::Value(c));
                    }
                    _ => out.push(Inst {
                        kind: InstKind::Copy(ty, Operand::Value(c)),
                        ..i
                    }),
                }
                continue;
            }
            out.push(i);
            // a kernel right behind this one reads the words again for both
            if kernels.contains(&at) && !kernels.contains(&(at + 1)) {
                read_into(func, cells, tests, &mut out);
                stats.rereads_placed += 1;
            }
        }
        func.blocks[b.0 as usize].insts = out;
    }
    replace
}

/// Hand every use of a read in `replace` its cell.
fn replace_uses(
    func: &mut Function,
    replace: &HashMap<ValueId, Operand>,
    uses: &HashMap<ValueId, Vec<BlockId>>,
) {
    let mut at: Vec<BlockId> = (replace.keys())
        .filter_map(|r| uses.get(r))
        .flatten()
        .copied()
        .collect();
    at.sort_unstable_by_key(|b| b.0);
    at.dedup();
    for b in at {
        let block = &mut func.blocks[b.0 as usize];
        for inst in block.insts.iter_mut() {
            rewrite_operands(&mut inst.kind, replace);
        }
        match &mut block.term {
            Terminator::Ret(Some(op)) => *op = resolve(op, replace),
            Terminator::CondBr { cond, .. } => *cond = resolve(cond, replace),
            _ => {}
        }
    }
}
