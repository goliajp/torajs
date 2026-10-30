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
//! receiver reads and writes those slots through the any lane, which
//! goes by the class tag of the instance it actually holds.
//!
//! A view is a `Type::ClassRef` of a generic class (`Sub<any>`), seen
//! at that class: the instances it can hold are the minted rows of the
//! class or a subclass whose arguments at the class are the view's or
//! fit it (`InstanceRoots::shared`). A field of the class is read by
//! name through the view when those rows do not all lay it out alike,
//! comparing the layouts their factories allocate; a view no row of its
//! own instance stands for reads every field by name. A call through
//! such a view's vtable slot, whose rows of another population take
//! and answer other registers, dispatches by name. The converse
//! direction is the same rule: a `Box<number>` binding may hold a
//! `Box<any>` instance.
//!
//! Pass 0.5 finds which rows each view holds; the layouts are compared
//! once the factories' signatures exist ([`GenericViews::laid`]).
//!
//! Only a `ClassRef` receiver is a view. A receiver typed as a union of
//! instances (`Box<number> | Box<any>`) is read through the any lane
//! already, and an interface or object type does not take a class
//! instance with methods, so neither can read one instance in
//! another's layout.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use crate::ast::vtable_slot::instance::{Instance, InstanceRoots, lane_free};
use crate::ast::{Ast, ExprId, PropKey};
use crate::check::Type;
use crate::ssa;

/// A view and the rows it may hold.
struct View {
    name: String,
    /// The view's class's fields, in layout order.
    fields: Vec<PropKey>,
    /// Each row it may hold: its index in `rows`, whether it is the
    /// view's own instance, and its population.
    held: Vec<(usize, bool, String)>,
}

/// What pass 0.5 knows of the program's generic instance views.
#[derive(Default)]
pub(crate) struct GenericViews {
    views: Vec<View>,
    /// Each class row whose instances the program can mint.
    pub(crate) rows: Vec<String>,
    laid: OnceCell<Laid>,
}

/// The views' rows compared by layout.
#[derive(Default)]
pub(crate) struct Laid {
    /// Each ambiguous view and the fields it reads by name.
    pub(crate) fields: HashMap<String, HashSet<PropKey>>,
    /// For each view holding instances of two or more populations
    /// (`InstanceRoots::of_row` keys): the populations it holds, and
    /// those it holds an instance of laid out as the view itself.
    holds: Vec<(HashSet<String>, HashSet<String>)>,
}

impl Laid {
    /// Whether no receiver reaches rows of both populations `a` and
    /// `b` through one typed slot call: every view that holds both
    /// holds one of them laid out otherwise, so it dispatches by name,
    /// and a `this` known to be laid out as its view
    /// (`ssa_lower_fn::this_guard`) holds at most one of them.
    pub(crate) fn kept_apart(&self, a: &str, b: &str) -> bool {
        self.holds.iter().all(|(held, alike)| {
            !(held.contains(a) && held.contains(b)) || !(alike.contains(a) && alike.contains(b))
        })
    }
}

type Layout<'a> = Option<&'a [(PropKey, ssa::Type)]>;

impl GenericViews {
    /// Whether no view of the program may hold another instance.
    pub(crate) fn none(&self) -> bool {
        self.views.is_empty()
    }

    /// The class rows a receiver of the view `name` may hold.
    pub(crate) fn held_rows<'s>(&'s self, name: &str) -> impl Iterator<Item = &'s str> {
        let view = self.views.iter().find(|v| v.name == name);
        (view.into_iter().flat_map(|v| &v.held)).map(|(i, ..)| self.rows[*i].as_str())
    }

    /// The method bodies whose `this` is a view that may hold another
    /// instance: their entry check can call the instance's own body by
    /// name and throw what that throws (`ssa_lower_fn::this_guard`).
    pub(crate) fn entered_across(&self, ast: &Ast) -> Vec<String> {
        let views: HashSet<&str> = self.views.iter().map(|v| v.name.as_str()).collect();
        (ast.stmts.iter())
            .filter_map(|s| match s {
                crate::ast::Stmt::FnDecl { name, params, .. } if name.starts_with("__cm_") => {
                    let this = params.first().filter(|p| p.name == "__this")?;
                    views
                        .contains(this.type_ann.as_deref()?)
                        .then(|| name.clone())
                }
                _ => None,
            })
            .collect()
    }

    /// The views compared by the layout each row's instances are
    /// allocated with (`layout_of`, `None` when unknown), computed on
    /// first ask.
    pub(crate) fn laid<'a>(&self, layout_of: impl Fn(&str) -> Layout<'a>) -> &Laid {
        self.laid.get_or_init(|| {
            let rows = self.rows.iter().filter(|_| !self.views.is_empty());
            let layouts: Vec<Layout<'a>> = rows.map(|r| layout_of(r)).collect();
            let mut out = Laid::default();
            for v in &self.views {
                let held: Vec<(Layout<'a>, bool, &String)> = v
                    .held
                    .iter()
                    .map(|(i, own, p)| (layouts[*i], *own, p))
                    .collect();
                let fields = read_by_name(&held, &v.fields);
                let populations: HashSet<String> = held.iter().map(|h| h.2.clone()).collect();
                if populations.len() > 1 {
                    out.holds.push((populations, alike(&held, v.fields.len())));
                }
                if !fields.is_empty() {
                    out.fields.insert(v.name.clone(), fields);
                }
            }
            out
        })
    }
}

