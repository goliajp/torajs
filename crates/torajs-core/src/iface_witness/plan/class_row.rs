//! One class's row for an interface: how each face reaches the
//! class's own member, read off its field list and its `__cm_` bodies.

use super::super::{get_face, has_face, set_face};
use super::{Body, Decls, Member, MemberKind, Row};
use crate::ast::Ast;
use crate::check::Nullish;
use std::collections::BTreeMap;

/// How a class's declared members match the interface's.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fit {
    /// every member with the interface's own type
    Exact,
    /// a data member with another type that fits the interface's and
    /// is stored alike: an object, string or array under that type or
    /// nullish (`n: N` under `n: N | null`). Whether the class itself
    /// fits is the checker's structural rules' to say, as for a class
    /// with no row at all. Its get face reads the field; its set face
    /// stores through the instance's dynamic properties, which put a
    /// nullish value into the pointer slot itself.
    Loose,
    /// a loose member stored otherwise than the interface's (a
    /// `number` under `number | string`), so a read at the interface's
    /// own offsets would misread it. Its set face could not put a
    /// value of the interface's type into the field, so a field the
    /// program writes through some receiver other than `this` is held
    /// as `any` instead (`super::super::widen`), and both faces then
    /// reach it as a field.
    Retyped,
}

/// The class's thunk bodies for every face of the interface, how it
/// fits and its retyped data members, or `None` when some required
/// member is missing or does not match.
pub(super) fn class_row(
    ast: &Ast,
    d: &Decls<'_>,
    eq: &crate::ast::vtable_slot::ann_eq::AnnEq<'_>,
    c: &str,
    members: &[Member],
) -> Option<(Row, Fit, Vec<String>)> {
    let fields = d.class_fields[c];
    let field_ann = |k: &str| fields.iter().find(|(n, _)| *n == *k).map(|(_, a)| a);
    let mut row = Vec::new();
    let mut fit = Fit::Exact;
    let mut retyped = Vec::new();
    for (i, m) in members.iter().enumerate() {
        match &m.kind {
            MemberKind::Method { params, ret } => {
                let (body, has, get) = method_faces(ast, d, eq, c, m, (params, ret))?;
                row.push((m.key.clone(), i, body));
                row.push((get_face(&m.key), i, get));
                if m.optional {
                    row.push((has_face(&m.key), i, has));
                }
            }
            MemberKind::Data => {
                let (get, set) = match field_ann(&m.key) {
                    Some(a) if eq.same(a, &m.ann) => (Body::FieldGet, Body::FieldSet),
                    Some(a) if a.trim() == "any" => {
                        fit = fit.max(Fit::Retyped);
                        (Body::FieldGet, Body::FieldSet)
                    }
                    Some(a) if eq.fits(&m.ann, a) => {
                        if eq.nullable_of(&m.ann, a) {
                            fit = fit.max(Fit::Loose);
                        } else {
                            fit = fit.max(Fit::Retyped);
                            retyped.push(m.key.clone());
                        }
                        (Body::FieldGet, Body::DynSet)
                    }
                    Some(_) => return None,
                    None if m.optional && !has_accessor(ast, c, &m.key) => {
                        (Body::DynGet, Body::DynSet)
                    }
                    None => accessor_faces(ast, d, eq, c, m)?,
                };
                row.push((get_face(&m.key), i, get));
                row.push((set_face(&m.key), i, set));
            }
        }
    }
    Some((row, fit, retyped))
}

/// A method member's call, has and get faces on class `c`, or `None`
/// when the class does not answer it with the interface's signature.
fn method_faces(
    ast: &Ast,
    d: &Decls<'_>,
    eq: &crate::ast::vtable_slot::ann_eq::AnnEq<'_>,
    c: &str,
    m: &Member,
    (params, ret): (&[String], &str),
) -> Option<(Body, Body, Body)> {
    let fields = d.class_fields[c];
    let field_ann = |k: &str| fields.iter().find(|(n, _)| *n == *k).map(|(_, a)| a);
    Some(if let Some(cm) = declarer(ast, d, c, &m.key) {
        let call = method_body(ast, d, eq, &cm, params, ret)?;
        let get = match &call {
            Body::Static(_, casts) if casts.iter().any(Option::is_some) => Body::CastGet,
            _ => Body::FieldGet,
        };
        (call, Body::HasTrue, get)
    } else if let Some(a) = field_ann(&m.key) {
        let call = eq
            .same(a, &m.ann)
            .then_some(Body::MemberCall(params.len()))?;
        (call, Body::HasField, Body::FieldGet)
    } else if m.optional {
        (Body::DynCall, Body::HasDyn, Body::DynGet)
    } else {
        return None;
    })
}

/// A row is filled per class, but a subclass instance stands wherever
/// its ancestor does: a class with a descendant that has no row of its
/// own is no witness either.
pub(super) fn drop_unfit_lines(ast: &Ast, rows: &mut BTreeMap<String, Row>) {
    let unfit: Vec<&String> = ast
        .class_parents
        .keys()
        .filter(|c| !rows.contains_key(c.as_str()))
        .collect();
    for c in unfit {
        let mut cur = ast.class_parents.get(c).cloned().flatten();
        let mut hops = ast.class_parents.len();
        while let Some(p) = cur {
            rows.remove(&p);
            let Some(h) = hops.checked_sub(1) else { break };
            hops = h;
            cur = ast.class_parents.get(&p).cloned().flatten();
        }
    }
}

