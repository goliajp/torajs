//! Whether a unit is the one a program was compiled against: compiled
//! for the program's target, laying out each class the program gives
//! the unit's tag as the program does, and defining each function the
//! program declares with the types the program calls it with. A unit
//! compiled from another source, or by another tr, fails one of them
//! here rather than running with wrong values.

use std::any::TypeId;
use std::collections::HashMap;

use torajs_core::ssa::{FuncId, InstKind, Module, Operand, ShapeTables, Type, type_text};
use torajs_link::format::{Elf64, MachO, ObjectFormat, Pe};
use torajs_unit_build::emit_sigs::ssa_face;
use torajs_unit_build::torajs_unit as fmt;
use torajs_unit_build::torajs_unit::{
    ClassRow, FieldRow, FunctionRow, SignatureRow, TypeListRow, TypeRow, UnitView,
};

/// Check `view` against `module`, linked for `F` and `isa`; `slots`
/// says where each of the unit's functions lands.
pub(super) fn unit<F: ObjectFormat>(
    view: &UnitView,
    module: &Module,
    isa: torajs_target::Isa,
    slots: &[Option<usize>],
) -> Result<(), String> {
    target::<F>(view, module, isa)?;
    layouts(view, module)?;
    signatures(view, module, slots)
}

fn target<F: ObjectFormat>(
    view: &UnitView,
    module: &Module,
    isa: torajs_target::Isa,
) -> Result<(), String> {
    let want_isa = match isa {
        torajs_target::Isa::Aarch64 => fmt::Isa::Aarch64,
        torajs_target::Isa::X86_64 => fmt::Isa::X86_64,
        torajs_target::Isa::Wasm32 => fmt::Isa::Wasm32,
    };
    let f = TypeId::of::<F>();
    let want_format = if f == TypeId::of::<MachO>() {
        Some(fmt::Format::MachO)
    } else if f == TypeId::of::<Elf64>() {
        Some(fmt::Format::Elf64)
    } else if f == TypeId::of::<Pe>() {
        Some(fmt::Format::Pe)
    } else {
        None
    };
    if view.isa() != want_isa || Some(view.format()) != want_format {
        return Err(format!(
            "it is for {:?} {:?}, the program for {want_isa:?} {want_format:?}",
            view.isa(),
            view.format()
        ));
    }
    if view.target_facts() != format!("{:?}", module.target).as_bytes() {
        return Err("it was compiled for other target facts".to_string());
    }
    Ok(())
}

/// Each named class of the unit the program gives a layout row: the
/// row is at the unit's tag, of the same name and fields.
fn layouts(view: &UnitView, module: &Module) -> Result<(), String> {
    for c in view.rows::<ClassRow>().filter(|c| c.is_named) {
        let Some(row) = module.class_layouts.get(c.tag as usize - 1) else {
            continue;
        };
        if row.class_name.is_empty() {
            continue;
        }
        let ours: Vec<(String, u32, u8)> = (row.field_metadata.iter())
            .map(|f| (f.name.lossy().into_owned(), f.offset, f.type_tag))
            .collect();
        let theirs: Vec<(String, u32, u8)> = (view.rows_in::<FieldRow>(c.fields))
            .map(|f| (f.name.to_string(), f.offset, f.type_tag))
            .collect();
        if row.class_name != c.name || !row.is_named || ours != theirs {
            return Err(format!(
                "tag {} is `{}` {ours:?} in the program, `{}` {theirs:?} in the unit",
                c.tag, row.class_name, c.name
            ));
        }
    }
    Ok(())
}

/// Each declaration of the program the unit fills: the unit carries
/// its signature, the declared parameters and result are the unit's,
/// and every call the program makes of it passes the unit's parameter
/// count and types.
pub(super) fn signatures(
    view: &UnitView,
    module: &Module,
    slots: &[Option<usize>],
) -> Result<(), String> {
    let types: Vec<&str> = view.rows::<TypeRow>().map(|t| t.annotation).collect();
    let sigs: HashMap<u32, SignatureRow> =
        view.rows::<SignatureRow>().map(|s| (s.func, s)).collect();
    let t = ShapeTables {
        structs: &module.struct_layouts,
        arrs: &module.arr_layouts,
        sigs: &module.signatures,
    };
    // slot → (the function's symbol, its parameter types, its result)
    let mut filled: HashMap<usize, (&str, Vec<&str>)> = HashMap::new();
    for (u, slot) in slots.iter().enumerate() {
        let Some(slot) = (*slot).filter(|&s| s < module.funcs.len()) else {
            continue;
        };
        let symbol = view.row::<FunctionRow>(u).symbol;
        let sig = (sigs.get(&(u as u32)))
            .ok_or_else(|| format!("`{symbol}` has no signature in the unit"))?;
        let (ours, ret) = ssa_face(module, FuncId(slot as u32));
        if ret != types[sig.ssa_ret as usize] {
            let theirs = types[sig.ssa_ret as usize];
            return Err(format!(
                "`{symbol}` returns {ret} in the program, {theirs} in the unit"
            ));
        }
        let params: Vec<&str> = (view.rows_in::<TypeListRow>(sig.ssa_params))
            .map(|p| types[p.ty as usize])
            .collect();
        // the declaration's own face, whether or not the program calls
        // it: its address reaches code that calls it by that face
        if ours != params {
            return Err(format!(
                "`{symbol}` takes {ours:?} in the program, {params:?} in the unit"
            ));
        }
        filled.insert(slot, (symbol, params));
    }
    for f in &module.funcs {
        for i in f.blocks.iter().flat_map(|b| &b.insts) {
            let InstKind::Call(FuncId(callee), args) = &i.kind else {
                continue;
            };
            let Some((symbol, params)) = filled.get(&(*callee as usize)) else {
                continue;
            };
            let fits = args.len() == params.len()
                && (args.iter().zip(params)).all(|(a, p)| match a {
                    Operand::Value(v) => type_text(t, f.values[v.0 as usize].ty) == *p,
                    // an untyped constant fits a slot of its register class
                    Operand::ConstF64(_) => *p == type_text(t, Type::F64),
                    _ => *p != type_text(t, Type::F64),
                });
            if !fits {
                return Err(format!(
                    "`{}` calls `{symbol}` with {} arguments where the unit takes {params:?}",
                    f.name,
                    args.len()
                ));
            }
        }
    }
    Ok(())
}