pub(crate) fn generic_views(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    p: &super::Pass05,
) -> GenericViews {
    if ast.mono_type_args.is_empty() {
        return GenericViews::default();
    }
    let rows = minted_rows(ast);
    let mut refs: Vec<&String> = expr_types.values().filter_map(class_ref).collect();
    refs.sort();
    refs.dedup();
    // a chain whose rows and views all spell one instance holds one
    let mut spellings: HashMap<String, HashSet<String>> = HashMap::new();
    let mut add = |c: &str, args: &[&str]| {
        let root = chain(ast, c).last().copied().unwrap_or(c).to_string();
        let args: Vec<String> = args.iter().map(|a| lane_free(a)).collect();
        (spellings.entry(root).or_default()).insert(format!("{c}<{}>", args.join("|")));
    };
    for r in &rows {
        let anns = ast.mono_type_args.get(&format!("__new_{r}"));
        let anns: Vec<&str> = anns.into_iter().flatten().map(String::as_str).collect();
        add(chain(ast, r)[0], &anns);
    }
    for n in &refs {
        if let Some((c, args)) = n.strip_suffix('>').and_then(|n| n.split_once('<')) {
            add(c, &crate::check_type_ann::split_top_pipe(args));
        }
    }
    let mixed = |n: &str| {
        let c = n.split_once('<').map_or(n, |(c, _)| c);
        let root = chain(ast, c).last().copied().unwrap_or(c);
        spellings.get(root).is_some_and(|s| s.len() > 1)
    };
    refs.retain(|n| n.contains('<') && mixed(n));
    let roots = InstanceRoots::new(ast);
    let mut out = GenericViews::default();
    for n in refs {
        let Some(view) = roots.view(n) else {
            continue;
        };
        let Some(decl) = p.generic_struct_decls.get(view.root()) else {
            continue;
        };
        let held = holds(&roots, &view, &rows);
        if held.iter().all(|h| h.1) {
            continue;
        }
        out.views.push(View {
            name: n.clone(),
            fields: decl.1.iter().map(|(k, _)| k.clone()).collect(),
            held,
        });
    }
    out.rows = rows;
    out
}

/// The class rows whose instances the program can mint: each class
/// that takes no type arguments, and each instance a generic class's
/// factory was minted for (`Box$$_f64`).
fn minted_rows(ast: &Ast) -> Vec<String> {
    let plain = (ast.class_parents.keys())
        .filter(|c| (ast.class_type_params.get(*c)).is_none_or(Vec::is_empty));
    let mut rows: Vec<String> = plain.cloned().collect();
    rows.extend(
        (ast.mono_type_args.keys())
            .filter_map(|m| m.strip_prefix("__new_"))
            .filter(|r| r.contains("$$"))
            .map(str::to_string),
    );
    rows.sort();
    rows
}

/// The rows a receiver of `view` may hold.
fn holds(
    roots: &InstanceRoots<'_>,
    view: &Instance,
    rows: &[String],
) -> Vec<(usize, bool, String)> {
    (rows.iter().enumerate())
        .filter(|(_, row)| chain(roots.ast(), row).contains(&view.root()))
        .filter_map(|(i, row)| {
            let at = roots.row_at(row, view.root())?;
            let own = at.key == view.key;
            (own || roots.shared(view, &at)).then(|| (i, own, roots.of_row(row).key))
        })
        .collect()
}

/// The view's fields (in layout order) that its rows do not all lay
/// out alike; every one when no row of the view's own instance says
/// how the view itself lays them out.
fn read_by_name(held: &[(Layout<'_>, bool, &String)], names: &[PropKey]) -> HashSet<PropKey> {
    let own = held.iter().any(|h| h.1);
    let slot = |h: &(Layout<'_>, bool, &String), i: usize| {
        (h.0.and_then(|l| l.get(i)))
            .filter(|(k, _)| *k == names[i])
            .map(|(_, ty)| *ty)
    };
    (0..names.len())
        .filter(|&i| {
            let first = slot(&held[0], i);
            !own || first.is_none() || held.iter().any(|h| slot(h, i) != first)
        })
        .map(|i| names[i].clone())
        .collect()
}

/// The populations of the rows laid out, over the view's `n` fields,
/// as a row of the view's own instance; every population when no such
/// row is minted.
fn alike<'a>(held: &[(Layout<'a>, bool, &String)], n: usize) -> HashSet<String> {
    let head = |h: &(Layout<'a>, bool, &String)| -> Layout<'a> { h.0.and_then(|l| l.get(..n)) };
    let own: Vec<_> = held.iter().filter(|h| h.1).filter_map(head).collect();
    (held.iter())
        .filter(|h| own.is_empty() || head(h).is_some_and(|p| own.contains(&p)))
        .map(|h| h.2.clone())
        .collect()
}

/// The classes of the row `row`'s chain, its own first.
fn chain<'a>(ast: &'a Ast, row: &'a str) -> Vec<&'a str> {
    let mut cur = row.split_once("$$").map_or(row, |(b, _)| b);
    let mut out = vec![cur];
    for _ in 0..ast.class_parents.len() {
        let Some(Some(p)) = ast.class_parents.get(cur) else {
            break;
        };
        cur = p;
        out.push(cur);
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
