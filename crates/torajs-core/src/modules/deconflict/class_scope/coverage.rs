use crate::ast::{Expr, ExprId, Stmt};

use super::{Frame, GroupState, Proof, SiteKind, Verdict, children};

impl<'ast> Proof<'ast, '_> {
    pub(super) fn edge(&mut self, expr: ExprId) -> Verdict {
        if (expr.0 as usize) < self.floor || expr.0 as usize >= self.ast.exprs.len() {
            return Err("range");
        }
        self.incoming.insert(expr)
    }

    pub(super) fn check(&mut self, lib: &'ast [Stmt]) -> Verdict {
        self.body(lib, Frame::default(), None)?;
        if self.plan.groups.is_empty() {
            return Err("no-group");
        }
        self.computed_keys()?;
        for (expr, name) in &self.ast.static_this_sites {
            let group = self.group(name);
            if !self
                .plan
                .sites
                .get(expr)
                .is_some_and(|site| site.group == group && site.kind == SiteKind::StaticReceiver)
            {
                return Err("unclaimed-this");
            }
        }
        self.arena()?;
        self.local_uses()
    }

    fn computed_keys(&mut self) -> Verdict {
        let ast = self.ast;
        for owners in ast.class_computed_owner.values() {
            if owners.len() != 1 {
                return Err("owner-count");
            }
            for decl in owners {
                if self.declarations.get(decl) != Some(&0) {
                    return Err("owner");
                }
            }
        }
        if !ast.class_computed_static_fields.is_empty()
            || !ast.class_computed_static_field_pos.is_empty()
        {
            return Err("static-table");
        }
        if self.position != ast.class_computed_instance_fields.len()
            || self.position != ast.class_computed_keys.len()
        {
            return Err("field-count");
        }
        if ast.class_computed_keys.len() != ast.class_computed_owner.len() {
            return Err("keys");
        }
        let frame = Frame {
            key_root: true,
            ..Frame::default()
        };
        for ((name, sentinel), &key) in &ast.class_computed_keys {
            if self.dynamic.remove(sentinel.as_str()) != Some(name.as_str())
                || self.group(name) != 0
                || !ast.class_computed_owner.contains_key(sentinel)
            {
                return Err("dynamic");
            }
            self.root(key, frame)?;
        }
        if !self.dynamic.is_empty() {
            return Err("unused-key");
        }
        Ok(())
    }

    fn arena(&mut self) -> Verdict {
        let ast = self.ast;
        for (position, value) in ast.exprs.iter().enumerate().skip(self.floor) {
            let expr = ExprId(position as u32);
            let mut result = Ok(());
            children(ast, expr, |child| {
                if result.is_ok() {
                    result = self.edge(child);
                }
            });
            result?;
            match value {
                Expr::Ident(name)
                | Expr::New {
                    class_name: name, ..
                } if self.group(name) != 0 && !self.plan.sites.contains_key(&expr) => {
                    return Err("orphan");
                }
                Expr::ArrowFn { .. } | Expr::Closure { .. } => return Err("detached-body"),
                _ => {}
            }
            if !self.seen.contains(expr)
                && !matches!(
                    value,
                    Expr::Null | Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Ident(_)
                )
            {
                return Err("unreached-parent");
            }
        }
        Ok(())
    }

    fn local_uses(&mut self) -> Verdict {
        let mut found_local_use = false;
        for (expr, site) in &self.plan.sites {
            if !self.seen.contains(*expr)
                || !self.incoming.contains(*expr)
                || self.declarations.get(&site.owner) != Some(&site.group)
            {
                return Err("coverage");
            }
            if site.group != site.owner {
                *self.plan.groups.get_mut(&site.group).ok_or("unmapped")? = GroupState::HasLocalUse;
                found_local_use = true;
            }
        }
        if !found_local_use {
            return Err("unused-local");
        }
        Ok(())
    }
}
