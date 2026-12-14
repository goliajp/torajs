//! Proves which class a reference or static receiver belongs to before renaming.
use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId, Stmt, desugar_async_sm_walk::visit_expr_children};

mod coverage;
mod prefix;
#[cfg(test)]
mod tests;
mod walk;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SiteKind {
    Reference,
    StaticReceiver,
}

#[derive(Default)]
pub(super) struct RenameScope {
    started: bool,
    plan: Option<Plan>,
}

impl RenameScope {
    pub(super) fn rename_slot(
        &mut self,
        ast: &Ast,
        lib: &[Stmt],
        offset: usize,
        index: usize,
        first_shadowing_class: Option<u32>,
        closed_request: bool,
    ) {
        let first = !std::mem::replace(&mut self.started, true);
        let Stmt::ClassDecl { decl_id, .. } = &lib[index] else {
            return;
        };
        // Prove the whole batch at the first ordinary rename, while all
        // declarations and reference registrations still use source names.
        if first && closed_request && first_shadowing_class == Some(*decl_id) {
            let mut plan = Plan::default();
            let result = prove(ast, lib, offset, &mut plan);
            if result.is_ok() {
                self.plan = Some(plan);
            } else {
                drop(plan);
            }
        }
        if let Some(plan) = self.plan.as_mut()
            && let Some(state @ GroupState::HasLocalUse) = plan.groups.get_mut(decl_id)
        {
            *state = GroupState::Renaming;
        }
    }

    pub(super) fn keeps_local(&self, expr: ExprId, kind: SiteKind) -> bool {
        let Some(plan) = &self.plan else {
            return false;
        };
        let Some(site) = plan.sites.get(&expr) else {
            return false;
        };
        if site.kind != kind || plan.groups.get(&site.group) != Some(&GroupState::Renaming) {
            return false;
        }
        site.owner != site.group
    }
}

type Verdict = Result<(), &'static str>;

#[derive(Default, PartialEq, Eq)]
enum GroupState {
    #[default]
    NoLocalUse,
    HasLocalUse,
    Renaming,
}

struct Site {
    group: u32,
    owner: u32,
    kind: SiteKind,
}

#[derive(Default)]
struct Plan {
    groups: HashMap<u32, GroupState>,
    sites: HashMap<ExprId, Site>,
}

#[derive(Default)]
struct ExprBits(Vec<u64>);

impl ExprBits {
    fn contains(&self, expr: ExprId) -> bool {
        self.0[expr.0 as usize / 64] & (1 << (expr.0 % 64)) != 0
    }

    fn insert(&mut self, expr: ExprId) -> Verdict {
        let word = expr.0 as usize / 64;
        if word >= self.0.len() {
            return Err("bound");
        }
        if self.contains(expr) {
            return Err("shared");
        }
        self.0[word] |= 1 << (expr.0 % 64);
        Ok(())
    }
}

#[derive(Clone, Copy, Default)]
struct Frame {
    outer: u32,
    local: u32,
    receiver: u32,
    before_local: bool,
    key_root: bool,
    field: bool,
    assignment: Option<ExprId>,
    cast: Option<ExprId>,
    generated_read: Option<ExprId>,
}

struct Proof<'ast, 'plan> {
    ast: &'ast Ast,
    plan: &'plan mut Plan,
    names: HashMap<&'ast str, u32>,
    declarations: HashMap<u32, u32>,
    seen: ExprBits,
    incoming: ExprBits,
    dynamic: HashMap<&'ast str, &'ast str>,
    floor: usize,
    position: usize,
}

fn children(ast: &Ast, expr: ExprId, mut visit: impl FnMut(ExprId)) {
    visit_expr_children(ast, expr, &mut visit);
    if let Expr::InstanceOf { rhs, .. } = ast.get_expr(expr) {
        visit(*rhs);
    }
}

fn prove<'ast>(ast: &'ast Ast, lib: &'ast [Stmt], offset: usize, plan: &mut Plan) -> Verdict {
    let mut names = HashMap::new();
    let mut imports = 0;
    for stmt in &ast.stmts {
        match stmt {
            Stmt::ImportDecl {
                type_only: false,
                deferred: false,
                default: None,
                namespace: None,
                named,
                type_named,
                attributes,
                ..
            } if named.is_empty() && type_named.is_empty() && attributes.is_empty() => imports += 1,
            Stmt::ClassDecl {
                name,
                ctor: None,
                parent: None,
                is_abstract: false,
                methods,
                static_methods,
                fields,
                static_init,
                type_params,
                ..
            } if methods.is_empty()
                && static_methods.is_empty()
                && fields.is_empty()
                && static_init.is_empty()
                && type_params.is_empty() =>
            {
                names.insert(name.as_str(), 0);
            }
            _ => return Err("entry"),
        }
    }
    if imports != 1
        || ast.census.eval
        || ast.has_with_stmt
        || ast.dyn_import_present
        || ast.import_meta_present
        || !ast.source_dunder_idents.is_empty()
    {
        return Err("graph");
    }
    if !ast.member_visibility.is_empty()
        || !ast.private_elements.is_empty()
        || !ast.explicit_ctor_classes.is_empty()
        || !ast.field_modifiers.readonly.is_empty()
        || !ast.async_ssa.async_methods.is_empty()
    {
        return Err("metadata");
    }
    for stmt in lib {
        if let Stmt::ClassDecl { name, decl_id, .. } = stmt
            && let Some(group) = names.get_mut(name.as_str())
        {
            if *group != 0 {
                return Err("top-duplicate");
            }
            *group = *decl_id;
        }
    }
    let bitmap = || ExprBits(vec![0; ast.exprs.len().div_ceil(64)]);
    let mut proof = Proof {
        ast,
        plan,
        names,
        declarations: HashMap::new(),
        seen: bitmap(),
        incoming: bitmap(),
        dynamic: HashMap::new(),
        floor: offset,
        position: 0,
    };
    proof.check(lib)
}