/// The `__cm_` body `c` answers `key` with: its own, or the nearest
/// ancestor's.
fn declarer(ast: &Ast, d: &Decls<'_>, c: &str, key: &str) -> Option<String> {
    let mut cur = Some(c.to_string());
    let mut hops = ast.class_parents.len() + 1;
    while let Some(x) = cur {
        let name = format!("__cm_{x}__{key}");
        if d.fns.contains_key(name.as_str()) {
            return Some(name);
        }
        hops = hops.checked_sub(1)?;
        cur = ast.class_parents.get(&x).cloned().flatten();
    }
    None
}

/// The faces of a data member `c` declares as an accessor whose getter
/// answers the interface's type: the get face reads the member, which
/// runs the getter; the set face writes it through the setter when one
/// takes that type, and through the instance's dynamic properties
/// otherwise, where §10.1.9.2 finds the accessor and its missing
/// setter. `None` when no getter is declared, or its return is not
/// the interface's type as annotated.
fn accessor_faces(
    ast: &Ast,
    d: &Decls<'_>,
    eq: &crate::ast::vtable_slot::ann_eq::AnnEq<'_>,
    c: &str,
    m: &Member,
) -> Option<(Body, Body)> {
    let get = accessor_fn(ast, &ast.accessor_getters, c, &m.key)?;
    let (_, _, ret) = d.fns.get(get.as_str())?;
    if !eq.same(ret.map(str::trim)?, &m.ann) {
        return None;
    }
    let typed_set = accessor_fn(ast, &ast.accessor_setters, c, &m.key)
        .and_then(|s| d.fns.get(s.as_str()).map(|f| f.1))
        .and_then(|ps| ps.get(1)?.type_ann.as_deref())
        .is_some_and(|a| eq.same(a, &m.ann));
    let set = if typed_set {
        Body::FieldSet
    } else {
        Body::DynSet
    };
    Some((Body::FieldGet, set))
}

/// The accessor face `faces` records for `key` on `c` or its nearest
/// ancestor declaring one.
fn accessor_fn(
    ast: &Ast,
    faces: &std::collections::HashMap<(String, crate::ast::PropKey), String>,
    c: &str,
    key: &str,
) -> Option<String> {
    let k = crate::ast::PropKey::from(key);
    let mut cur = Some(c.to_string());
    let mut hops = ast.class_parents.len() + 1;
    while let Some(x) = cur {
        if let Some(f) = faces.get(&(x.clone(), k.clone())) {
            return Some(f.clone());
        }
        hops = hops.checked_sub(1)?;
        cur = ast.class_parents.get(&x).cloned().flatten();
    }
    None
}

/// Whether `c` (or an ancestor) declares `key` as an accessor.
fn has_accessor(ast: &Ast, c: &str, key: &str) -> bool {
    let k = crate::ast::PropKey::from(key);
    let mut cur = Some(c.to_string());
    let mut hops = ast.class_parents.len() + 1;
    while let Some(x) = cur {
        let at = (x.clone(), k.clone());
        if ast.accessor_getters.contains_key(&at) || ast.accessor_setters.contains_key(&at) {
            return true;
        }
        hops -= 1;
        if hops == 0 {
            break;
        }
        cur = ast.class_parents.get(&x).cloned().flatten();
    }
    false
}

/// How a thunk calls the method body `cm`: directly. `None` when its
/// signature does not match the interface's.
fn method_body(
    ast: &Ast,
    d: &Decls<'_>,
    eq: &crate::ast::vtable_slot::ann_eq::AnnEq<'_>,
    cm: &str,
    params: &[String],
    ret: &str,
) -> Option<Body> {
    let (tps, ps, r) = d.fns[cm];
    let own = ps.get(1..)?;
    if !tps.is_empty()
        || own.len() > params.len()
        || own.iter().any(|p| p.is_rest)
        || ast.this_first_argc_fns.contains_key(cm)
    {
        return None;
    }
    // the body's return may admit fewer nullish members than the
    // interface reads; a parameter compares both ways, as TS compares
    // method parameters: one admitting fewer members than the interface
    // passes takes the value cast to its own type, and a value the body
    // does not expect then fails where the body reads it, as in JS
    let wider = |(w, n): (Nullish, Nullish)| w.covers(n);
    let mut casts = Vec::with_capacity(own.len());
    for (p, want) in own.iter().zip(params) {
        let p = p.type_ann.as_deref()?;
        if eq.same(p, want) {
            casts.push(None);
            continue;
        }
        let (mine, theirs) = eq.same_but_members(p, want)?;
        match (mine.covers(theirs), theirs.covers(mine)) {
            (true, _) => casts.push(None),
            (false, true) => casts.push(Some(p.to_string())),
            (false, false) => return None,
        }
    }
    let r = r.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("void");
    let ret_fits = eq.same(r, ret) || eq.same_but_members(ret, r).is_some_and(wider);
    if !(ret == "void" || r == "any" || ret_fits) {
        return None;
    }
    // the row is only ever reached from an instance of exactly this
    // class, and `cm` is the body that class answers with: no override
    // is left to pick
    Some(Body::Static(cm.to_string(), casts))
}
