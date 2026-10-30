//! The generic class instance types whose receivers may hold an
//! instance laid out differently.
//!
//! Each instance of a generic class has its own layout: `Box<number>`
//! keeps `v` as a float and `Box<any>` as a boxed value. TS
//! instantiations are covariant and `any` takes every argument, so a
//! `Box<any>` binding may hold a `Box<number>` instance — the same
//! object, not a copy, so no conversion at the assignment can help. A
//! typed read through that binding loads the slot in the binding's own
//! layout and decodes the float's bits as a boxed value. Such a
//! receiver reads and writes its `any` slots through the any lane,
//! which goes by the class tag of the instance it actually holds.
//!
//! A view is ambiguous when some instance the program mints (a class
//! row or a generic factory instance) is another population a receiver
//! of the view can hold (`InstanceRoots::shared`) and lays an argument
//! out differently (`InstanceRoots::laid_apart`). Its fields that sit
//! in another repr in such an instance read and write through the any
//! lane; a call through its vtable slot, whose rows of the other
//! population take and answer other registers, dispatches by name.
//! The converse direction is the same rule: a `Box<number>` binding
//! may hold a `Box<any>` instance.

use std::collections::{HashMap, HashSet};

use crate::ast::vtable_slot::instance::{Instance, InstanceRoots, repr};
use crate::ast::{Ast, ExprId, PropKey};
use crate::check::Type;

/// Each ambiguous view (a `Type::ClassRef` name some expression of the
/// program has) and the fields it reads in another repr than an
/// instance it may hold lays them out in.
pub(crate) fn ambiguous_views(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
) -> HashMap<String, HashSet<PropKey>> {
    if ast.mono_type_args.is_empty() {
        return HashMap::new();
    }
    let roots = InstanceRoots::new(ast);
    let rows = ast.class_parents.keys().cloned().chain(
        ast.mono_type_args
            .keys()
            .filter_map(|m| m.strip_prefix("__new_"))
            .filter(|r| r.contains("$$"))
            .map(str::to_string),
    );
    let mut minted: HashMap<String, (Instance, Vec<(PropKey, Type)>)> = HashMap::new();
    for row in rows {
        let i = roots.of_row(&row);
        if minted.contains_key(&i.key) {
            continue;
        }
        if let Some(f) = roots.fields(&i) {
            minted.insert(i.key.clone(), (i, f));
        }
    }
    let refs: HashSet<&String> = expr_types.values().filter_map(class_ref).collect();
    let mut out = HashMap::new();
    for n in refs {
        let view = roots.of_ref(n);
        let Some(own) = roots.fields(&view) else {
            continue;
        };
        let mut apart = minted
            .values()
            .filter(|(i, _)| roots.shared(&view, i) && roots.laid_apart(&view, i))
            .peekable();
        if apart.peek().is_none() {
            continue;
        }
        let fields: HashSet<PropKey> = apart
            .flat_map(|(_, f)| {
                own.iter()
                    .zip(f)
                    .filter(|((_, a), (_, b))| repr(a) != repr(b))
                    .map(|((name, _), _)| name.clone())
            })
            .collect();
        out.insert(n.clone(), fields);
    }
    out
}

/// The class a receiver of type `t` is a view of.
pub(crate) fn class_ref(t: &Type) -> Option<&String> {
    match t {
        Type::ClassRef(n) => Some(n),
        Type::Nullable(t) => class_ref(t),
        _ => None,
    }
}
