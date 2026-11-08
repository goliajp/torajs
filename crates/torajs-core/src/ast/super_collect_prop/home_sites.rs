//! SuperProperty sites rewritten against a home object the desugar
//! names itself: an object literal's home binding, or the home of a
//! class generator method whose body left the class before the class
//! pass could see it (hoisted at parse time).
//!
//! Every site becomes one receiver-aware kernel off
//! `Object.getPrototypeOf(<home>)`, minted fresh per site because
//! §13.3.7 GetSuperBase re-reads the prototype on every access. The
//! kernel call's lowering evaluates the key expression before that base
//! (§13.3.7.1 evaluates Expression, then MakeSuperPropertyReference
//! reads the base), and the kernel runs ToPropertyKey after both.
//!
//! Left alone (the marker stays, so the checker rejects it by name):
//! `super.m?.()` / `super[k]?.()`.

pub(crate) use super::super::stmt::{GEN_HOME_MARKER, GEN_HOME_PARAM};
use super::super::{Ast, Expr, ExprId, GEN_RECV_PARAM, Param, Stmt};
use super::{
    SuperPropSite, SuperPropSites, collect_superprop_in_params, collect_superprop_in_stmt,
    delete_operands,
};

/// The binding that holds the home object.
pub(crate) struct Home<'a>(pub(crate) &'a str);

