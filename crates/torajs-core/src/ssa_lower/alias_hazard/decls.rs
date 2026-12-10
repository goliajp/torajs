//! Which names a store can rebind without releasing anything but the
//! old value itself.
//!
//! The checker types reads, not assignment targets, and a read's type
//! may be narrowed (`x = null; f(x)` reads `null`), so a store is judged
//! by the binding's DECLARED type: every `let` of the name in the frame,
//! the parameter slot, the module global. A name none of them declares,
//! or one declaration of which can hold a cell that reaches others,
//! counts as releasing.

use std::collections::HashMap;

use crate::ast::stmt_nested_lists::for_each_nested_list;
use crate::ast::{Stmt, type_ann::kw};
use crate::check::Type as CT;
use crate::ssa::Type;
use crate::ssa_lower::{LocalInfo, LowerCtx};

/// The leaf names of one frame, asked name by name: the frame's own
/// declarations are read once, the parameter slots and the module
/// globals where they are already kept.
pub(super) struct LeafNames<'a> {
    frame: HashMap<String, bool>,
    locals: &'a HashMap<String, LocalInfo>,
    globals: &'a crate::ssa_lower::GlobalSlots,
}

impl LeafNames<'_> {
    /// Some declaration names `n`, and every one is a leaf slot.
    pub(super) fn contains(&self, n: &str) -> bool {
        let decls = [
            self.frame.get(n).copied(),
            self.locals.get(n).map(|i| leaf_slot(i.ty)),
            self.globals.get(n).map(|t| leaf_slot(*t)),
        ];
        decls.iter().any(Option::is_some) && decls.iter().all(|d| d.is_none_or(|ok| ok))
    }
}

pub(super) fn leaf_names<'a>(ctx: &'a LowerCtx<'_>, frame: &[&Stmt]) -> LeafNames<'a> {
    let mut seen: HashMap<String, bool> = HashMap::new();
    for s in frame {
        walk(ctx, s, &mut seen);
    }
    LeafNames {
        frame: seen,
        locals: &ctx.locals,
        globals: ctx.globals,
    }
}

fn leaf_slot(t: Type) -> bool {
    t.is_copy() || matches!(t, Type::Str | Type::Substr)
}

fn walk(ctx: &LowerCtx<'_>, s: &Stmt, seen: &mut HashMap<String, bool>) {
    let decl: Option<(&String, bool)> = match s {
        Stmt::FnDecl { name, .. } => {
            *seen.entry(name.clone()).or_insert(true) = false;
            return;
        }
        Stmt::LetDecl {
            name,
            type_ann,
            init,
            ..
        } => Some((
            name,
            match type_ann {
                Some(a) => matches!(a.trim(), kw::NUMBER | kw::BOOLEAN | kw::STRING | kw::BIGINT),
                // a cross-family rebind widens the slot past its init
                None => {
                    !ctx.scans.cross_type_widened.contains(init)
                        && matches!(
                            ctx.expr_types.get(init),
                            Some(CT::Number | CT::Boolean | CT::String | CT::BigInt)
                        )
                }
            },
        )),
        Stmt::UsingDecl { name, .. } | Stmt::ForOfSplitIter { var_name: name, .. } => {
            Some((name, false))
        }
        Stmt::ForOf { var_name, .. } => Some((var_name, false)),
        Stmt::Try {
            catch_param: Some(p),
            ..
        } => Some((p, false)),
        _ => None,
    };
    if let Some((name, ok)) = decl {
        *seen.entry(name.clone()).or_insert(true) &= ok;
    }
    for_each_nested_list(s, &mut |l| {
        for st in l {
            walk(ctx, st, seen);
        }
    });
}
