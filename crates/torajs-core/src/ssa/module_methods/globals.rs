//! The function-name, data-global and dispatch-table definitions a
//! module carries.

use std::borrow::Cow;

use crate::ssa::{FuncId, GlobalTarget, InstKind, Module, PinScalar, StringId, Type};

#[derive(Debug, Clone)]
pub struct FnNameEntry {
    /// Which fn this entry names. The link-time emitter resolves
    /// this to the fn's final vaddr through the standard symbol
    /// table + chain-fixup path.
    pub fn_id: FuncId,
    /// Surface name as the user wrote it. For top-level `function foo()`
    /// declarations this is `"foo"`; for `let f = () => {}` arrow
    /// expressions assigned to a single binding context, it's the
    /// binding name `"f"`; anonymous closures don't get an entry
    /// (runtime falls back to `[Function (anonymous)]`). A property
    /// key (a class method's row is named by its key, WTF-8).
    pub name: crate::ast::PropKey,
    /// String table id where the name's raw byte payload lives —
    /// `Module::strings[name_sid.0]`. The link layer turns this into
    /// the `__user_string_<sid>` alias for the rodata table's
    /// name_ptr chain-fixup target.
    pub name_sid: StringId,
    /// ES-spec `Function.length` — the count of leading params
    /// before the first default / rest param. Rides the
    /// rodata entry's former `_pad: u32` slot so the runtime
    /// `.length` read answers it without an ABI size change.
    pub arity: u32,
    /// String table id of the
    /// type-erased source text (`fn_source_erase::erase_types` over
    /// the recorded decl span), or `None` when the decl carries the
    /// (0,0) sentinel span (synthesized forwarders / bound wrappers).
    /// The link layer bakes it as the entry's `src_ptr` chain-fixup
    /// target; `None` emits a NULL src_ptr the runtime treats as
    /// "no source recorded".
    pub src_sid: Option<StringId>,
    /// ES `String.length` of the erased source (code units — same
    /// contract as the interned literal's `length`). 0 when
    /// `src_sid` is `None`.
    pub src_len: u32,
}