/// How a site's receiver (the method's `this`) is spelled.
pub(crate) enum Recv<'a> {
    This,
    /// `this` in a static member of the named class, recorded as such
    /// (`Ast::static_this_sites`) like the parser records the one a
    /// static body writes.
    StaticThis(&'a str),
    Ident(&'a str),
}

/// The super sites of one or more method bodies sharing a home.
#[derive(Default)]
pub(crate) struct HomeSites {
    prop: SuperPropSites,
    /// `super.m(args)` — the parser's `__supercall__<m>` call marker.
    supercalls: Vec<ExprId>,
    /// A nested literal-with-method: its markers belong to its own
    /// home and the walk cannot tell them apart.
    pub(crate) nested_home: bool,
}

impl HomeSites {
    /// Add the sites of one method: its parameter defaults (§15.4.1
    /// puts them inside the MethodDefinition) and its body.
    pub(crate) fn survey(&mut self, ast: &Ast, params: &[Param], body: &[Stmt]) {
        collect_superprop_in_params(ast, params, &mut self.prop);
        for d in params.iter().filter_map(|p| p.default) {
            scan_extra_expr(ast, d, self);
        }
        for st in body {
            collect_superprop_in_stmt(ast, st, &mut self.prop);
            scan_extra(ast, st, self);
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.supercalls.is_empty() && self.prop.sites.is_empty()
    }
}

/// The super sites of a class generator method, whose body the parser
/// hoists out of the class (resolving an instance body's `super.m(args)`
/// to the parent's method first). The body reads the home off its
/// [`GEN_HOME_PARAM`] parameter and its receiver off its receiver
/// parameter. The parameter defaults run in the forwarder the class
/// keeps, so they read the home off [`GEN_HOME_MARKER`], which the class
/// desugar spells, and their receiver is the forwarder's `this`. Nothing
/// is touched when a nested literal-with-method still holds sites of its
/// own home. `true` = the body holds a site and so takes the parameter.
pub fn gen_method_super(
    ast: &mut Ast,
    (params, body): (&[Param], &[Stmt]),
    (class, is_static): (&str, bool),
) -> bool {
    let this = if is_static {
        Recv::StaticThis(class)
    } else {
        Recv::This
    };
    let mut in_defaults = HomeSites::default();
    in_defaults.survey(ast, params, &[]);
    if !in_defaults.nested_home && !in_defaults.is_empty() {
        rewrite(ast, in_defaults, &Home(GEN_HOME_MARKER), &this);
    }
    let mut in_body = HomeSites::default();
    in_body.survey(ast, &[], body);
    let takes_home = !in_body.nested_home && !in_body.is_empty();
    if takes_home {
        rewrite(
            ast,
            in_body,
            &Home(GEN_HOME_PARAM),
            &Recv::Ident(GEN_RECV_PARAM),
        );
    }
    takes_home
}

/// Rewrite every surveyed site against `home`, the receiver spelled
/// `recv`.
pub(crate) fn rewrite(ast: &mut Ast, sites: HomeSites, home: &Home<'_>, recv: &Recv<'_>) {
    let cx = Ctx { home, recv };
    let deletes = delete_operands(ast);
    let HomeSites {
        prop, supercalls, ..
    } = sites;
    for site in &prop.sites {
        match site {
            SuperPropSite::Read { member, name } => {
                let key = ast.add_expr(Expr::String(name.clone().into()));
                read_site(ast, &cx, *member, key, deletes.contains(member));
            }
            SuperPropSite::IndexRead { index_expr } => {
                let Expr::Index { index, .. } = ast.get_expr(*index_expr) else {
                    continue;
                };
                let key = *index;
                read_site(ast, &cx, *index_expr, key, deletes.contains(index_expr));
            }
            // The whole Assign becomes the kernel call: §9.1.9 walks the
            // BASE's chain for a setter and stores onto the RECEIVER.
            SuperPropSite::AssignName {
                assign,
                name,
                value,
                ..
            } => {
                let key = ast.add_expr(Expr::String(name.clone().into()));
                ast.exprs[assign.0 as usize] = cx.kernel(ast, key, Kernel::Set(*value));
            }
            SuperPropSite::AssignIndex {
                assign,
                target_index,
            } => {
                let (Expr::Index { index, .. }, Expr::Assign { value, .. }) =
                    (ast.get_expr(*target_index), ast.get_expr(*assign))
                else {
                    continue;
                };
                let (key, value) = (*index, *value);
                ast.exprs[assign.0 as usize] = cx.kernel(ast, key, Kernel::Set(value));
                ast.exprs[target_index.0 as usize] = Expr::Null;
            }
            SuperPropSite::Update {
                node,
                target,
                is_inc,
                is_prefix,
            } => {
                let key = match ast.get_expr(*target) {
                    Expr::Member { name, .. } => {
                        let name = name.clone();
                        ast.add_expr(Expr::String(name.into()))
                    }
                    Expr::Index { index, .. } => *index,
                    _ => continue,
                };
                ast.exprs[node.0 as usize] =
                    cx.kernel(ast, key, Kernel::Update(*is_inc, *is_prefix));
                ast.exprs[target.0 as usize] = Expr::Null;
            }
            SuperPropSite::CallIndex { call, index_expr } => {
                let Expr::Index { index, .. } = ast.get_expr(*index_expr) else {
                    continue;
                };
                let key = *index;
                call_site(ast, &cx, *call, key);
                ast.exprs[index_expr.0 as usize] = Expr::Null;
            }
            SuperPropSite::CallOpt { .. } => {}
        }
    }
    for c in supercalls {
        let Expr::Call { callee, .. } = ast.get_expr(c) else {
            continue;
        };
        let Expr::Ident(n) = ast.get_expr(*callee) else {
            continue;
        };
        let name = n["__supercall__".len()..].to_string();
        let key = ast.add_expr(Expr::String(name.into()));
        call_site(ast, &cx, c, key);
    }
    // the consumed markers stay unreferenced; an inert leaf keeps later
    // arena scans from reading them as uses
    for (m, site) in prop.markers.iter().zip(&prop.sites) {
        if !matches!(site, SuperPropSite::CallOpt { .. }) {
            ast.exprs[m.0 as usize] = Expr::Null;
        }
    }
}

/// `super.x` / `super[k]` in read position. A `delete` operand keeps a
/// plain member / index off the base — `delete <a call>` is no
/// reference at all — and §13.5.1.2 step 4.b is recorded for the
/// lowering.
fn read_site(ast: &mut Ast, cx: &Ctx<'_>, site: ExprId, key: ExprId, deleted: bool) {
    if !deleted {
        ast.exprs[site.0 as usize] = cx.kernel(ast, key, Kernel::Get);
        return;
    }
    ast.super_delete_operands.insert(site);
    let base = cx.base(ast);
    // a key that is not a `&str` (lone surrogate) stays an index
    ast.exprs[site.0 as usize] = match ast.get_expr(key) {
        Expr::String(n) if n.as_str().is_some() => Expr::Member {
            obj: base,
            name: n.as_str().unwrap().to_string(),
        },
        _ => Expr::Index {
            obj: base,
            index: key,
        },
    };
}

/// `super[k](args)` / `super.m(args)`: the whole call becomes the
/// get-then-call kernel, so the method runs with the method's own
/// receiver rather than the base.
fn call_site(ast: &mut Ast, cx: &Ctx<'_>, call: ExprId, key: ExprId) {
    let Expr::Call { args, .. } = ast.get_expr(call) else {
        return;
    };
    let args = args.clone();
    let pack = ast.add_expr(Expr::Array(args));
    ast.exprs[call.0 as usize] = cx.kernel(ast, key, Kernel::Call(pack));
}

/// Which SuperProperty kernel a site wants, with the extra operand two
/// of them carry.
enum Kernel {
    Get,
    Set(ExprId),
    Call(ExprId),
    /// `(is_inc, is_prefix)`
    Update(bool, bool),
}

struct Ctx<'a> {
    home: &'a Home<'a>,
    recv: &'a Recv<'a>,
}

impl Ctx<'_> {
    fn base(&self, ast: &mut Ast) -> ExprId {
        let obj = ast.add_expr(Expr::Ident("Object".to_string()));
        let callee = ast.add_expr(Expr::Member {
            obj,
            name: "getPrototypeOf".to_string(),
        });
        let home = ast.add_expr(Expr::Ident(self.home.0.to_string()));
        ast.add_expr(Expr::Call {
            callee,
            args: vec![home],
        })
    }

    fn recv(&self, ast: &mut Ast) -> ExprId {
        match self.recv {
            Recv::This => ast.add_expr(Expr::This),
            Recv::StaticThis(class) => {
                let this = ast.add_expr(Expr::This);
                ast.static_this_sites.insert(this, class.to_string());
                this
            }
            Recv::Ident(n) => ast.add_expr(Expr::Ident(n.to_string())),
        }
    }

    /// `__torajs_super_prop_{get,set,call,…}(base, key, …, receiver)`;
    /// a write puts its value before the receiver, a call its argument
    /// pack after.
    fn kernel(&self, ast: &mut Ast, key: ExprId, kind: Kernel) -> Expr {
        let base = self.base(ast);
        let recv = self.recv(ast);
        let (name, args) = match kind {
            Kernel::Get => ("__torajs_super_prop_get", vec![base, key, recv]),
            Kernel::Set(v) => ("__torajs_super_prop_set", vec![base, key, v, recv]),
            Kernel::Call(pack) => ("__torajs_super_prop_call", vec![base, key, recv, pack]),
            Kernel::Update(is_inc, is_prefix) => (
                super::super::desugar_classes_super_prop_mint::update_fn(is_inc, is_prefix),
                vec![base, key, recv],
            ),
        };
        let callee = ast.add_expr(Expr::Ident(name.to_string()));
        Expr::Call { callee, args }
    }
}

