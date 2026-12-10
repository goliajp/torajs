//! A load or store straight through a symbol's address folds the low
//! half of that address into the access itself.
//!
//! `GlobalRef(sym)` lowers to `ADRP Xd, page(sym); ADD Xd, Xd,
//! #lo12(sym)`, and a `Load` / `Store` at offset 0 through it then
//! adds an `LDR` / `STR [Xd]`. When the address has no other reader,
//! the `ADD` is redundant: `LDR Xt, [Xd, #lo12(sym)]` reads the same
//! word, with the PAGEOFF12 reloc on the access (the linker scales it
//! by the access size). The throw check after every call that may
//! raise is exactly this shape, as is every module `let` read and
//! write.
//!
//! The access must sit in the address's own block: an address the
//! optimizer hoisted out of a loop is materialized once, and folding
//! it into the access inside the loop would put an `ADRP` back on
//! every iteration.
//!
//! An address every reader of which is such an access in its block
//! (a module `let` read, changed and written back) keeps only its
//! `ADRP`: each access reads the page from the address's register and
//! carries its own PAGEOFF12.
//!
//! The scaled immediate only reaches a symbol aligned to the access
//! size, so the fold is limited to the 8-byte accesses of symbols
//! known to be 8-aligned: the module's own data globals of 8-byte
//! slots, and the runtime's 64-bit atomic flags.

use crate::reloc::CodeRef;

use torajs_core::ssa::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{
    Function, GlobalTarget, InstKind, Module, Operand, RuntimeStatic, Type, ValueId,
};

/// The planned folds of one function: the `GlobalRef`s that emit
/// nothing, the ones that emit only their page, and the accesses that
/// fold the page offset, each keyed by (block id, inst index).
#[derive(Default)]
pub(crate) struct GlobalAccesses {
    absorbed: HashSet<(u32, u32)>,
    paged: HashMap<(u32, u32), CodeRef>,
    accesses: HashMap<(u32, u32), Access>,
}

/// A folded access: its symbol, and the address whose register holds
/// the page already, if one does.
pub(crate) struct Access {
    pub(crate) sym: CodeRef,
    pub(crate) page: Option<ValueId>,
}

impl GlobalAccesses {
    pub(crate) fn absorbed(&self, b: u32, i: u32) -> bool {
        self.absorbed.contains(&(b, i))
    }

    pub(crate) fn paged_sym(&self, b: u32, i: u32) -> Option<&CodeRef> {
        self.paged.get(&(b, i))
    }

    pub(crate) fn access(&self, b: u32, i: u32) -> Option<&Access> {
        self.accesses.get(&(b, i))
    }
}

/// The globals known to sit on an 8-byte boundary: the module's data
/// globals of 8-byte slots, by id, and the runtime's 64-bit flags.
#[derive(Debug, Clone, Default)]
pub(crate) struct Aligned8 {
    data: Vec<bool>,
}

impl Aligned8 {
    pub(super) fn of(module: &Module) -> Self {
        // the link lays a data global out at its slot's natural
        // alignment, 4 for an I32 and 8 for everything else
        Aligned8 {
            data: (module.data_globals.iter())
                .map(|g| g.ty != Type::I32)
                .collect(),
        }
    }

    /// A function compiled outside any module knows no data global.
    fn contains(&self, target: &GlobalTarget) -> bool {
        match target {
            GlobalTarget::Runtime(RuntimeStatic::ThrowActive | RuntimeStatic::WeakrefActive) => {
                true
            }
            target => (target.data_id())
                .is_some_and(|d| self.data.get(d.index()).is_some_and(|aligned| *aligned)),
        }
    }
}

/// An 8-byte access whose address is `v`, if `kind` is one at offset
/// 0: the X / D forms of `emit_load` and `emit_store`. An I32 or
/// vector access, or a store of the address itself, never folds.
fn access_through(func: &Function, kind: &InstKind) -> Option<ValueId> {
    match kind {
        InstKind::Load(ty, Operand::Value(p), 0) if !matches!(ty, Type::I32 | Type::Vec(_)) => {
            Some(*p)
        }
        InstKind::Store(val, Operand::Value(p), 0) => {
            let narrow = match val {
                Operand::ConstI32(_) => true,
                Operand::Value(v) => {
                    *v == *p || matches!(func.value_type(*v), Type::I32 | Type::Vec(_))
                }
                _ => false,
            };
            (!narrow).then_some(*p)
        }
        _ => None,
    }
}

