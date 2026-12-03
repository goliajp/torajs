//! The array method calls that store their arguments into an array:
//! called on it (`a.push(v)`), or borrowed from `Array.prototype` and
//! run on it as the `this` value: `Array.prototype.push.call(a, v)`
//! (§20.2.3.3), `[].push.apply(a, [v])` (§20.2.3.1),
//! `Reflect.apply(Array.prototype.push, a, [v])` (§28.1.1), and the
//! same through a binding that holds the borrowed method
//! (`const push = Array.prototype.push; push.call(a, v)`).

use std::collections::{HashMap, HashSet};

use super::super::scope;
use crate::ast::{Ast, Expr, ExprId};

/// What an element store hands its array, borrowed from the store.
#[derive(Clone, Copy)]
pub(super) enum Items<'a> {
    /// The values as written (each element of one that is a spread).
    Args(&'a [ExprId]),
    /// Each element of an argument list `apply` takes as a value
    /// (`[].push.apply(a, xs)`), whose positions are not written out.
    Each(ExprId),
}

/// One of [`Items`].
#[derive(Clone, Copy)]
pub(super) enum Item {
    Value(ExprId),
    Each(ExprId),
}

impl<'a> Items<'a> {
    pub(super) fn iter(self) -> impl Iterator<Item = Item> + 'a {
        let (args, each) = match self {
            Items::Args(args) => (args, None),
            Items::Each(list) => (&[][..], Some(Item::Each(list))),
        };
        args.iter().map(|a| Item::Value(*a)).chain(each)
    }
}

/// An element store as written: the array it names and how it names
/// what it hands that array, read only once the array is one a store
/// can widen ([`Store::items`]).
pub(super) struct Store<'a> {
    pub(super) recv: ExprId,
    how: How<'a>,
}

enum How<'a> {
    /// `a[i] = v`.
    Value(&'a [ExprId]),
    /// `a.m(args)` with `m` an element-storing method.
    Own(&'a str, &'a [ExprId]),
    /// `f.call(a, args)`, or with `apply` `f.apply(a, list)` and
    /// `Reflect.apply(f, a, list)`: `f` may name no such method.
    Borrowed {
        f: ExprId,
        apply: bool,
        rest: &'a [ExprId],
    },
}

impl<'a> Store<'a> {
    /// `a[i] = v`.
    pub(super) fn index(obj: ExprId, value: &'a ExprId) -> Self {
        let how = How::Value(std::slice::from_ref(value));
        Store { recv: obj, how }
    }

    /// What the store hands its array; `None` when the method a
    /// borrowed call runs stores nothing.
    pub(super) fn items(&self, ast: &'a Ast, uses: &mut Uses<'_>) -> Option<Items<'a>> {
        match self.how {
            How::Value(value) => Some(Items::Args(value)),
            How::Own(m, args) => Some(listed(ast, m, args)),
            How::Borrowed { f, apply, rest } => {
                let m = method(ast, f, uses)?;
                Some(match apply {
                    true => applied(ast, m, rest.first().copied()),
                    false => listed(ast, m, rest),
                })
            }
        }
    }
}

/// The declarations each name read resolves to ([`scope::bindings`]),
/// and the values assigned to each declaration by name, both walked
/// only when a borrowed method is called through a name and the
/// program reads a borrowed element-storing method somewhere.
pub(super) struct Uses<'a> {
    ast: &'a Ast,
    borrowed: Option<bool>,
    map: Option<Bindings>,
    assigned: Option<HashMap<ExprId, Vec<ExprId>>>,
}

type Bindings = HashMap<ExprId, HashSet<ExprId>>;

impl<'a> Uses<'a> {
    pub(super) fn new(ast: &'a Ast) -> Self {
        Uses {
            ast,
            borrowed: None,
            map: None,
            assigned: None,
        }
    }

    /// Whether any expression reads a borrowed element-storing method;
    /// without one no binding holds such a method.
    fn any_borrowed(&mut self) -> bool {
        let ast = self.ast;
        *(self.borrowed).get_or_insert_with(|| ast.exprs.iter().any(|x| borrowed(ast, x).is_some()))
    }

    fn sources(&mut self) -> (&Bindings, &HashMap<ExprId, Vec<ExprId>>) {
        let ast = self.ast;
        let map = self.map.get_or_insert_with(|| scope::bindings(ast));
        let assigned = self.assigned.get_or_insert_with(|| {
            let mut out: HashMap<ExprId, Vec<ExprId>> = HashMap::new();
            for x in &ast.exprs {
                if let Expr::Assign { target, value } = x
                    && let Some(ds) = map.get(target)
                {
                    for d in ds {
                        out.entry(*d).or_default().push(*value);
                    }
                }
            }
            out
        });
        (map, assigned)
    }