/// Whether a parser marker is still standing anywhere under `eid`,
/// function bodies included.
fn holds_marker(ast: &Ast, eid: ExprId) -> bool {
    match ast.get_expr(eid) {
        Expr::Ident(n) => n == "__superbase__" || n.starts_with("__supercall__"),
        Expr::ArrowFn { params, body, .. } => {
            params
                .iter()
                .filter_map(|p| p.default)
                .any(|d| holds_marker(ast, d))
                || body.iter().any(|s| stmt_holds_marker(ast, s))
        }
        _ => super::super::desugar_with::walk::expr_children(ast, eid)
            .into_iter()
            .any(|c| holds_marker(ast, c)),
    }
}

fn stmt_holds_marker(ast: &Ast, s: &Stmt) -> bool {
    super::super::desugar_with::walk::stmt_exprs(s)
        .into_iter()
        .any(|e| holds_marker(ast, e))
        || super::super::desugar_with::walk::stmt_children_ref(s)
            .into_iter()
            .any(|c| stmt_holds_marker(ast, c))
}

/// The two shapes `collect_superprop_in_stmt` does not surface: the
/// `__supercall__<m>` call marker and a nested literal-with-method.
fn scan_extra(ast: &Ast, s: &Stmt, out: &mut HomeSites) {
    for root in super::super::desugar_with::walk::stmt_exprs(s) {
        scan_extra_expr(ast, root, out);
    }
    for child in super::super::desugar_with::walk::stmt_children_ref(s) {
        scan_extra(ast, child, out);
    }
}

fn scan_extra_expr(ast: &Ast, eid: ExprId, out: &mut HomeSites) {
    match ast.get_expr(eid) {
        Expr::Call { callee, .. }
            if matches!(
                ast.get_expr(*callee),
                Expr::Ident(n) if n.starts_with("__supercall__")
            ) =>
        {
            out.supercalls.push(eid);
        }
        // a nested literal whose own sites are already claimed (or that
        // has none) mixes nothing
        Expr::ObjectLit { fields }
            if fields
                .iter()
                .any(|(_, v)| ast.objlit_method_exprs.contains(v) && holds_marker(ast, *v)) =>
        {
            out.nested_home = true;
        }
        // an arrow inherits the enclosing method's home (§8.3.4)
        Expr::ArrowFn { params, body, .. } => {
            for d in params.iter().filter_map(|p| p.default) {
                scan_extra_expr(ast, d, out);
            }
            for s in body {
                scan_extra(ast, s, out);
            }
            return;
        }
        _ => {}
    }
    for c in super::super::desugar_with::walk::expr_children(ast, eid) {
        scan_extra_expr(ast, c, out);
    }
}
