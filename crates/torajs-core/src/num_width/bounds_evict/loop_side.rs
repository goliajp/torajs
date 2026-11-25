//! The census asked about a walk instead of a pair: can the array a
//! callback method or `Array.from` walks get shorter while the walk
//! runs?
//!
//! A walk that reads its source's length once visits the indices
//! below that length whatever happens to the array, so a callback
//! that shortens it is handed the slots the shortening released. The
//! walk skips that test only where one of these holds for the whole
//! walk ([`Proof`]):
//!
//! - **private**: the source is a name the census keeps private
//!   (the parent module), where a walk's receiver also counts as an
//!   allowed mention when its callback cannot be handed the receiver.
//!   No code but the statement text reaches the value, and none of
//!   the allowed mentions shortens it.
//! - **inert**: every step runs only inert code (the parent module's
//!   [`Census::stmt_inert`]): no user code, no call that can shorten
//!   an array.
//!
//! The callback must be one the lowering calls directly — a lifted
//! closure, or a name bound once in the module to a top-level
//! declaration and never assigned — and the proof carries its name,
//! so the lowering can check that it calls the function proven.

use super::{Census, Ctx};
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};
use crate::check::Type;
use crate::ssa::id_hash::HashSet;

/// Why a walk's source keeps its length while the walk runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Proof {
    Private,
    Inert,
    /// A for-of source only the loop holds
    /// (`super::for_of_side`).
    Fresh,
}

/// A walk whose source keeps its length: the proof, and the function
/// the walk's callback calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StableSource {
    pub(crate) proof: Proof,
    pub(crate) cb: Option<String>,
}

/// `Array.from(src, fn)`: a call that walks `src` with a callback.
pub(in crate::num_width) fn is_array_from(ast: &Ast, callee: ExprId, args: &[ExprId]) -> bool {
    args.len() >= 2
        && matches!(ast.get_expr(callee), Expr::Member { obj, name }
            if name == "from" && matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Array"))
}

/// The argument a callback method hands the callback its receiver
/// in (`O`, §23.1.3), for the methods that take a callback.
pub(in crate::num_width) fn source_position(method: &str) -> Option<usize> {
    match method {
        "map" | "filter" | "forEach" | "some" | "every" | "find" | "findIndex" | "findLast"
        | "findLastIndex" | "flatMap" => Some(2),
        "reduce" | "reduceRight" => Some(3),
        _ => None,
    }
}

/// The declaration a callback argument calls: a lifted closure, or a
/// name with one binding, no assignment and a top-level declaration.
/// The same two shapes the lowering devirtualizes.
fn callback_decl<'a>(
    rebound: &HashSet<String>,
    ast: &'a Ast,
    cb: ExprId,
) -> Option<(&'a str, &'a [Param], &'a [Stmt])> {
    let name = match ast.get_expr(cb) {
        Expr::Closure { fn_name, .. } => fn_name.as_str(),
        Expr::Ident(n) if !rebound.contains(n) => n.as_str(),
        _ => return None,
    };
    let mut found = ast.stmts.iter().filter_map(|s| match s {
        Stmt::FnDecl {
            name: n,
            params,
            body,
            ..
        } if n == name => Some((n.as_str(), params.as_slice(), body.as_slice())),
        _ => None,
    });
    let one = found.next()?;
    found.next().is_none().then_some(one)
}

/// Can the callback never be handed its walk's receiver? It declares
/// too few parameters to reach the receiver's argument, none of them
/// rest or defaulted, and never reads `arguments`.
fn callback_blind(rebound: &HashSet<String>, ast: &Ast, cb: ExprId, o_pos: usize) -> bool {
    let Some((_, params, body)) = callback_decl(rebound, ast, cb) else {
        return false;
    };
    let declared = params.iter().filter(|p| p.name != "__this").count();
    declared <= o_pos
        && params.iter().all(|p| !p.is_rest && p.default.is_none())
        && !crate::ast::body_has_non_length_arguments_touch(ast, body)
}

/// The census's mention sets, read the way a walk reads them.
pub(super) struct WalkMentions<'a> {
    pub(super) ast: &'a Ast,
    pub(super) rebound: &'a HashSet<String>,
    pub(super) allowed: &'a HashSet<ExprId>,
    pub(super) forbidden: &'a HashSet<ExprId>,
    pub(super) walk_recv: &'a [(ExprId, ExprId, usize)],
}

