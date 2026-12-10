//! The data globals a lowering can address: the slot of each top-level
//! binding the module homes in one, by the binding's source name, and
//! the value cell of each function, by the function.
//!
//! A source name is unique among the bindings, so this table is the one
//! place a name turns into a data global's id; everything downstream
//! carries the id.

use std::collections::HashMap;

use crate::ssa::{DataGlobal, DataGlobalKind, DataId, FnTable, FuncId, Type};

pub(crate) struct GlobalSlots {
    bindings: HashMap<String, (DataId, Type)>,
    /// each function's value cell, and whether it is the naked one
    fn_cells: HashMap<FuncId, (DataId, bool)>,
}

impl GlobalSlots {
    /// The table over `sorted`, the module's data globals in their
    /// final order: `types` holds each binding's slot type, and a
    /// function-value cell belongs to the function its declaration's
    /// name stands for in `fn_table` (the first cell, for a name
    /// declared twice).
    pub(crate) fn of(
        mut types: HashMap<String, Type>,
        sorted: &[DataGlobal],
        fn_table: &FnTable,
    ) -> Self {
        let mut bindings = HashMap::with_capacity(types.len());
        let mut fn_cells = HashMap::new();
        for (i, g) in sorted.iter().enumerate() {
            let id = DataId(i as u32);
            match &g.kind {
                DataGlobalKind::Binding => {
                    let (name, ty) = types
                        .remove_entry(&g.name)
                        .expect("a binding's data global has a slot type");
                    bindings.insert(name, (id, ty));
                }
                DataGlobalKind::FnCell { of, naked } => {
                    if let Some(&fid) = fn_table.get(of) {
                        fn_cells.entry(fid).or_insert((id, *naked));
                    }
                }
            }
        }
        assert!(
            types.is_empty(),
            "internal error: a top-level binding has no data global"
        );
        GlobalSlots { bindings, fn_cells }
    }

    pub(crate) fn get(&self, name: &str) -> Option<&Type> {
        self.bindings.get(name).map(|(_, ty)| ty)
    }

    pub(crate) fn contains_key(&self, name: &str) -> bool {
        self.bindings.contains_key(name)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&String, &Type)> {
        self.bindings.iter().map(|(name, (_, ty))| (name, ty))
    }

    /// The data global and slot type of the binding `name`.
    pub(crate) fn slot(&self, name: &str) -> Option<(DataId, Type)> {
        self.bindings.get(name).copied()
    }

    /// The data global of the binding `name`, which the caller found
    /// in this table.
    pub(crate) fn id(&self, name: &str) -> DataId {
        match self.bindings.get(name) {
            Some((id, _)) => *id,
            None => panic!("internal error: `{name}` is not a data global of the module"),
        }
    }

    /// The value cell of function `fid`, the naked one or the shell's.
    pub(crate) fn fn_cell(&self, fid: FuncId, naked: bool) -> DataId {
        match self.fn_cells.get(&fid) {
            Some(&(id, kind)) if kind == naked => id,
            _ => panic!(
                "internal error: function {} has no {} value cell",
                fid.0,
                if naked { "naked" } else { "shell" }
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssa::sort_data_globals;

    /// A user global spelled like a function's value cell: the binding
    /// and the cell are two data globals, each found by its own key.
    #[test]
    fn a_binding_and_a_function_cell_of_one_name_are_two_globals() {
        let name = "__fncell_naked_f";
        let mut globals = vec![
            DataGlobal {
                name: name.into(),
                ty: Type::Ptr,
                kind: DataGlobalKind::FnCell {
                    of: "f".into(),
                    naked: true,
                },
            },
            DataGlobal {
                name: name.into(),
                ty: Type::I64,
                kind: DataGlobalKind::Binding,
            },
        ];
        sort_data_globals(&mut globals);
        let mut fn_table = FnTable::default();
        fn_table.insert("f", FuncId(7));
        let types = HashMap::from([(name.to_string(), Type::I64)]);
        let slots = GlobalSlots::of(types, &globals, &fn_table);
        assert_eq!(slots.slot(name), Some((DataId(0), Type::I64)));
        assert_eq!(slots.fn_cell(FuncId(7), true), DataId(1));
    }
}