    pub(super) fn into_map(self) -> Bindings {
        self.map.unwrap_or_else(|| scope::bindings(self.ast))
    }
}

/// The element store the call `callee(args)` may be, as written.
pub(super) fn store_call<'a>(
    ast: &'a Ast,
    callee: ExprId,
    args: &'a [ExprId],
) -> Option<Store<'a>> {
    let Expr::Member { obj, name } = ast.get_expr(callee) else {
        return None;
    };
    if name == "apply" && matches!(ast.get_expr(*obj), Expr::Ident(r) if r == "Reflect") {
        let [f, recv, rest @ ..] = args else {
            return None;
        };
        let how = How::Borrowed {
            f: *f,
            apply: true,
            rest,
        };
        return Some(Store { recv: *recv, how });
    }
    if matches!(name.as_str(), "call" | "apply") {
        let (recv, rest) = args.split_first()?;
        let how = How::Borrowed {
            f: *obj,
            apply: name == "apply",
            rest,
        };
        return Some(Store { recv: *recv, how });
    }
    let how = How::Own(name, args);
    stores(name).then_some(Store { recv: *obj, how })
}

fn stores(m: &str) -> bool {
    matches!(m, "push" | "unshift" | "splice" | "fill")
}

/// The arguments the array method `m` stores into its array. A spread
/// among them hides which position each value lands in, so every
/// argument counts then.
fn listed<'a>(ast: &Ast, m: &str, args: &'a [ExprId]) -> Items<'a> {
    let spread = || (args.iter()).any(|a| matches!(ast.get_expr(*a), Expr::Spread { .. }));
    Items::Args(match m {
        "push" | "unshift" => args,
        "splice" | "fill" if spread() => args,
        "splice" => args.get(2..).unwrap_or(&[]),
        "fill" => args.get(..1).unwrap_or(&[]),
        _ => &[],
    })
}

/// What `apply` hands the method `m` from its argument list `list`
/// (§7.3.18 CreateListFromArrayLike): the elements of an array
/// literal, none for an absent / `null` / `undefined` list (§20.2.3.1
/// step 3), else each element of the list.
fn applied<'a>(ast: &'a Ast, m: &str, list: Option<ExprId>) -> Items<'a> {
    let Some(list) = list else {
        return Items::Args(&[]);
    };
    match ast.get_expr(list) {
        Expr::Array(els) => listed(ast, m, els),
        Expr::Null => Items::Args(&[]),
        Expr::Ident(u) if u == "undefined" => Items::Args(&[]),
        _ => Items::Each(list),
    }
}

/// The element-storing method `e` reads: `Array.prototype.m` or
/// `[].m`, or a binding one of those is stored into. A binding that is
/// also handed another value may hold any function by the time it is
/// called, so every argument counts as stored then (`push`).
fn method<'a>(ast: &'a Ast, e: ExprId, uses: &mut Uses<'_>) -> Option<&'a str> {
    if !matches!(ast.get_expr(e), Expr::Ident(_) | Expr::UndefSlot(_)) {
        return borrowed(ast, ast.get_expr(e));
    }
    if !uses.any_borrowed() {
        return None;
    }
    let (map, assigned) = uses.sources();
    let decls = map.get(&e)?;
    let values = decls.iter().filter_map(|d| assigned.get(d)).flatten();
    let (mut found, mut mixed) = (None, false);
    for s in decls.iter().chain(values) {
        match (borrowed(ast, ast.get_expr(*s)), found) {
            (None, _) => mixed = true,
            (Some(n), None) => found = Some(n),
            (Some(n), Some(f)) => mixed |= n != f,
        }
    }
    found.map(|n| if mixed { "push" } else { n })
}

/// The method `m` when `x` reads `Array.prototype.m` or `[].m` and `m`
/// stores its arguments into the array it runs on.
fn borrowed<'a>(ast: &'a Ast, x: &'a Expr) -> Option<&'a str> {
    let Expr::Member { obj, name } = x else {
        return None;
    };
    let proto = match ast.get_expr(*obj) {
        Expr::Array(_) => true,
        Expr::Member { obj, name: p } => {
            p == "prototype" && matches!(ast.get_expr(*obj), Expr::Ident(a) if a == "Array")
        }
        _ => false,
    };
    (proto && stores(name)).then_some(name.as_str())
}
