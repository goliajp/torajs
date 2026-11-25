//! The array walks whose source keeps its length while they run
//! ([`super::bounds_evict::Proof`]), judged during the walk and handed
//! to the lowering in the frozen table. A walk the table does not
//! list re-checks its source's length at every step.

use super::Analysis;
pub(crate) use super::bounds_evict::StableSource;
use crate::ast::ExprId;
use crate::ssa::id_hash::HashMap;

/// What the walk judged, keyed by the walk's expression (a call for a
/// callback method).
#[derive(Default)]
pub(super) struct LoopJudged {
    sites: HashMap<ExprId, Option<StableSource>>,
}

/// The frozen answer the lowering reads.
pub(crate) struct LoopSources {
    sites: HashMap<ExprId, StableSource>,
    /// The program may run user code on an element read or delete an
    /// element by a name no scan sees. Unknown (no walk was judged)
    /// answers yes.
    hooks: bool,
}

impl Default for LoopSources {
    fn default() -> Self {
        LoopSources {
            sites: HashMap::default(),
            hooks: true,
        }
    }
}

impl LoopSources {
    /// The proof for the walk at `site`, when its callback is the one
    /// the lowering calls (`cb`, `None` for a walk without one).
    pub(crate) fn stable(&self, site: ExprId, cb: Option<&str>) -> Option<&StableSource> {
        self.sites.get(&site).filter(|s| s.cb.as_deref() == cb)
    }

    pub(crate) fn hooks(&self) -> bool {
        self.hooks
    }
}

impl Analysis<'_> {
    /// Judge the callback-method call `call` once; later asks read the
    /// first answer.
    pub(super) fn callback_walk_stable(&mut self, call: ExprId) -> bool {
        if let Some(j) = self.loop_judged.sites.get(&call) {
            return j.is_some();
        }
        let (ast, types) = (self.ast, self.expr_types);
        let census = self
            .bounds_census
            .get_or_init(|| super::bounds_evict::Census::of(ast, types));
        let j = census
            .callback_walk(ast, types, call)
            .or_else(|| census.array_from_walk(ast, types, call));
        let stable = j.is_some();
        self.loop_judged.sites.insert(call, j);
        stable
    }

    /// Judge the array for-of whose element read is `elem` (the
    /// parser's `src[i]`) over `body`. Only an array source steps by
    /// index; a for-of over anything else asks nothing, and builds no
    /// census for it.
    pub(super) fn for_of_walk_stable(
        &mut self,
        elem: ExprId,
        body: &crate::ast::Stmt,
        is_await: bool,
    ) {
        if self.loop_judged.sites.contains_key(&elem) {
            return;
        }
        let ast = self.ast;
        let crate::ast::Expr::Index { obj, index } = ast.get_expr(elem) else {
            return;
        };
        let (crate::ast::Expr::Ident(src), crate::ast::Expr::Ident(i)) =
            (ast.get_expr(*obj), ast.get_expr(*index))
        else {
            return;
        };
        let types = self.expr_types;
        if !matches!(types.get(obj), Some(crate::check::Type::Array(_))) {
            return;
        }
        let census = self
            .bounds_census
            .get_or_init(|| super::bounds_evict::Census::of(ast, types));
        let j = census.for_of_walk(ast, types, (src, i), body, is_await);
        self.loop_judged.sites.insert(elem, j);
    }

    /// Can the typed-source `map` at `call` skip an index of its
    /// source? The lowering gates the walk on the same two answers.
    pub(super) fn map_may_skip(&mut self, call: ExprId, recv: ExprId, cb: ExprId) -> bool {
        let typed = matches!(self.expr_types.get(&recv),
            Some(crate::check::Type::Array(e)) if **e != crate::check::Type::Any);
        typed
            && (!self.callback_walk_stable(call)
                || crate::ast::hof_len_shrink::hof_len_may_shrink(self.ast, recv, cb, 2)
                || crate::ast::hof_len_shrink::hof_may_punch_hole(self.ast, recv, cb, 2))
    }

    /// The table half: every walk judged stable, and whether element
    /// reads may run user code.
    pub(super) fn freeze_loop_sources(&mut self) -> LoopSources {
        let judged = std::mem::take(&mut self.loop_judged);
        LoopSources {
            sites: judged
                .sites
                .into_iter()
                .filter_map(|(k, v)| v.map(|v| (k, v)))
                .collect(),
            hooks: self.bounds_census.get().is_none_or(|c| c.walk_hooks()),
        }
    }
}
