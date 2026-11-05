//! Object literals spreading a source that may hold an object laid out
//! otherwise than the source's type.
//!
//! §7.3.25 CopyDataProperties copies the source's own keys in the
//! source's own order, so `{ ...o, w: 1 }` with `o` holding another
//! class's instance has that instance's keys first, extra ones
//! included, which no layout of the literal's type spells. Such a
//! literal is built by the run-time walk, and every receiver of an
//! object or class type whose fields lead the literal's reads and
//! writes them by name, as a crossed class's receivers do.

use std::collections::HashSet;
use std::rc::Rc;

use crate::ast::{Expr, ExprId, PropKey};
use crate::check::Type as CType;
use crate::ssa::Type;
use crate::ssa_lower::LowerCtx;

/// A spread literal's field names, in its type's order, and its
/// spread sources.
type SpreadLit = (Vec<PropKey>, Vec<ExprId>);

impl LowerCtx<'_> {
    /// The field names of the spread literals the run-time walk builds.
    fn open_spreads(&self) -> Rc<HashSet<Vec<PropKey>>> {
        if let Some(open) = self.anon_stamp_pool.borrow().open_spreads.clone() {
            return open;
        }
        let open = Rc::new(self.collect_open_spreads());
        self.anon_stamp_pool.borrow_mut().open_spreads = Some(open.clone());
        open
    }

    /// Every spread literal with a source of an object type that may
    /// hold another layout: a crossed class's value, or another such
    /// literal (repeated until nothing new is found).
    fn collect_open_spreads(&self) -> HashSet<Vec<PropKey>> {
        let mut open = HashSet::new();
        if self.ast.class_crossings.is_empty() {
            return open;
        }
        let lits: Vec<SpreadLit> = (self.expr_types.iter())
            .filter_map(|(eid, ty)| spread_lit(self.ast, *eid, ty))
            .collect();
        loop {
            let mut grew = false;
            for (names, srcs) in &lits {
                if open.contains(names) {
                    continue;
                }
                let src_open = |s: &ExprId| match self.expr_types.get(s) {
                    Some(CType::Struct(sf)) => {
                        let fields: Vec<&PropKey> = sf.iter().map(|(k, _)| k).collect();
                        self.object_crossed(&fields, None, Self::held_crossed)
                            || leads_any(&fields, &open)
                    }
                    _ => false,
                };
                if srcs.iter().any(src_open) {
                    open.insert(names.clone());
                    grew = true;
                }
            }
            if !grew {
                return open;
            }
        }
    }

    /// Whether a receiver laid out as `fields` may hold a spread literal
    /// the run-time walk built, which it reads (`name`, any field for
    /// `None`) by name.
    pub(super) fn open_leads(&self, fields: &[&PropKey], name: Option<&str>) -> bool {
        if name.is_some_and(|n| !fields.iter().any(|k| **k == *n)) {
            return false;
        }
        leads_any(fields, &self.open_spreads())
    }

    /// [`Self::open_leads`] of the layout `layout`, any field.
    pub(super) fn open_leads_layout(&self, layout: &[(PropKey, Type)]) -> bool {
        let fields: Vec<&PropKey> = layout.iter().map(|(k, _)| k).collect();
        self.open_leads(&fields, None)
    }

    /// Whether the object literal `eid` is built by the run-time walk.
    pub(crate) fn open_spread_lit(&self, eid: ExprId) -> bool {
        if self.ast.class_crossings.is_empty() {
            return false;
        }
        let Some(ty) = self.expr_types.get(&eid) else {
            return false;
        };
        spread_lit(self.ast, eid, ty).is_some_and(|(names, _)| self.open_spreads().contains(&names))
    }
}

/// The literal `eid` of the checked type `ty` when it spreads a source
/// and spells nothing but plain members and accessors besides.
fn spread_lit(ast: &crate::ast::Ast, eid: ExprId, ty: &CType) -> Option<SpreadLit> {
    let CType::Struct(fields) = ty else {
        return None;
    };
    let Expr::ObjectLit { fields: entries } = ast.get_expr(eid) else {
        return None;
    };
    let spread = |n: &PropKey| crate::check_type_of_object_lit::spread_omit_set(n).is_some();
    let plain = |(n, e): &(PropKey, ExprId)| {
        spread(n)
            || (!crate::check_type_of_object_lit::private_slot(n)
                && !ast.objlit_computed_keys.contains_key(e)
                && *n != "__proto__")
    };
    if !entries.iter().all(plain) {
        return None;
    }
    let srcs: Vec<ExprId> = (entries.iter())
        .filter(|(n, _)| spread(n))
        .map(|(_, e)| *e)
        .collect();
    let names = fields.iter().map(|(k, _)| k.clone()).collect();
    (!srcs.is_empty()).then_some((names, srcs))
}

/// Whether `fields` lead some layout of `open`.
fn leads_any(fields: &[&PropKey], open: &HashSet<Vec<PropKey>>) -> bool {
    (open.iter()).any(|l| l.len() >= fields.len() && fields.iter().zip(l).all(|(f, k)| *f == k))
}
