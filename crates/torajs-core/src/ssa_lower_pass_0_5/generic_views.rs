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
    /// The methods the view's class declares or inherits.
    methods: Vec<String>,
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

/// The views' rows compared by layout and by their methods'
/// signatures.
#[derive(Default)]
pub(crate) struct Laid {
    /// Each ambiguous view and the fields it reads by name: a view
    /// whose rows lay some field out otherwise, or that holds instances
    /// of two or more populations (`InstanceRoots::of_row` keys), whose
    /// slot calls may then go by name with no field read so
    /// (`by_name::applies`).
    pub(crate) fields: HashMap<String, HashSet<PropKey>>,
    /// For each view holding instances of two or more populations:
    /// the populations it holds, and those it holds an instance of
    /// laid out as the view itself.
    holds: Vec<(HashSet<String>, HashSet<String>)>,
    /// For each view, the rows it holds laid out as one of the view's
    /// own rows, whose methods take or answer other types.
    sig_apart: HashMap<String, HashSet<String>>,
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

    /// Whether the view `view` holds the row `row` laid out as the
    /// view itself, but with methods of other signatures.
    pub(crate) fn sig_apart(&self, view: &str, row: &str) -> bool {
        (self.sig_apart.get(view)).is_some_and(|r| r.contains(row))
    }
}

type Layout<'a> = Option<&'a [(PropKey, ssa::Type)]>;
/// A row's methods' signatures past the receiver, in the view's
/// method order (`None` where the row has no body for one).
type Sigs = Vec<Option<Vec<ssa::Type>>>;
/// One row a view holds: its layout, whether it is the view's own
/// instance, its population and its methods' signatures.
type Held<'a, 'v> = (Layout<'a>, bool, &'v String, Sigs);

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

    /// The functions whose own frame reads, writes or calls a member of
    /// a view: the access may go by name, and the checked cast that
    /// brings its answer back throws a TypeError for a value the view's
    /// type cannot hold, whatever the body it reaches.
    fn view_sites(&self, ast: &Ast, expr_types: &HashMap<ExprId, Type>) -> Vec<String> {
        use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
        let views: HashSet<&str> = self.views.iter().map(|v| v.name.as_str()).collect();
        let on_view = |e: ExprId| match ast.get_expr(e) {
            crate::ast::Expr::Member { obj, .. } | crate::ast::Expr::OptChain { obj, .. } => {
                (expr_types.get(obj).and_then(class_ref))
                    .is_some_and(|n| views.contains(n.as_str()))
            }
            _ => false,
        };
        let mut out = Vec::new();
        for s in &ast.stmts {
            let crate::ast::Stmt::FnDecl { name, body, .. } = s else {
                continue;
            };
            let mut todo: Vec<ExprId> = Vec::new();
            for st in body {
                visit_stmt_exprs(st, &mut |e| todo.push(e));
            }
            let mut hit = false;
            while let Some(e) = todo.pop() {
                if on_view(e) {
                    hit = true;
                    break;
                }
                visit_expr_children(ast, e, &mut |c| todo.push(c));
            }
            if hit {
                out.push(name.clone());
            }
        }
        out
    }

    /// The program's may-throw facts (`ast_throw_info`), with every
    /// [`Self::entered_across`] body and every [`Self::view_sites`]
    /// function seeding the fixed point: a caller of one, and its
    /// callers, check for what its by-name access throws.
    pub(crate) fn may_throw_fns(
        &self,
        ast: &Ast,
        expr_types: &HashMap<ExprId, Type>,
        widths: &crate::num_width::WidthTable,
        names: (&super::live_field_census::Live, bool),
    ) -> crate::ast_throw_info_fixpoint::ThrowFacts {
        let mut entered = self.entered_across(ast);
        if !self.views.is_empty() {
            entered.extend(self.view_sites(ast, expr_types));
        }
        crate::ast_throw_info::compute_may_throw_fns(ast, expr_types, widths, (names, &entered))
    }

    /// The views compared by the layout each row's instances are
    /// allocated with (`layout_of`, `None` when unknown) and by the
    /// signature past the receiver of each row's body for a method
    /// (`sig_of`), computed on first ask.
    pub(crate) fn laid<'a>(
        &self,
        layout_of: impl Fn(&str) -> Layout<'a>,
        sig_of: impl Fn(&str, &str) -> Option<Vec<ssa::Type>>,
    ) -> &Laid {
        self.laid.get_or_init(|| {
            let rows = self.rows.iter().filter(|_| !self.views.is_empty());
            let layouts: Vec<Layout<'a>> = rows.map(|r| layout_of(r)).collect();
            let mut out = Laid::default();
            for v in &self.views {
                let sigs = |r: &str| v.methods.iter().map(|m| sig_of(r, m)).collect();
                let held: Vec<Held<'a, '_>> = (v.held.iter())
                    .map(|(i, own, p)| (layouts[*i], *own, p, sigs(&self.rows[*i])))
                    .collect();
                let fields = read_by_name(&held, &v.fields);
                let populations: HashSet<String> = held.iter().map(|h| h.2.clone()).collect();
                let n = v.fields.len();
                let apart = (v.held.iter().zip(&held))
                    .filter(|(_, h)| !h.1 && signed_apart(&held, h, n))
                    .map(|((i, ..), _)| self.rows[*i].clone());
                out.sig_apart.insert(v.name.clone(), apart.collect());
                if populations.len() > 1 || !fields.is_empty() {
                    out.fields.insert(v.name.clone(), fields);
                }
                if populations.len() > 1 {
                    out.holds.push((populations, alike(&held, n)));
                }
            }
            out
        })
    }
}

