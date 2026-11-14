//! The text that names an object layout by its structure, the same in
//! every compile: `StructId`, `ArrId` and `SigId` are interner indices
//! that differ from one module to the next, so a nested layout, an
//! array's element type and a signature are spelled out in place.

use std::fmt::Write;

use crate::ast::PropKey;

use super::{ArrLayouts, StructId, Type};

/// The tables the ids inside a layout index.
#[derive(Clone, Copy)]
pub struct ShapeTables<'a> {
    pub structs: &'a [Vec<(PropKey, Type)>],
    pub arrs: &'a ArrLayouts,
    pub sigs: &'a [(Vec<Type>, Type)],
}

/// The text of the layout `sid`: `{name:type,...}` in field order. A
/// layout reached again inside itself is spelled `^k`, `k` levels up.
pub fn shape_text(t: ShapeTables<'_>, sid: StructId) -> String {
    let mut out = String::new();
    layout(t, sid, &mut Vec::new(), &mut out);
    out
}

/// The text of the type `ty`, its layouts, arrays and signatures
/// spelled out as [`shape_text`] spells them.
pub fn type_text(t: ShapeTables<'_>, ty: Type) -> String {
    let mut out = String::new();
    spell(t, ty, &mut Vec::new(), &mut out);
    out
}

fn layout(t: ShapeTables<'_>, sid: StructId, open: &mut Vec<StructId>, out: &mut String) {
    if let Some(up) = open.iter().rev().position(|s| *s == sid) {
        let _ = write!(out, "^{up}");
        return;
    }
    let Some(fields) = t.structs.get(sid.0 as usize) else {
        let _ = write!(out, "?{}", sid.0);
        return;
    };
    open.push(sid);
    out.push('{');
    for (i, (name, ty)) in fields.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let _ = write!(out, "{name:?}:");
        spell(t, *ty, open, out);
    }
    out.push('}');
    open.pop();
}

fn spell(t: ShapeTables<'_>, ty: Type, open: &mut Vec<StructId>, out: &mut String) {
    match ty {
        Type::Obj(s) => layout(t, s, open, out),
        Type::Inline(s) => {
            out.push_str("Inline");
            layout(t, s, open, out);
        }
        Type::Arr(a) => {
            out.push_str("Arr<");
            match t.arrs.get(a.0 as usize) {
                Some(e) => spell(t, *e, open, out),
                None => {
                    let _ = write!(out, "?{}", a.0);
                }
            }
            out.push('>');
        }
        Type::FnSig(s) | Type::Closure(s) => {
            out.push_str(if matches!(ty, Type::FnSig(_)) {
                "Fn("
            } else {
                "Closure("
            });
            match t.sigs.get(s.0 as usize) {
                Some((params, ret)) => {
                    for (i, p) in params.iter().enumerate() {
                        if i > 0 {
                            out.push(',');
                        }
                        spell(t, *p, open, out);
                    }
                    out.push_str(")->");
                    spell(t, *ret, open, out);
                }
                None => {
                    let _ = write!(out, "?{})", s.0);
                }
            }
        }
        other => {
            let _ = write!(out, "{other:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_spelled_out() {
        let mut arrs = ArrLayouts::default();
        let a = arrs.intern(Type::Obj(StructId(0)));
        let structs = vec![
            vec![(PropKey::from("x"), Type::I64)],
            vec![
                (PropKey::from("xs"), Type::Arr(a)),
                (PropKey::from("me"), Type::Obj(StructId(1))),
                (PropKey::from("f"), Type::Closure(crate::ssa::SigId(0))),
            ],
        ];
        let sigs = vec![(vec![Type::F64], Type::Str)];
        let t = ShapeTables {
            structs: &structs,
            arrs: &arrs,
            sigs: &sigs,
        };
        assert_eq!(shape_text(t, StructId(0)), r#"{"x":I64}"#);
        assert_eq!(
            shape_text(t, StructId(1)),
            r#"{"xs":Arr<{"x":I64}>,"me":^0,"f":Closure(F64)->Str}"#
        );
    }
}
