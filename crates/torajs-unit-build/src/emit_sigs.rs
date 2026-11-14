//! The signature rows of a unit: one per function a program calls by
//! name (an entry, or a boxed adapter of one), so the program's link
//! can check that its declaration of the function is the unit's.
//!
//! The SSA spellings are what the link compares: the parameter and
//! result types the code generator compiled the function for, spelled
//! the same in every compile (`ssa::type_text`). The annotations are
//! the source's: the parameters of the class constructor, method or
//! function the entry lowers, an init's none.

use torajs_core::ast::{Param, Stmt};
use torajs_core::ssa::{FuncId, Module, ShapeTables, type_text};
use torajs_unit as fmt;

use crate::emit_rows::Rows;
use crate::surface::Surface;
use crate::unit::Unit;

/// A row for each function of `unit` that `kept` says keeps its name
/// and whose face the source states; `Err` names an entry it does not.
pub(crate) fn signatures(
    unit: &Unit,
    kept: &[bool],
    rows: &mut Rows,
) -> Result<Vec<fmt::Signature>, String> {
    let m = &unit.module;
    let mut out = Vec::new();
    for (k, (id, _)) in unit.funcs.iter().enumerate() {
        if !kept[k] {
            continue;
        }
        let name = m.func_name(*id);
        let body = name.strip_prefix("__boxed_").unwrap_or(name);
        let face = face(&unit.surface, &unit.spec.init_name(), body)
            .ok_or_else(|| format!("`{name}`: the source states no face for it"))?;
        let params = (face.0.iter())
            .map(|p| rows.ty(p.type_ann.as_deref().unwrap_or("any")))
            .collect();
        let ret = rows.ty(&face.1);
        let (ssa_params, ssa_ret) = ssa_face(m, *id);
        out.push(fmt::Signature {
            func: k as u32,
            params,
            ret,
            result_repr: 0,
            ssa_params: ssa_params.iter().map(|t| rows.ty(t)).collect(),
            ssa_ret: rows.ty(&ssa_ret),
        });
    }
    Ok(out)
}

/// The parameter and result types `id` compiled for, spelled as
/// `type_text` spells them.
pub fn ssa_face(m: &Module, id: FuncId) -> (Vec<String>, String) {
    let t = ShapeTables {
        structs: &m.struct_layouts,
        arrs: &m.arr_layouts,
        sigs: &m.signatures,
    };
    let f = &m.funcs[id.0 as usize];
    let params = (f.params.iter())
        .map(|v| type_text(t, f.values[v.0 as usize].ty))
        .collect();
    (params, type_text(t, f.ret))
}

/// The source parameters and the result annotation of the entry
/// `name`: a class's constructor (`__new_<C>`, `__cm_<C>__ctor`), a
/// static or instance method (`__sm_<C>__<m>`, `__cm_<C>__<m>`), an
/// init (`<init>`, `<init>_<C>`), or an exported function.
fn face<'s>(surface: &'s Surface, init: &str, name: &str) -> Option<(&'s [Param], String)> {
    if name == init || name.strip_prefix(init).is_some_and(|r| r.starts_with('_')) {
        return Some((&[], "void".to_string()));
    }
    for s in surface.classes() {
        let Stmt::ClassDecl {
            name: c,
            ctor,
            methods,
            static_methods,
            ..
        } = s
        else {
            continue;
        };
        if name == format!("__new_{c}") || name == format!("__cm_{c}__ctor") {
            let ret = if name.starts_with("__new_") {
                c
            } else {
                "void"
            };
            return Some((
                ctor.as_ref().map_or(&[][..], |k| &k.params),
                ret.to_string(),
            ));
        }
        let (list, member) = match (
            name.strip_prefix(&format!("__sm_{c}__")),
            name.strip_prefix(&format!("__cm_{c}__")),
        ) {
            (Some(m), _) => (static_methods, m),
            (_, Some(m)) => (methods, m),
            _ => continue,
        };
        let method = list.iter().find(|x| x.name.lossy() == member)?;
        let ret = method.return_type.clone().unwrap_or_else(|| "any".into());
        return Some((&method.params, ret));
    }
    surface.exports.iter().find_map(|e| match e {
        crate::surface::Exported::Function(Stmt::FnDecl {
            name: n,
            params,
            return_type,
            ..
        }) if n == name => Some((&params[..], return_type.clone()?)),
        _ => None,
    })
}
