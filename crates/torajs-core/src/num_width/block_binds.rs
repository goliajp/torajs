//! Same-named block-scoped bindings of one function, keyed apart.
//!
//! A name a function declares in two blocks (`for (let i …)` twice,
//! `{ let x = 0 } { let x = 0.5 }`) names two bindings, and one width
//! joined over both widens the integral one for nothing. Such a name
//! keys each declaration on its own (`SlotKey::Decl`, identified by the
//! declaration's initializer) when every declaration of it is a
//! block-scoped number `let` / `const` and nothing reads it by spelling
//! alone: no closure captures it (a capture resolves by name at its
//! construction site) and no parameter shares it (a parameter wins the
//! name there too). A for-of or catch binding of the name keeps it
//! joined: the for-of lanes bind the loop variable by name. So does a
//! declaration written directly in a `switch` clause: lowering stops a
//! clause at its first statement that leaves it and never binds a
//! declaration after that, while a later clause the switch jumps into
//! still names it. A container
//! binding stays joined: its key roots alias classes that would have to
//! split with it.
//!
//! The function's `Local` key of the name stays the join of every
//! declaration's key, so a reader that asks by name alone reads the
//! widest of them.

use super::captures::Body;
use super::let_names;
use super::{Analysis, Scope, SlotKey, SlotKeyData, SlotKeyId};
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::Type;
use std::collections::{HashMap, HashSet};

/// fn name → the names whose declarations key apart.
pub(crate) type SplitNames = HashMap<String, HashSet<String>>;

/// The split names, and the split declarations in scope at this point
/// of the walk, innermost last: (name, declaration).
pub(crate) struct Blocks {
    pub(super) split: SplitNames,
    pub(super) stack: Vec<(String, ExprId)>,
}

pub(super) fn collect(
    ast: &Ast,
    bodies: &[Body<'_>],
    expr_types: &HashMap<ExprId, Type>,
) -> SplitNames {
    let mut out = SplitNames::new();
    for b in bodies.iter().filter(|b| !b.name.is_empty()) {
        // name → declarations, or `None` once one is not a block-scoped number
        let mut decls: HashMap<String, Option<usize>> = HashMap::new();
        let mut visit = |n: &str, decl: Option<&Stmt>, clause: bool| {
            let number = !clause
                && match decl {
                    Some(Stmt::LetDecl {
                        type_ann,
                        init,
                        is_var: false,
                        ..
                    }) => match type_ann.as_deref().map(str::trim) {
                        Some(a) => a == kw::NUMBER,
                        None => expr_types.get(init) == Some(&Type::Number),
                    },
                    _ => false,
                };
            let e = decls.entry(n.to_string()).or_insert(Some(0));
            *e = e.filter(|_| number).map(|c| c + 1);
        };
        for s in b.stmts() {
            let_names::walk_bindings_at(s, &mut visit);
        }
        let mut captured: HashSet<String> = HashSet::new();
        b.each_expr(ast, &mut |eid| {
            if let Expr::Closure { captures, .. } = ast.get_expr(eid) {
                captured.extend(captures.iter().cloned());
            }
        });
        let names: HashSet<String> = (decls.into_iter())
            .filter(|(n, c)| c.is_some_and(|c| c >= 2) && !captured.contains(n))
            .filter(|(n, _)| !b.params.contains(n))
            .map(|(n, _)| n)
            .collect();
        if !names.is_empty() {
            out.insert(b.name.clone(), names);
        }
    }
    out
}

/// The identity of the declaration `s` makes: a `let`'s initializer.
pub(super) fn decl_id(s: &Stmt) -> Option<ExprId> {
    match s {
        Stmt::LetDecl { init, .. } => Some(*init),
        _ => None,
    }
}

impl super::WidthTable {
    /// The key lowering asks for the binding `n` of `fn_name` that the
    /// declaration `decl` makes: that declaration's own key when the
    /// analysis split the name, else the name's.
    pub(crate) fn decl_key(&self, fn_name: &str, n: &str, decl: ExprId) -> SlotKey {
        let d = SlotKey::Decl(fn_name.to_string(), n.to_string(), decl.0);
        if self.keys.lookup(&d).is_some() {
            d
        } else {
            SlotKey::Local(fn_name.to_string(), n.to_string())
        }
    }
}

impl Analysis<'_> {
    /// The key a declaration of `n` (identified by `id`) binds in
    /// `scope`. A split name's declaration gets its own key, enters the
    /// block stack until its block closes, and feeds the name's
    /// `Local` key.
    pub(super) fn declare_binding(&mut self, n: &str, id: ExprId, scope: &Scope) -> SlotKeyId {
        if scope.params.contains(n) {
            return self.keys.binding(scope.fn_name, n);
        }
        let k = self.split_key(scope.fn_name, n, id);
        if matches!(self.keys.data(k), SlotKeyData::Decl(..)) {
            let joined = self.keys.local(scope.fn_name, n);
            self.edges.entry(k).or_default().push((joined, false));
            self.blocks.stack.push((n.to_string(), id));
        }
        k
    }

    /// The key the declaration of `n` in `f` (identified by `id`)
    /// binds: its own when the analysis split the name, else the name's.
    pub(super) fn split_key(&self, f: &str, n: &str, id: ExprId) -> SlotKeyId {
        if self.blocks.split.get(f).is_some_and(|s| s.contains(n)) {
            self.keys.decl(f, n, id.0)
        } else {
            self.keys.binding(f, n)
        }
    }

    /// Run `f` as one block scope: the declarations it makes leave
    /// scope when it returns.
    pub(super) fn scoped(&mut self, f: impl FnOnce(&mut Self)) {
        let mark = self.blocks.stack.len();
        f(self);
        self.blocks.stack.truncate(mark);
    }

    /// The statements of a block or of a declaration list, in order.
    pub(super) fn walk_seq(&mut self, v: &[Stmt], scope: &Scope) {
        for s in v {
            self.bounds_evict(s);
            self.walk_stmt(s, scope);
        }
    }

    /// The split declaration of `n` in scope at this point of the walk.
    pub(super) fn block_bound(&self, n: &str, scope: &Scope) -> Option<SlotKeyId> {
        let (_, id) = self.blocks.stack.iter().rev().find(|(m, _)| m == n)?;
        (!scope.params.contains(n)).then(|| self.keys.decl(scope.fn_name, n, id.0))
    }
}

#[cfg(test)]
#[path = "block_binds_tests.rs"]
mod tests;