pub(super) fn plan(
    func: &Function,
    uses: &super::brfuse::Uses,
    aligned8: &Aligned8,
) -> GlobalAccesses {
    // a value defined more than once may hold something other than the
    // address at an access, so only a single definition folds
    let mut defs = vec![0u32; func.values.len()];
    let mut refs: HashMap<ValueId, ((u32, u32), &GlobalTarget)> = HashMap::default();
    for block in &func.blocks {
        for (ii, inst) in block.insts.iter().enumerate() {
            if let Some(r) = inst.result {
                let i = r.0 as usize;
                if defs.len() <= i {
                    defs.resize(i + 1, 0);
                }
                defs[i] += 1;
            }
            if let (InstKind::GlobalRef(sym), Some(r)) = (&inst.kind, inst.result)
                && aligned8.contains(sym)
                && uses.contains_key(&r)
            {
                refs.insert(r, ((block.id.0, ii as u32), sym));
            }
        }
    }
    refs.retain(|r, _| defs[r.0 as usize] == 1);
    let mut out = GlobalAccesses::default();
    if refs.is_empty() {
        return out;
    }
    // the accesses through each address after it in its own block; an
    // address with a reader of another kind, or elsewhere, keeps its ADD
    let mut through: HashMap<ValueId, Vec<(u32, u32)>> = HashMap::default();
    for block in &func.blocks {
        for (ii, inst) in block.insts.iter().enumerate() {
            if let Some(p) = access_through(func, &inst.kind)
                && let Some(&(at, _)) = refs.get(&p)
                && at.0 == block.id.0
                && ii as u32 > at.1
            {
                through.entry(p).or_default().push((block.id.0, ii as u32));
            }
        }
    }
    for (p, sites) in through {
        let (at, sym) = &refs[&p];
        if uses.get(&p) != Some(&(sites.len() as u32)) {
            continue;
        }
        let page = if sites.len() == 1 {
            out.absorbed.insert(*at);
            None
        } else {
            out.paged.insert(*at, CodeRef::Global((*sym).clone()));
            Some(p)
        };
        for site in sites {
            let sym = CodeRef::Global((*sym).clone());
            out.accesses.insert(site, Access { sym, page });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{ModuleFacts, compile_function_in};
    use crate::isa::Arm64;
    use crate::reloc::RelocKind;
    use torajs_core::ssa::{
        BinOp, DataId, Function, GlobalTarget, Inst, InstKind, Operand, RuntimeStatic, Terminator,
        Type, ValueId,
    };

    const LDR_X_IMM: (u32, u32) = (0xFFC0_0000, 0xF940_0000);
    const STR_X_IMM: (u32, u32) = (0xFFC0_0000, 0xF900_0000);
    const ADD_X_IMM: (u32, u32) = (0xFF80_0000, 0x9100_0000);
    const LDR_D_IMM: (u32, u32) = (0xFFC0_0000, 0xFD40_0000);
    const STR_D_IMM: (u32, u32) = (0xFFC0_0000, 0xFD00_0000);

    const THROW_ACTIVE: GlobalTarget = GlobalTarget::Runtime(RuntimeStatic::ThrowActive);
    /// an 8-byte data global, and one of 4 bytes
    const G64: GlobalTarget = GlobalTarget::Data(DataId(0));
    const G32: GlobalTarget = GlobalTarget::Data(DataId(1));

    fn facts() -> ModuleFacts {
        ModuleFacts {
            aligned8: super::Aligned8 {
                data: vec![true, false],
            },
            ..Default::default()
        }
    }

    /// The word each PageOff12 reloc of `f` sits on.
    fn compile(f: &Function) -> Vec<u32> {
        let c = compile_function_in::<Arm64>(f, &facts());
        let words: Vec<u32> = c
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|w| u32::from_le_bytes(*w))
            .collect();
        c.relocs
            .iter()
            .filter(|r| matches!(r.kind, RelocKind::PageOff12 { .. }))
            .map(|r| words[r.byte_offset as usize / 4])
            .collect()
    }

    fn is(w: u32, (mask, val): (u32, u32)) -> bool {
        w & mask == val
    }

    /// `ret load(ty, global_ref(sym))`, the address read `reads` times.
    fn load_of(sym: GlobalTarget, ty: Type, reads: usize) -> Function {
        let mut f = Function::new("t", ty);
        let b = f.add_block();
        let g = f.append_inst(b, InstKind::GlobalRef(sym), Type::Ptr, None);
        let mut last = Operand::ConstI64(0);
        for _ in 0..reads {
            let v = f.append_inst(b, InstKind::Load(ty, Operand::Value(g), 0), ty, None);
            last = Operand::Value(v);
        }
        f.set_term(b, Terminator::Ret(Some(last)));
        f
    }

    #[test]
    fn a_single_read_of_an_aligned_symbol_folds_the_page_offset() {
        let lo12 = compile(&load_of(THROW_ACTIVE, Type::I64, 1));
        assert_eq!(lo12.len(), 1);
        assert!(is(lo12[0], LDR_X_IMM), "{:#x}", lo12[0]);
    }

    #[test]
    fn an_unknown_symbol_keeps_the_add() {
        let lo12 = compile(&load_of(G32, Type::I64, 1));
        assert_eq!(lo12.len(), 1);
        assert!(is(lo12[0], ADD_X_IMM), "{:#x}", lo12[0]);
    }

    #[test]
    fn accesses_sharing_an_address_share_its_page() {
        let c = compile_function_in::<Arm64>(&load_of(G64, Type::I64, 2), &facts());
        let lo12 = compile(&load_of(G64, Type::I64, 2));
        assert_eq!(lo12.len(), 2);
        assert!(lo12.iter().all(|w| is(*w, LDR_X_IMM)), "{lo12:x?}");
        let pages = (c.relocs.iter())
            .filter(|r| matches!(r.kind, RelocKind::Page21 { .. }))
            .count();
        assert_eq!(pages, 1);
    }

    #[test]
    fn a_read_and_a_write_back_share_one_page() {
        let mut f = Function::new("t", Type::I64);
        let b = f.add_block();
        let g = f.append_inst(b, InstKind::GlobalRef(G64), Type::Ptr, None);
        let v = f.append_inst(
            b,
            InstKind::Load(Type::I64, Operand::Value(g), 0),
            Type::I64,
            None,
        );
        let w = f.append_inst(
            b,
            InstKind::BinOp(BinOp::Add, Operand::Value(v), Operand::ConstI64(1)),
            Type::I64,
            None,
        );
        f.append_void(b, InstKind::Store(Operand::Value(w), Operand::Value(g), 0));
        f.set_term(b, Terminator::Ret(Some(Operand::Value(w))));
        let lo12 = compile(&f);
        assert_eq!(lo12.len(), 2);
        assert!(
            is(lo12[0], LDR_X_IMM) && is(lo12[1], STR_X_IMM),
            "{lo12:x?}"
        );
        // the store reads the page from the register the load read it from
        assert_eq!((lo12[0] >> 5) & 0x1F, (lo12[1] >> 5) & 0x1F);
    }

    #[test]
    fn an_address_read_another_way_keeps_the_add() {
        let mut f = load_of(G64, Type::I64, 1);
        let b = f.blocks[0].id;
        let g = f.blocks[0].insts[0].result.expect("ref");
        f.set_term(b, Terminator::Ret(Some(Operand::Value(g))));
        let lo12 = compile(&f);
        assert_eq!(lo12.len(), 1);
        assert!(is(lo12[0], ADD_X_IMM), "{:#x}", lo12[0]);
    }

    #[test]
    fn a_four_byte_read_keeps_the_add() {
        let lo12 = compile(&load_of(G64, Type::I32, 1));
        assert_eq!(lo12.len(), 1);
        assert!(is(lo12[0], ADD_X_IMM), "{:#x}", lo12[0]);
    }

    #[test]
    fn a_store_folds_the_page_offset() {
        let mut f = Function::new("t", Type::I64);
        let p = f.add_param(Type::I64, "p");
        let b = f.add_block();
        let g = f.append_inst(b, InstKind::GlobalRef(G64), Type::Ptr, None);
        f.append_void(b, InstKind::Store(Operand::Value(p), Operand::Value(g), 0));
        f.set_term(b, Terminator::Ret(Some(Operand::ConstI64(0))));
        let lo12 = compile(&f);
        assert_eq!(lo12.len(), 1);
        assert!(is(lo12[0], STR_X_IMM), "{:#x}", lo12[0]);
    }

    /// `store val -> global_ref("g64")`, then `ret 0`.
    fn store_of(val: Operand, param: Option<Type>) -> Function {
        let mut f = Function::new("t", Type::I64);
        let val = match param {
            Some(ty) => Operand::Value(f.add_param(ty, "p")),
            None => val,
        };
        let b = f.add_block();
        let g = f.append_inst(b, InstKind::GlobalRef(G64), Type::Ptr, None);
        f.append_void(b, InstKind::Store(val, Operand::Value(g), 0));
        f.set_term(b, Terminator::Ret(Some(Operand::ConstI64(0))));
        f
    }

    #[test]
    fn an_f64_read_folds_into_ldr_d() {
        let lo12 = compile(&load_of(G64, Type::F64, 1));
        assert_eq!(lo12.len(), 1);
        assert!(is(lo12[0], LDR_D_IMM), "{:#x}", lo12[0]);
    }

    #[test]
    fn an_f64_store_folds_into_str_d() {
        let lo12 = compile(&store_of(Operand::ConstI64(0), Some(Type::F64)));
        assert_eq!(lo12.len(), 1);
        assert!(is(lo12[0], STR_D_IMM), "{:#x}", lo12[0]);
    }

    #[test]
    fn a_zero_store_folds_into_str_xzr() {
        for zero in [Operand::ConstI64(0), Operand::ConstF64(0.0)] {
            let lo12 = compile(&store_of(zero, None));
            assert_eq!(lo12.len(), 1);
            assert!(is(lo12[0], STR_X_IMM), "{:#x}", lo12[0]);
            assert_eq!(lo12[0] & 0x1F, 31, "Rt must be xzr: {:#x}", lo12[0]);
        }
    }

    #[test]
    fn a_four_byte_store_keeps_the_add() {
        for lo12 in [
            compile(&store_of(Operand::ConstI32(7), None)),
            compile(&store_of(Operand::ConstI32(0), None)),
            compile(&store_of(Operand::ConstI64(0), Some(Type::I32))),
        ] {
            assert_eq!(lo12.len(), 1);
            assert!(is(lo12[0], ADD_X_IMM), "{:#x}", lo12[0]);
        }
    }

    #[test]
    fn an_access_in_another_block_keeps_the_add() {
        let mut f = Function::new("t", Type::I64);
        let entry = f.add_block();
        let body = f.add_block();
        let g = f.append_inst(entry, InstKind::GlobalRef(G64), Type::Ptr, None);
        f.set_term(entry, Terminator::Br(body));
        let v = f.append_inst(
            body,
            InstKind::Load(Type::I64, Operand::Value(g), 0),
            Type::I64,
            None,
        );
        f.set_term(body, Terminator::Ret(Some(Operand::Value(v))));
        let lo12 = compile(&f);
        assert_eq!(lo12.len(), 1);
        assert!(is(lo12[0], ADD_X_IMM), "{:#x}", lo12[0]);
    }

    /// What `plan` folds in `f`: (absorbed, paged, accesses).
    fn planned(f: &Function) -> (usize, usize, usize) {
        let uses = super::super::brfuse::count_uses(f);
        let p = super::plan(f, &uses, &facts().aligned8);
        (p.absorbed.len(), p.paged.len(), p.accesses.len())
    }

    fn def(r: ValueId, kind: InstKind) -> Inst {
        Inst {
            result: Some(r),
            kind,
            origin: None,
        }
    }

    /// `n` values of type `ty` in a one-block function with no instructions.
    fn with_values(ty: Type, n: usize) -> (Function, Vec<ValueId>) {
        let mut f = Function::new("t", ty);
        let b = f.add_block();
        let vals = (0..n)
            .map(|_| f.append_inst(b, InstKind::Identity(Operand::ConstI64(0)), ty, None))
            .collect();
        f.blocks[0].insts.clear();
        (f, vals)
    }

    #[test]
    fn an_access_ahead_of_the_address_folds_nothing() {
        // the first load reads whatever `g` held before the address, so
        // neither load may take the symbol's page
        let (mut f, v) = with_values(Type::I64, 4);
        let (g, a, b, s) = (v[0], v[1], v[2], v[3]);
        f.blocks[0].insts = vec![
            def(a, InstKind::Load(Type::I64, Operand::Value(g), 0)),
            def(g, InstKind::GlobalRef(G64)),
            def(b, InstKind::Load(Type::I64, Operand::Value(g), 0)),
            def(
                s,
                InstKind::BinOp(BinOp::Add, Operand::Value(a), Operand::Value(b)),
            ),
        ];
        f.blocks[0].term = Terminator::Ret(Some(Operand::Value(s)));
        assert_eq!(planned(&f), (0, 0, 0));
    }

    #[test]
    fn an_address_defined_twice_folds_nothing() {
        // the load reads the second definition, not the symbol
        let (mut f, v) = with_values(Type::I64, 2);
        let (g, a) = (v[0], v[1]);
        f.blocks[0].insts = vec![
            def(g, InstKind::GlobalRef(G64)),
            def(g, InstKind::Identity(Operand::ConstI64(0))),
            def(a, InstKind::Load(Type::I64, Operand::Value(g), 0)),
        ];
        f.blocks[0].term = Terminator::Ret(Some(Operand::Value(a)));
        assert_eq!(planned(&f), (0, 0, 0));
        assert_eq!(planned(&load_of(G64, Type::I64, 1)), (1, 0, 1));
        assert_eq!(planned(&load_of(G64, Type::I64, 2)), (0, 1, 2));
    }
}
