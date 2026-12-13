use crate::ast::{Expr, ExprId, PropKey, Stmt};

use super::{Frame, Proof, Verdict};

impl<'ast> Proof<'ast, '_> {
    pub(super) fn prefix(
        &mut self,
        body: &[Stmt],
        name: &'ast str,
        decl: u32,
        fields: &[(PropKey, String)],
        frame: Frame,
    ) -> Verdict {
        let mut ordinary = 0;
        for stmt in body {
            let Stmt::Expr(expr) = stmt else {
                return Err("prefix");
            };
            let Expr::Assign { target, .. } = self.get(*expr)? else {
                return Err("prefix-write");
            };
            let mut write = Frame {
                assignment: Some(*expr),
                ..frame
            };
            match self.get(*target)? {
                Expr::Member { obj, name: key } => {
                    if !matches!(self.get(*obj)?, Expr::This) {
                        return Err("not-this");
                    }
                    if fields.get(ordinary).and_then(|entry| entry.0.as_str()) != Some(key.as_str())
                        || key.starts_with("__")
                    {
                        return Err("field-name");
                    }
                    ordinary += 1;
                }
                Expr::Index { obj, index }
                    if frame.outer == 0 && fields.is_empty() && body.len() == 1 =>
                {
                    self.dynamic_prefix(name, decl, *obj, *index)?;
                    write.cast = Some(*obj);
                    write.generated_read = Some(*index);
                }
                _ => return Err("write-target"),
            }
            self.root(*expr, write)?;
        }
        if ordinary != fields.len() {
            return Err("prefix-length");
        }
        Ok(())
    }

    fn dynamic_prefix(&mut self, name: &str, decl: u32, obj: ExprId, read: ExprId) -> Verdict {
        let Expr::As { expr, ty_ann } = self.get(obj)? else {
            return Err("cast");
        };
        if ty_ann != "any" || !matches!(self.get(*expr)?, Expr::This) {
            return Err("cast-this");
        }
        let Expr::Ident(key) = self.get(read)? else {
            return Err("read");
        };
        let Some((class, sentinel, None)) =
            self.ast.class_computed_instance_fields.get(self.position)
        else {
            return Err("predecessor");
        };
        self.position += 1;
        if class != name
            || self
                .ast
                .class_computed_owner
                .get(sentinel)
                .map(Vec::as_slice)
                != Some(&[decl][..])
        {
            return Err("owner-row");
        }

        let serial = sentinel
            .strip_prefix("__ccm_")
            .and_then(|value| value.strip_suffix("__"))
            .ok_or("sentinel")?;
        if serial.parse::<u32>().is_err()
            || !serial.bytes().all(|byte| byte.is_ascii_digit())
            || (serial.len() > 1 && serial.starts_with('0'))
            || key
                .strip_prefix("__ccmk_")
                .and_then(|key| key.strip_prefix(name))
                .and_then(|suffix| suffix.strip_prefix('_'))
                != Some(serial)
        {
            return Err("generated");
        }
        if self.dynamic.insert(sentinel, class).is_some() {
            return Err("duplicate-sentinel");
        }
        Ok(())
    }
}