#[derive(Debug, Clone)]
pub struct DataGlobal {
    pub name: String,
    pub ty: Type,
    pub kind: DataGlobalKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataGlobalKind {
    Binding,
    FnCell { of: String, naked: bool },
}

/// Put `globals` in layout order: by name, a binding ahead of a
/// function-value cell of the same name, two of one name and kind in
/// the order given. Answers the new index of each old one. An id
/// (`DataId`) is an index of this order, so one handed out before the
/// sort goes through [`remap_data_ids`].
pub fn sort_data_globals(globals: &mut Vec<DataGlobal>) -> Vec<u32> {
    let rank = |g: &DataGlobal| match g.kind {
        DataGlobalKind::Binding => 0u8,
        DataGlobalKind::FnCell { .. } => 1,
    };
    let mut order: Vec<usize> = (0..globals.len()).collect();
    order.sort_by(|&a, &b| {
        let (x, y) = (&globals[a], &globals[b]);
        (x.name.cmp(&y.name))
            .then(rank(x).cmp(&rank(y)))
            .then(a.cmp(&b))
    });
    let mut perm = vec![0u32; order.len()];
    for (new, &old) in order.iter().enumerate() {
        perm[old] = new as u32;
    }
    let mut taken: Vec<Option<DataGlobal>> =
        std::mem::take(globals).into_iter().map(Some).collect();
    globals.extend(
        order
            .iter()
            .map(|&old| taken[old].take().expect("each index once")),
    );
    perm
}

/// Point everything in `module` that holds a `DataId` at the new index
/// `perm[old]`: each global reference of a data global, and the
/// globals the pin facts name.
pub fn remap_data_ids(module: &mut Module, perm: &[u32]) {
    let blocks = module.funcs.iter_mut().flat_map(|f| &mut f.blocks);
    for inst in blocks.flat_map(|b| &mut b.insts) {
        if let InstKind::GlobalRef(GlobalTarget::Data(id) | GlobalTarget::FnCell(id)) =
            &mut inst.kind
        {
            id.0 = perm[id.index()];
        }
    }
    for scalar in module.pins.iter_mut().flat_map(|p| &mut p.scalars) {
        if let PinScalar::Global { data, .. } = scalar {
            data.0 = perm[data.index()];
        }
    }
}

impl Module {
    /// The name `target` prints as in the IR and in diagnostics: a data
    /// global by the name the module gives it, anything else by the
    /// name of its kind.
    pub fn global_name<'a>(&'a self, target: &'a GlobalTarget) -> Cow<'a, str> {
        match target.data_id() {
            Some(data) => Cow::Borrowed(&self.data_globals[data.index()].name),
            None => (target.legacy_name()).expect("only a data global has no name"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct VtableGlobal {
    /// Surface-level class name (`"Animal"`, `"Promise"`, etc.). The
    /// emitted symbol is `__vtable_<class_name>`.
    pub class_name: String,
    pub kind: TableKind,
    /// Slot[i] = the `__cm_<X>__<method[i]>` fn for whichever class
    /// X is the deepest ancestor of `class_name` (incl. itself) that
    /// has an own impl. None = no impl in MRO; the slot is null.
    /// Length matches `ast.method_index`'s entry count.
    pub fn_ids: Vec<Option<FuncId>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableKind {
    Dispatch,
    ThenTwins,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssa::{ArrId, DataId, Function, PinFact, StructId, Terminator};

    fn global(name: &str, kind: DataGlobalKind) -> DataGlobal {
        DataGlobal {
            name: name.into(),
            ty: Type::Ptr,
            kind,
        }
    }

    fn cell(of: &str) -> DataGlobalKind {
        DataGlobalKind::FnCell {
            of: of.into(),
            naked: true,
        }
    }

    #[test]
    fn the_order_is_by_name_then_binding_first_then_as_given() {
        let mut globals = vec![
            global("b", cell("first")),
            global("b", DataGlobalKind::Binding),
            global("b", cell("second")),
            global("a", DataGlobalKind::Binding),
        ];
        let perm = sort_data_globals(&mut globals);
        assert_eq!(perm, [2, 1, 3, 0]);
        let kinds: Vec<_> = globals.iter().map(|g| (&*g.name, &g.kind)).collect();
        assert_eq!(
            kinds,
            [
                ("a", &DataGlobalKind::Binding),
                ("b", &DataGlobalKind::Binding),
                ("b", &cell("first")),
                ("b", &cell("second")),
            ]
        );
    }

    #[test]
    fn a_remap_moves_every_reference_and_every_pinned_global() {
        let mut f = Function::new("f", Type::Void);
        let b = f.add_block();
        for target in [
            GlobalTarget::Data(DataId(0)),
            GlobalTarget::FnCell(DataId(1)),
            GlobalTarget::Vtable("C".into()),
        ] {
            f.append_inst(b, InstKind::GlobalRef(target), Type::Ptr, None);
        }
        f.set_term(b, Terminator::Ret(None));
        let mut m = Module::default();
        m.funcs.push(f);
        m.pins.push(PinFact {
            sid: StructId(0),
            field_off: 0,
            arr: ArrId(0),
            cluster: Vec::new(),
            entries: Vec::new(),
            direct_only: true,
            quiet: Vec::new(),
            scalars: vec![
                PinScalar::Global {
                    data: DataId(1),
                    ty: Type::I64,
                },
                PinScalar::Field {
                    off: 8,
                    ty: Type::I64,
                },
            ],
        });
        remap_data_ids(&mut m, &[2, 0]);
        let kinds: Vec<&InstKind> = m.funcs[0].blocks[0].insts.iter().map(|i| &i.kind).collect();
        assert_eq!(
            kinds,
            [
                &InstKind::GlobalRef(GlobalTarget::Data(DataId(2))),
                &InstKind::GlobalRef(GlobalTarget::FnCell(DataId(0))),
                &InstKind::GlobalRef(GlobalTarget::Vtable("C".into())),
            ]
        );
        assert_eq!(
            m.pins[0].scalars,
            [
                PinScalar::Global {
                    data: DataId(0),
                    ty: Type::I64,
                },
                PinScalar::Field {
                    off: 8,
                    ty: Type::I64,
                },
            ]
        );
    }
}