impl WalkMentions<'_> {
    /// The names with a mention neither the pair census nor a blind
    /// walk's receiver allows.
    pub(super) fn shared(&self) -> HashSet<String> {
        let recv: HashSet<ExprId> = self
            .walk_recv
            .iter()
            .filter(|(_, cb, o)| callback_blind(self.rebound, self.ast, *cb, *o))
            .map(|(r, _, _)| *r)
            .collect();
        let mut out = HashSet::default();
        for (n, e) in self.ast.exprs.iter().enumerate() {
            let eid = ExprId(n as u32);
            let Expr::Ident(name) = e else { continue };
            let ok = self.allowed.contains(&eid) || recv.contains(&eid);
            if !ok || self.forbidden.contains(&eid) {
                out.insert(name.clone());
            }
        }
        out
    }
}

impl Census {
    /// Does the source of the callback-method call `call` keep its
    /// length while the walk runs? `None` when nothing proves it.
    pub(in crate::num_width) fn callback_walk(
        &self,
        ast: &Ast,
        types: &std::collections::HashMap<ExprId, Type>,
        call: ExprId,
    ) -> Option<StableSource> {
        let Expr::Call { callee, args } = ast.get_expr(call) else {
            return None;
        };
        let Expr::Member { obj, name } = ast.get_expr(*callee) else {
            return None;
        };
        source_position(name)?;
        let cb = *args.first()?;
        let (fn_name, params, body) = callback_decl(&self.rebound, ast, cb)?;
        let src = match ast.get_expr(*obj) {
            Expr::Ident(n) => n.as_str(),
            _ => "",
        };
        // a private name's every mention was checked, the receiver's
        // included, and only a blind callback lets it through
        let proof = if self.loop_private.contains(src) {
            Proof::Private
        } else if self.callback_inert(ast, types, params, body, src, true) {
            Proof::Inert
        } else {
            return None;
        };
        Some(StableSource {
            proof,
            cb: Some(fn_name.to_string()),
        })
    }

    /// Does the source of `Array.from(src, fn)` at `call` keep its
    /// length and its elements while the mapping runs? Only an inert
    /// mapping function that appends to no array and writes no
    /// element proves it: the call hands the source on as an
    /// argument, and the walk steps an iterator, which visits what an
    /// append adds.
    pub(in crate::num_width) fn array_from_walk(
        &self,
        ast: &Ast,
        types: &std::collections::HashMap<ExprId, Type>,
        call: ExprId,
    ) -> Option<StableSource> {
        let Expr::Call { callee, args } = ast.get_expr(call) else {
            return None;
        };
        if !is_array_from(ast, *callee, args)
            || self.declared.contains("Array")
            || self.shadow.writes_static("Array", "from")
        {
            return None;
        }
        let (fn_name, params, body) = callback_decl(&self.rebound, ast, args[1])?;
        let src = match ast.get_expr(args[0]) {
            Expr::Ident(n) => n.as_str(),
            _ => "",
        };
        self.callback_inert(ast, types, params, body, src, false)
            .then(|| StableSource {
                proof: Proof::Inert,
                cb: Some(fn_name.to_string()),
            })
    }

    /// Runs nothing but inert code: no defaulted parameter (a default
    /// the body could not absorb runs at the call site) and an inert
    /// body, which appends and writes elements only when `grows`.
    fn callback_inert(
        &self,
        ast: &Ast,
        types: &std::collections::HashMap<ExprId, Type>,
        params: &[Param],
        body: &[Stmt],
        src: &str,
        grows: bool,
    ) -> bool {
        if self.extends_array || params.iter().any(|p| p.default.is_some()) {
            return false;
        }
        let cx = Ctx {
            ast,
            types,
            i: "",
            xs: src,
            grows,
        };
        body.iter().all(|s| self.stmt_inert(&cx, s))
    }

    /// The program may run user code where a walk reads an element,
    /// or delete one with a name the scan cannot see.
    pub(in crate::num_width) fn walk_hooks(&self) -> bool {
        self.hooks
    }
}
