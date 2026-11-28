//! The signature rows of a unit: one per function a program calls by
//! name (an entry, or a boxed adapter of one), so the program's link
//! can check that its declaration of the function is the unit's.
//!
//! The SSA spellings are what the link compares: the parameter and
//! result types the code generator compiled the function for, spelled
//! the same in every compile (`ssa::type_text`). The annotations are
//! the ones written on the declaration the function was compiled from,
//! as the desugar and the monomorphization left it: one per parameter
//! of that declaration, hidden ones (`__this`, `__new_target`,
//! `__torajs_argv`) included, and the result's; an empty string where
//! the declaration writes none. An init, which no declaration states,
//! has no parameter and returns `void`.

use std::collections::HashMap;

use torajs_core::ast::{Ast, Stmt};
use torajs_core::ssa::{FuncId, Module, ShapeTables, type_text};
use torajs_unit as fmt;

use crate::emit_rows::Rows;
use crate::unit::Unit;

/// The face of each top-level function declaration of a checked
/// program, by name; `None` for a name declared more than once.
pub struct Decls(HashMap<String, Option<Face>>);

/// A declaration's parameter annotations and result annotation, an
/// empty string for each one it does not write.
struct Face {
    params: Vec<String>,
    ret: String,
}

impl Decls {
    /// The declarations among `ast`'s top-level statements: after the
    /// check, each function the code generator lowers is one of them,
    /// clones and instances the monomorphization added included.
    pub fn of(ast: &Ast) -> Decls {
        let mut out: HashMap<String, Option<Face>> = HashMap::new();
        for s in &ast.stmts {
            let Stmt::FnDecl {
                name,
                params,
                return_type,
                ..
            } = s
            else {
                continue;
            };
            let written = |a: &Option<String>| a.clone().unwrap_or_default();
            let face = Face {
                params: params.iter().map(|p| written(&p.type_ann)).collect(),
                ret: written(return_type),
            };
            out.entry(name.clone())
                .and_modify(|f| *f = None)
                .or_insert(Some(face));
        }
        Decls(out)
    }
}

/// A row for each function of `unit` that `kept` says keeps its name;
/// `Err` names one no single declaration states the face of.
pub(crate) fn signatures(
    unit: &Unit,
    kept: &[bool],
    rows: &mut Rows,
) -> Result<Vec<fmt::Signature>, String> {
    let ids = (unit.funcs.iter().enumerate())
        .filter(|(k, _)| kept[*k])
        .map(|(k, (id, _))| (k as u32, *id));
    let init = unit.spec.init_name();
    rows_of(&unit.module, &unit.decls, &init, ids, &mut |t| rows.ty(t))
}

/// The rows of the functions `ids` names, each with its index among
/// the unit's functions; `ty` gives a type spelling's index.
pub(crate) fn rows_of(
    m: &Module,
    decls: &Decls,
    init: &str,
    ids: impl Iterator<Item = (u32, FuncId)>,
    ty: &mut impl FnMut(&str) -> u32,
) -> Result<Vec<fmt::Signature>, String> {
    let mut out = Vec::new();
    for (k, id) in ids {
        let name = m.func_name(id);
        let body = name.strip_prefix("__boxed_").unwrap_or(name);
        let (params, ret) = face(decls, init, body)?;
        let (ssa_params, ssa_ret) = ssa_face(m, id);
        out.push(fmt::Signature {
            func: k,
            params: params.iter().map(|p| ty(p)).collect(),
            ret: ty(ret),
            result_repr: 0,
            ssa_params: ssa_params.iter().map(|t| ty(t)).collect(),
            ssa_ret: ty(&ssa_ret),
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

/// The parameter annotations and the result annotation of the function
/// `name`: an init's (`<init>`, `<init>_<C>`) none and `void`, any
/// other's those its one declaration writes.
fn face<'d>(decls: &'d Decls, init: &str, name: &str) -> Result<(&'d [String], &'d str), String> {
    if name == init || name.strip_prefix(init).is_some_and(|r| r.starts_with('_')) {
        return Ok((&[], "void"));
    }
    match decls.0.get(name) {
        Some(Some(f)) => Ok((&f.params, &f.ret)),
        Some(None) => Err(format!("`{name}`: declared more than once")),
        None => Err(format!("`{name}`: the source states no face for it")),
    }
}
