//! The instance super sites a twin re-spells.
//!
//! The super rewrites bind `super.m(…)`, a `super.x` getter read and
//! a statement-position `super.x = v` setter write statically, to
//! `__cm_<owner>__…(this, …)`. §13.3.7.3 makes that binding
//! receiver-independent (the base is the HomeObject's prototype), so
//! the mono body is right to keep it; but the owner's receiver
//! parameter is the owner class, which the twin's `any` receiver
//! cannot pass. The twin therefore takes the same reference through
//! the receiver-aware super kernels the computed forms already use,
//! off the base the static name forms read (`SiteCtx::base`): the
//! accessor or method still runs with the twin's receiver as `this`,
//! and reads it through GetV.

use crate::ast::desugar_classes_super_prop_mint::SiteCtx;
use crate::ast::{Ast, Expr, ExprId};

/// Which face of the super reference the static call stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SuperFace {
    /// `super.x` read through a getter — `(this)`.
    Get,
    /// `super.x = v` through a setter — `(this, v)`.
    Set,
    /// `super.m(args)` — `(this, args…)`.
    Call,
}

/// `call ExprId → site` for every instance super reference the super
/// rewrites bound statically; the twin mint re-spells each as the
/// receiver-aware super kernel. Ordered rather than hashed: a hash
/// table here would draw one more `RandomState` per program and move
/// the keys of every hash table built after it.
pub(crate) type SuperStaticSites = std::collections::BTreeMap<ExprId, SuperStaticSite>;

/// One statically bound instance super site, recorded by the rewrite
/// that minted its `__cm_` call.
#[derive(PartialEq, Debug, Clone)]
pub(crate) struct SuperStaticSite {
    /// The class whose method holds the site.
    pub(crate) home: String,
    /// The class the HomeObject's prototype is (the direct parent).
    pub(crate) parent: String,
    /// The property name the reference names.
    pub(crate) name: String,
    pub(crate) face: SuperFace,
}

/// Re-spell the cloned static call `id` (whose arguments are `args`)
/// as its super kernel. `false` = the arguments do not have the
/// face's shape; nothing is minted then.
pub(super) fn restore(ast: &mut Ast, id: ExprId, args: &[ExprId], site: &SuperStaticSite) -> bool {
    let Some((&recv, rest)) = args.split_first() else {
        return false;
    };
    let value = match (site.face, rest) {
        (SuperFace::Get, []) | (SuperFace::Call, _) => None,
        (SuperFace::Set, &[v]) => Some(v),
        _ => return false,
    };
    let base = SiteCtx {
        parent_name: Some(&site.parent),
        cname: &site.home,
        is_static: false,
        dynamic: false,
        this_receiver: false,
    }
    .base(ast);
    let key = ast.add_expr(Expr::String(site.name.clone().into()));
    let (kernel, kargs) = match (site.face, value) {
        (SuperFace::Set, Some(v)) => ("__torajs_super_prop_set", vec![base, key, v, recv]),
        (SuperFace::Call, _) => {
            let pack = ast.add_expr(Expr::Array(rest.to_vec()));
            ("__torajs_super_prop_call", vec![base, key, recv, pack])
        }
        _ => ("__torajs_super_prop_get", vec![base, key, recv]),
    };
    let callee = ast.add_expr(Expr::Ident(kernel.to_string()));
    ast.exprs[id.0 as usize] = Expr::Call {
        callee,
        args: kargs,
    };
    true
}
