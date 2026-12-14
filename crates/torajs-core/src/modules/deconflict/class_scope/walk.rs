use crate::ast::{Expr, ExprId, StaticInit, Stmt, Visibility};

use super::{Frame, Proof, Site, SiteKind, Verdict, children};

impl<'ast> Proof<'ast, '_> {
    pub(super) fn group(&self, name: &str) -> u32 {
        self.names.get(name).copied().unwrap_or(0)
    }

    pub(super) fn get(&self, expr: ExprId) -> Result<&'ast Expr, &'static str> {
        if (expr.0 as usize) < self.floor || expr.0 as usize >= self.ast.exprs.len() {
            return Err("nested-range");
        }
        Ok(self.ast.get_expr(expr))
    }

    pub(super) fn root(&mut self, expr: ExprId, frame: Frame) -> Verdict {
        self.edge(expr)?;
        self.expr(expr, frame)
    }

    fn expr(&mut self, expr: ExprId, frame: Frame) -> Verdict {
        if (expr.0 as usize) < self.floor || expr.0 as usize >= self.ast.exprs.len() {
            return Err("range");
        }
        self.seen.insert(expr)?;
        let mut initializer = None;
        match self.ast.get_expr(expr) {
            Expr::New { type_args, .. } if !type_args.is_empty() => return Err("type-arg"),
            Expr::Ident(name)
                if name.starts_with("__ccmk_") && frame.generated_read != Some(expr) =>
            {
                return Err("unpaired-read");
            }
            Expr::Ident(name)
            | Expr::New {
                class_name: name, ..
            } => {
                self.reference(expr, frame, name)?;
            }
            Expr::This => self.receiver(expr, frame)?,
            Expr::Assign { value, .. } if frame.assignment == Some(expr) => {
                initializer = Some(*value);
            }
            Expr::Call { callee, .. } => {
                let Expr::Member { obj, .. } = self.get(*callee)? else {
                    return Err("callee");
                };
                if !matches!(self.get(*obj)?, Expr::Ident(_)) {
                    return Err("receiver");
                }
            }
            Expr::As { .. } if frame.cast != Some(expr) => return Err("assert-type"),
            Expr::Assign { .. } | Expr::PostIncr { .. } => return Err("write"),
            Expr::ArrowFn { .. } | Expr::Closure { .. } => return Err("closure"),
            Expr::Member { .. }
            | Expr::Index { .. }
            | Expr::As { .. }
            | Expr::Number(_)
            | Expr::Bool(_)
            | Expr::String(_)
            | Expr::Sequence { .. }
            | Expr::InstanceOf { .. }
            | Expr::Null => {}
            _ => return Err("unknown-expr"),
        }
        let mut result = Ok(());
        children(self.ast, expr, |child| {
            if result.is_ok() {
                // A generated assignment uses `this` on its target.
                // Its source initializer cannot use that receiver.
                let field = frame.field || initializer == Some(child);
                result = self.expr(child, Frame { field, ..frame });
            }
        });
        result
    }

    fn reference(&mut self, expr: ExprId, frame: Frame, name: &str) -> Verdict {
        let group = self.group(name);
        if group == 0 {
            return Ok(());
        }
        if frame.key_root {
            return Err("side-binding");
        }
        if frame.outer == group && frame.before_local {
            return Err("tdz");
        }
        let owner = if frame.outer == group && frame.local != 0 {
            frame.local
        } else {
            group
        };
        self.plan.sites.insert(
            expr,
            Site {
                group,
                owner,
                kind: SiteKind::Reference,
            },
        );
        Ok(())
    }

    fn receiver(&mut self, expr: ExprId, frame: Frame) -> Verdict {
        if frame.field {
            return Err("field-this");
        }
        let registered = self.ast.static_this_sites.get(&expr);
        if frame.receiver != 0 {
            let group = self.group(registered.ok_or("missing-this")?);
            if group != frame.outer || self.declarations.get(&frame.receiver) != Some(&group) {
                return Err("wrong-this");
            }
            self.plan.sites.insert(
                expr,
                Site {
                    group,
                    owner: frame.receiver,
                    kind: SiteKind::StaticReceiver,
                },
            );
        } else if registered.is_some() {
            return Err("instance-this");
        }
        Ok(())
    }

    pub(super) fn body(
        &mut self,
        stmts: &'ast [Stmt],
        mut frame: Frame,
        method: Option<&'ast str>,
    ) -> Verdict {
        let mut local = None;
        if let Some(method_class) = method {
            for stmt in stmts {
                if let Stmt::ClassDecl { name, decl_id, .. } = stmt {
                    if name != method_class || frame.local != 0 || local.is_some() {
                        return Err("other-class");
                    }
                    local = Some(*decl_id);
                    frame.before_local = true;
                }
            }
        }
        for stmt in stmts {
            match stmt {
                Stmt::Expr(expr) | Stmt::Return(Some(expr)) => self.root(*expr, frame)?,
                Stmt::ClassDecl { decl_id, name, .. } => {
                    let group = self.group(name);
                    if method.is_some() {
                        if local != Some(*decl_id) {
                            return Err("scope");
                        }
                        frame.before_local = false;
                        frame.local = *decl_id;
                        if group != 0 {
                            self.plan.groups.entry(group).or_default();
                        }
                    }
                    self.class(stmt, frame, group)?;
                }
                _ => return Err("unknown-root"),
            }
        }
        Ok(())
    }

    fn class(&mut self, stmt: &'ast Stmt, frame: Frame, group: u32) -> Verdict {
        let Stmt::ClassDecl {
            name,
            decl_id,
            parent,
            type_params,
            is_abstract,
            methods,
            static_methods,
            static_init,
            ctor,
            fields,
        } = stmt
        else {
            unreachable!()
        };
        if parent.is_some() || !type_params.is_empty() || *is_abstract {
            return Err("derived");
        }
        for (_, ty) in fields {
            if !self.field_type(ty) {
                return Err("field-type");
            }
        }
        if self.declarations.insert(*decl_id, group).is_some() {
            return Err("duplicate");
        }
        // The nested class inherits the binding; its methods get their own
        // receiver. The surrounding method keeps its receiver after the decl.
        let scope = Frame {
            outer: group,
            local: frame.local,
            ..Frame::default()
        };
        if let Some(ctor) = ctor {
            if !ctor.params.is_empty() || !self.ast.field_init_synth_ctors.contains(name) {
                return Err("ctor");
            }
            self.prefix(&ctor.body, name, *decl_id, fields, scope)?;
        }
        for (list, receiver) in [(methods, 0), (static_methods, *decl_id)] {
            for method in list {
                if method.return_type.is_some()
                    || !method.params.is_empty()
                    || !method.type_params.is_empty()
                    || method.accessor_kind.is_some()
                    || method.is_abstract
                    || method.visibility != Visibility::Public
                {
                    return Err("parameters");
                }
                self.body(&method.body, Frame { receiver, ..scope }, Some(name))?;
            }
        }
        for init in static_init {
            match init {
                StaticInit::Field(field) if self.field_type(&field.type_ann) => {
                    self.root(
                        field.init,
                        Frame {
                            field: true,
                            ..scope
                        },
                    )?;
                }
                _ => return Err("static-block"),
            }
        }
        Ok(())
    }

    fn field_type(&self, ty: &str) -> bool {
        matches!(ty, "number" | "any" | "string" | "boolean") && self.group(ty) == 0
    }
}
