//! The signature rows of a unit: one per function a program calls by
//! name (an entry, or a boxed adapter of one), so the program's link
//! can check that its declaration of the function is the unit's.
//!
//! The SSA spellings are what the link compares: the parameter and
//! result types the code generator compiled the function for, spelled
//! the same in every compile (`ssa::type_text`). The annotations are
//! the source's: the parameters of the class constructor, method or
//! function the entry lowers, an init's none.

use torajs_core::ast::{AccessorKind, ClassMethod, Param, Stmt, substitute_in_ann};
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
    let ids = (unit.funcs.iter().enumerate())
        .filter(|(k, _)| kept[*k])
        .map(|(k, (id, _))| (k as u32, *id));
    let init = unit.spec.init_name();
    rows_of(&unit.module, &unit.surface, &init, ids, &mut |t| rows.ty(t))
}

/// The rows of the functions `ids` names, each with its index among
/// the unit's functions; `ty` gives a type spelling's index.
pub(crate) fn rows_of(
    m: &Module,
    surface: &Surface,
    init: &str,
    ids: impl Iterator<Item = (u32, FuncId)>,
    ty: &mut impl FnMut(&str) -> u32,
) -> Result<Vec<fmt::Signature>, String> {
    let mut out = Vec::new();
    for (k, id) in ids {
        let name = m.func_name(id);
        let body = name.strip_prefix("__boxed_").unwrap_or(name);
        let (params, ret) = face(surface, init, body)?;
        let (ssa_params, ssa_ret) = ssa_face(m, id);
        out.push(fmt::Signature {
            func: k,
            params: params.iter().map(|p| ty(p)).collect(),
            ret: ty(&ret),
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

/// The source parameter annotations and the result annotation of the
/// entry `name`: a class's constructor (`__new_<C>`, `__cm_<C>__ctor`),
/// a static or instance method or accessor (`__sm_<C>__<m>`,
/// `__cm_<C>__<m>`, `<m>` ending `_get` / `_set` for an accessor), a
/// method's any twin (`__cmany_<C>__<m>`, `__smany_<C>__<m>`), an init
/// (`<init>`, `<init>_<C>`), or an exported function. An instance of a
/// generic one (`<name>$$<suffix>`) states the face of the generic one
/// with the instance's type arguments in place of its type parameters.
/// `Err` names an entry the source states no face for, or whose suffix
/// names no type arguments of it.
fn face(surface: &Surface, init: &str, name: &str) -> Result<(Vec<String>, String), String> {
    let (base, suffix) = match name.split_once("$$") {
        Some((b, s)) => (b, Some(s)),
        None => (name, None),
    };
    let f = generic_face(surface, init, base)
        .ok_or_else(|| format!("`{name}`: the source states no face for it"))?;
    let Some(suffix) = suffix else {
        return Ok((f.params, f.ret));
    };
    let n = f.type_params.len();
    let args = instance_args(suffix, n)
        .ok_or_else(|| format!("`{name}`: `$${suffix}` names no {n} type arguments of `{base}`"))?;
    let subst: Vec<(String, String)> = f.type_params.into_iter().zip(args).collect();
    let put = |a: &str| substitute_in_ann(a, &subst);
    Ok((f.params.iter().map(|p| put(p)).collect(), put(&f.ret)))
}

/// The type arguments an instance suffix names, one for each of `n`
/// type parameters: `anywv` makes every one `any`, `_<a>_<b>` names
/// each. An argument is read only as one plain name: any other (`T[]`,
/// `Box<T>`, a name holding `_`) mangles to more pieces than there are
/// parameters, so it is never misread as a list of other arguments.
fn instance_args(suffix: &str, n: usize) -> Option<Vec<String>> {
    if suffix == "anywv" {
        return Some(vec!["any".to_string(); n]);
    }
    let args: Vec<String> = (suffix.strip_prefix('_')?.split('_'))
        .map(str::to_string)
        .collect();
    let plain = |a: &String| {
        a.starts_with(|c: char| c.is_ascii_alphabetic())
            && a.chars().all(|c| c.is_ascii_alphanumeric())
    };
    (args.len() == n && args.iter().all(plain)).then_some(args)
}

/// A face as the source states it: the parameter and result
/// annotations, and the type parameters they may name.
struct GenericFace {
    params: Vec<String>,
    ret: String,
    type_params: Vec<String>,
}

fn generic_face(surface: &Surface, init: &str, name: &str) -> Option<GenericFace> {
    let ann = |p: &Param| p.type_ann.clone().unwrap_or_else(|| "any".into());
    if name == init || name.strip_prefix(init).is_some_and(|r| r.starts_with('_')) {
        return Some(GenericFace {
            params: Vec::new(),
            ret: "void".to_string(),
            type_params: Vec::new(),
        });
    }
    let twin = (name.strip_prefix("__cmany_").map(|r| format!("__cm_{r}")))
        .or_else(|| name.strip_prefix("__smany_").map(|r| format!("__sm_{r}")));
    if let Some(of) = twin {
        // a twin's face is never its method's: every parameter of the
        // twin is `any` (a rest one `any[]`) and its result `any`, so
        // it states its own rather than the method's annotations
        let (params, _, type_params) = member(surface, &of)?;
        let any = |p: &Param| if p.is_rest { "any[]" } else { "any" };
        return Some(GenericFace {
            params: params.iter().map(|p| any(p).to_string()).collect(),
            ret: "any".into(),
            type_params,
        });
    }
    if let Some((params, ret, type_params)) = ctor(surface, name).or_else(|| member(surface, name))
    {
        return Some(GenericFace {
            params: params.iter().map(ann).collect(),
            ret,
            type_params,
        });
    }
    surface.exports.iter().find_map(|e| match e {
        crate::surface::Exported::Function(Stmt::FnDecl {
            name: n,
            type_params,
            params,
            return_type,
            ..
        }) if n == name => Some(GenericFace {
            params: params.iter().map(ann).collect(),
            ret: return_type.clone()?,
            type_params: type_params.clone(),
        }),
        _ => None,
    })
}

/// The constructor `__new_<C>` or `__cm_<C>__ctor` lowers, with the
/// class's type parameters; the factory returns `C`, or `C<T, …>`.
fn ctor<'s>(surface: &'s Surface, name: &str) -> Option<(&'s [Param], String, Vec<String>)> {
    surface.classes().find_map(|s| {
        let Stmt::ClassDecl {
            name: c,
            ctor,
            type_params,
            ..
        } = s
        else {
            return None;
        };
        let ret = if name == format!("__new_{c}") {
            match type_params.is_empty() {
                true => c.clone(),
                false => format!("{c}<{}>", type_params.join(", ")),
            }
        } else if name == format!("__cm_{c}__ctor") {
            "void".to_string()
        } else {
            return None;
        };
        let params = ctor.as_ref().map_or(&[][..], |k| &k.params);
        Some((params, ret, type_params.clone()))
    })
}

/// The method or accessor `__sm_<C>__<m>` or `__cm_<C>__<m>` lowers:
/// a plain method named `<m>`, else, for `<m>` ending `_get` or `_set`,
/// the getter (no parameter) or setter (returning `void`) of the stem.
/// Its type parameters are the class's followed by its own.
fn member<'s>(surface: &'s Surface, name: &str) -> Option<(&'s [Param], String, Vec<String>)> {
    for s in surface.classes() {
        let Stmt::ClassDecl {
            name: c,
            type_params,
            methods,
            static_methods,
            ..
        } = s
        else {
            continue;
        };
        let (list, member) = match (
            name.strip_prefix(&format!("__sm_{c}__")),
            name.strip_prefix(&format!("__cm_{c}__")),
        ) {
            (Some(m), _) => (static_methods, m),
            (_, Some(m)) => (methods, m),
            _ => continue,
        };
        let named = |key: &str, kind: Option<AccessorKind>| {
            (list.iter()).find(|x: &&ClassMethod| x.name.lossy() == key && x.accessor_kind == kind)
        };
        let ret = |x: &ClassMethod| x.return_type.clone().unwrap_or_else(|| "any".into());
        let tps = |x: &ClassMethod| type_params.iter().chain(&x.type_params).cloned().collect();
        if let Some(x) = named(member, None) {
            return Some((&x.params, ret(x), tps(x)));
        }
        if let Some(x) = member
            .strip_suffix("_get")
            .and_then(|p| named(p, Some(AccessorKind::Getter)))
        {
            return Some((&[][..], ret(x), tps(x)));
        }
        let x = member
            .strip_suffix("_set")
            .and_then(|p| named(p, Some(AccessorKind::Setter)))?;
        return Some((&x.params, "void".to_string(), tps(x)));
    }
    None
}
