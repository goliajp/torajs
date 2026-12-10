//! Functions declared to return an object type that return an `any`
//! value.
//!
//! `function f(): Shape { return raw }` with `raw: any` returns what
//! `raw` holds (§10.2.1.12): a dynamic object, an instance of another
//! class, a number. A return slot typed by the annotation reads the
//! value at the layout's offsets, so the value would have to be copied
//! into the layout or rejected, and neither is what the program says.
//! The return is retyped `any` as a scalar one is
//! (`super::retype_returns_any`); the round that checks the program as
//! written still holds the callers to the declared type. Unlike a
//! scalar return, whatever the `any` value traces back to does not
//! matter: a value of the right layout is the only one the slot could
//! read, and nothing at compile time says that it is one. A return of
//! an array literal with such an element (`return [raw]` declared
//! `Map<K, V>[]`) is retyped an array of `any`: the literal proves the
//! array, not its elements.

use std::collections::HashMap;

use super::promise_rets::own_returns;
use crate::ast::{Ast, ExprId, Stmt};
use crate::check::Type;
use crate::check_stmt_let_decl::held_any::store::{Hold, hold_ann, note, store_hold};

/// The functions of a program declared to return an object type, one
/// of the heap types or an array of them (`super::retypable::ObjectTypes`),
/// whether that is an object type, the declared return type where it
/// resolves without the program's own types, and the values they
/// return: what every check round asks again with its own types.
pub(super) struct ObjRets(Vec<Ret>);

type Ret = (String, (bool, Option<Type>), Vec<ExprId>);

impl ObjRets {
    pub(super) fn of(ast: &Ast) -> Self {
        let objects = super::retypable::ObjectTypes::of(ast);
        let mut out = Vec::new();
        crate::ast::walk_stmts(&ast.stmts, &mut |s| {
            if let Stmt::FnDecl {
                name,
                return_type: Some(rt),
                body,
                ..
            } = s
                && objects.ret_held(rt)
            {
                let none = (&HashMap::new(), &HashMap::new());
                let slot = crate::check_type_ann::resolve_type_ann_decl(rt, none.0, &[], none.1);
                out.push((name.clone(), (objects.holds(rt), slot), own_returns(body)));
            }
        });
        ObjRets(out)
    }

    /// Those returning a value `types` types `any`, which the return
    /// holds whole, or an array literal with such an element, which it
    /// holds as an array of `any` (`store_hold`; a return of an object
    /// type holds an `any` value whole even where its type does not
    /// resolve here), each with the annotation its return is spelled
    /// with.
    pub(super) fn found(&self, ast: &Ast, types: &HashMap<ExprId, Type>) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (name, (object, slot), rets) in &self.0 {
            let mut hold = Hold::None;
            for &e in rets {
                let h = match slot {
                    _ if *object && types.get(&e) == Some(&Type::Any) => Hold::Whole,
                    Some(slot) => store_hold(&slot, e, ast, types),
                    None => Hold::None,
                };
                if h != Hold::None {
                    note(&format!("return {name}"), (e, h), ast, types);
                }
                hold = hold.join(h);
            }
            let ann = match slot {
                Some(slot) => hold_ann(slot, hold),
                None => (hold == Hold::Whole).then(crate::ast::type_ann::kw::any),
            };
            out.extend(ann.map(|a| (name.clone(), a)));
        }
        out
    }
}