/// The program's views and the rows each may hold.
pub(crate) fn generic_views(ast: &Ast, expr_types: &HashMap<ExprId, Type>) -> GenericViews {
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
        let Some(fields) = generic_fields(ast, view.root()) else {
            continue;
        };
        let held = holds(&roots, &view, &rows);
        if held.iter().all(|h| h.1) {
            continue;
        }
        out.views.push(View {
            name: n.clone(),
            fields: fields.iter().map(|(k, _)| k.clone()).collect(),
            methods: methods(ast, view.root()),
            held,
        });
    }
    out.rows = rows;
    out
}

/// The methods the class `c` declares or inherits, by the bodies
/// (`__cm_<C>__<m>`) its chain's classes declare.
fn methods(ast: &Ast, c: &str) -> Vec<String> {
    let prefixes: Vec<String> = (chain(ast, c).iter())
        .map(|c| format!("__cm_{c}__"))
        .collect();
    let mut out: Vec<String> = (ast.stmts.iter())
        .filter_map(|s| match s {
            crate::ast::Stmt::FnDecl { name, .. } => {
                Some(name.split_once("$$").map_or(&**name, |p| p.0))
            }
            _ => None,
        })
        .filter_map(|b| prefixes.iter().find_map(|p| b.strip_prefix(p.as_str())))
        .filter(|m| *m != "ctor")
        .map(str::to_string)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The fields, in layout order, of the generic class `c`'s declaration.
fn generic_fields<'a>(ast: &'a Ast, c: &str) -> Option<&'a [(PropKey, String)]> {
    ast.stmts.iter().find_map(|s| match s {
        crate::ast::Stmt::TypeDecl {
            name,
            type_params,
            fields,
        } if name == c && !type_params.is_empty() => Some(fields.as_slice()),
        _ => None,
    })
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
fn read_by_name(held: &[Held<'_, '_>], names: &[PropKey]) -> HashSet<PropKey> {
    let own = held.iter().any(|h| h.1);
    let slot = |h: &Held<'_, '_>, i: usize| {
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
/// as a row of the view's own instance, with methods of the same
/// signatures; every population when no such row is minted.
fn alike(held: &[Held<'_, '_>], n: usize) -> HashSet<String> {
    let own = held.iter().any(|h| h.1 && head(h, n).is_some());
    (held.iter())
        .filter(|h| !own || own_like(held, h, n, true))
        .map(|h| h.2.clone())
        .collect()
}

/// The row `h`'s layout over the view's `n` fields.
fn head<'a>(h: &Held<'a, '_>, n: usize) -> Layout<'a> {
    h.0.and_then(|l| l.get(..n))
}

/// Whether the row `h` is laid out, over the view's `n` fields, as one
/// of the view's own rows, and (when `signed`) answers the same
/// signatures wherever that row has a body.
fn own_like(held: &[Held<'_, '_>], h: &Held<'_, '_>, n: usize, signed: bool) -> bool {
    let same = |o: &Held<'_, '_>| (o.3.iter().zip(&h.3)).all(|(a, b)| a.is_none() || a == b);
    (held.iter().filter(|o| o.1))
        .any(|o| head(h, n).is_some() && head(o, n) == head(h, n) && (!signed || same(o)))
}

/// Whether the row `h` is laid out as one of the view's own rows and
/// is told apart from them only by its methods' signatures.
fn signed_apart(held: &[Held<'_, '_>], h: &Held<'_, '_>, n: usize) -> bool {
    own_like(held, h, n, false) && !own_like(held, h, n, true)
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
