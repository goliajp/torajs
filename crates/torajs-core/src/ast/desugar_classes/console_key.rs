use std::collections::{HashMap, HashSet};

use super::{Ast, Expr, ExprId, Param, StaticInit, Stmt, print_call, safe_builtin_member};
use crate::ast::{
    class_computed_owner::owns,
    desugar_async_sm_walk::visit_expr_children,
    desugar_with::walk::{stmt_children_ref, stmt_exprs},
    dynamic_code::names_code_global,
};

pub(super) fn rewrite(ast: &mut Ast) {
    for (original, key) in proven_keys(ast).0 {
        let right = ast.add_expr(Expr::String("undefined".into()));
        let sequence = ast.add_expr(Expr::Sequence {
            left: original,
            right,
        });
        ast.class_computed_keys.insert(key, sequence);
    }
}

type Key = (String, String);

#[derive(Default)]
struct Visits {
    keys: usize,
    expressions: usize,
    statements: usize,
    edges: usize,
}

fn proven_keys(ast: &Ast) -> (Vec<(ExprId, Key)>, Visits) {
    let mut visits = Visits::default();
    if !ast.census.closed_console_modules
        || ast.sloppy_script_goal
        || ast.has_with_stmt
        || ast.census.eval
        || ast.census.process
        || ast.import_meta_present
        || !ast.source_dunder_idents.is_empty()
        || ast.census.constructor_key
        || ast.census.binds_builtin_name
        || ast.units.on
    {
        return (Vec::new(), visits);
    }
    let mut keys: Vec<_> = ast
        .class_computed_keys
        .iter()
        .filter_map(|(key, &expr)| {
            visits.keys += 1;
            print_call(ast, expr).map(|_| (expr, key))
        })
        .collect();
    if keys.is_empty() {
        return (Vec::new(), visits);
    }
    let mut proof = Proof {
        ast,
        uses: vec![0; ast.exprs.len()],
        verified: vec![false; ast.exprs.len()],
        keys_by_owner: HashMap::new(),
        field_parts: HashSet::new(),
        named: HashMap::new(),
        computed_fields: ast
            .class_computed_instance_fields
            .iter()
            .map(|(class, sentinel, _)| (class.clone(), sentinel.clone()))
            .collect(),
        visits,
    };
    if !proof.check() {
        return (Vec::new(), proof.visits);
    }
    keys.sort_unstable_by(|(left, a), (right, b)| left.0.cmp(&right.0).then(a.cmp(b)));
    (
        keys.into_iter()
            .map(|(id, key)| (id, key.clone()))
            .collect(),
        proof.visits,
    )
}

struct Proof<'a> {
    ast: &'a Ast,
    uses: Vec<u8>,
    verified: Vec<bool>,
    keys_by_owner: HashMap<u32, Vec<ExprId>>,
    field_parts: HashSet<ExprId>,
    named: HashMap<&'a str, usize>,
    computed_fields: HashSet<Key>,
    visits: Visits,
}

impl<'a> Proof<'a> {
    fn check(&mut self) -> bool {
        if !self.class_roots()
            || !self.scope(&self.ast.stmts, &[])
            || !self.keys_by_owner.is_empty()
        {
            return false;
        }
        // count even detached arena edges so a copied parent cannot give a
        // member, receiver or compiler-generated target another use.
        for i in 0..self.ast.exprs.len() {
            self.visits.expressions += 1;
            children(self.ast, ExprId(i as u32), |child| self.edge(child));
        }
        let (mut console_reads, mut proven_reads) = (0, 0);
        for (i, expr) in self.ast.exprs.iter().enumerate() {
            let id = ExprId(i as u32);
            match expr {
                Expr::Ident(n) => {
                    console_reads += usize::from(n == "console");
                    if matches!(n.as_str(), "globalThis" | "self" | "global")
                        || (n.starts_with("__ccmk_") && !self.field_parts.contains(&id))
                    {
                        return false;
                    }
                }
                Expr::ArrowFn { .. } | Expr::Closure { .. } => return false,
                _ => {}
            }
            // each approved read has one incoming member edge and that member
            // has one incoming call edge, so it contributes to the count once.
            if let Some((member, console)) = print_call(self.ast, id)
                && self.once(id)
                && self.once(member)
                && self.once(console)
            {
                proven_reads += 1;
            }
        }
        console_reads == proven_reads && self.field_parts.iter().all(|&id| self.once(id))
    }

    fn edge(&mut self, id: ExprId) {
        self.visits.edges += 1;
        let uses = &mut self.uses[id.0 as usize];
        *uses = uses.saturating_add(1);
    }

    fn once(&self, id: ExprId) -> bool {
        self.uses[id.0 as usize] == 1
    }

    fn class_roots(&mut self) -> bool {
        let keys = self
            .ast
            .class_computed_keys
            .iter()
            .map(|((_, s), &key)| (s, key));
        let inits = self
            .ast
            .class_computed_static_fields
            .iter()
            .map(|(_, s, init)| (s, *init));
        for (sentinel, id) in keys.chain(inits) {
            self.edge(id);
            let Some([owner]) = self
                .ast
                .class_computed_owner
                .get(sentinel)
                .map(Vec::as_slice)
            else {
                return false;
            };
            self.keys_by_owner.entry(*owner).or_default().push(id);
        }
        true
    }

    fn scope(&mut self, body: &'a [Stmt], params: &'a [Param]) -> bool {
        let local: Vec<_> = params.iter().map(|p| p.name.as_str()).collect();
        if !self.bind(&local) {
            return false;
        }
        if !params
            .iter()
            .filter_map(|p| p.default)
            .all(|e| self.root(e))
        {
            return false;
        }
        let mut declarations = Vec::new();
        for s in body {
            declaration_names(s, &mut declarations);
        }
        if !self.bind(&declarations) {
            return false;
        }
        let ok = body.iter().all(|stmt| self.stmt(stmt));
        self.unbind(&declarations);
        self.unbind(&local);
        ok
    }

    fn bind(&mut self, names: &[&'a str]) -> bool {
        if names.iter().any(|&name| !safe_binding(name)) {
            return false;
        }
        for &name in names {
            *self.named.entry(name).or_default() += 1;
        }
        true
    }

    fn unbind(&mut self, names: &[&str]) {
        for &name in names {
            if let Some(count) = self.named.get_mut(name) {
                *count -= 1;
                if *count == 0 {
                    self.named.remove(name);
                }
            }
        }
    }

    fn stmt(&mut self, s: &'a Stmt) -> bool {
        self.visits.statements += 1;
        match s {
            Stmt::FnDecl { params, body, .. } => return self.scope(body, params),
            Stmt::ClassDecl {
                name,
                decl_id,
                parent,
                ctor,
                methods,
                static_methods,
                static_init,
                ..
            } => {
                if parent.is_some() {
                    return false;
                }
                if let Some(keys) = self.keys_by_owner.remove(decl_id)
                    && !keys.into_iter().all(|key| self.value(key, ValueUse::Other))
                {
                    return false;
                }
                if let Some(ctor) = ctor {
                    self.note_field_assignments(name, *decl_id, &ctor.body);
                    if !self.scope(&ctor.body, &ctor.params) {
                        return false;
                    }
                }
                return methods
                    .iter()
                    .chain(static_methods)
                    .all(|m| self.scope(&m.body, &m.params))
                    && static_init.iter().all(|init| match init {
                        StaticInit::Field(f) => self.root(f.init),
                        StaticInit::Block(body) => self.scope(body, &[]),
                    });
            }
            Stmt::ExportDecl {
                inner,
                default_expr,
                ..
            } => {
                return default_expr.is_none_or(|e| self.root(e))
                    && inner.as_deref().is_none_or(|s| self.stmt(s));
            }
            Stmt::Block(body) => return self.scope(body, &[]),
            Stmt::Try { catch_param, .. } if catch_param.is_some() => return false,
            Stmt::ImportDecl {
                default,
                namespace,
                named,
                deferred,
                ..
            } => {
                return !deferred
                    && default
                        .iter()
                        .chain(namespace)
                        .chain(named.iter().map(|(n, a)| a.as_ref().unwrap_or(n)))
                        .all(|n| safe_binding(n));
            }
            Stmt::ForOf {
                forin_obj,
                var_name,
                src_ident,
                i_ident,
                ..
            } if [var_name, src_ident, i_ident]
                .into_iter()
                .any(|n| !safe_binding(n))
                || forin_obj.is_some_and(|object| !self.root(object)) =>
            {
                return false;
            }
            Stmt::For { .. }
            | Stmt::ForOfSplitIter { .. }
            | Stmt::Switch { .. }
            | Stmt::UsingDecl { .. }
            | Stmt::Yield(_)
            | Stmt::YieldInto { .. }
            | Stmt::AmbientDecl { .. } => return false,
            Stmt::LetDecl { .. }
            | Stmt::Multi(_)
            | Stmt::Expr(_)
            | Stmt::If { .. }
            | Stmt::While { .. }
            | Stmt::DoWhile { .. }
            | Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::Labeled { .. }
            | Stmt::Throw(_)
            | Stmt::Try { .. }
            | Stmt::ForOf { .. }
            | Stmt::TypeDecl { .. }
            | Stmt::Return(_) => {}
        }
        stmt_exprs(s).into_iter().all(|e| self.root(e))
            && stmt_children_ref(s).into_iter().all(|s| self.stmt(s))
    }

    fn root(&mut self, id: ExprId) -> bool {
        self.edge(id);
        self.value(id, ValueUse::Other)
    }

    fn value(&mut self, id: ExprId, usage: ValueUse) -> bool {
        let expr = self.ast.get_expr(id);
        match expr {
            Expr::Ident(name) => {
                return match name.as_str() {
                    "console" | "JSON" | "Object" => matches!(usage, ValueUse::BuiltinReceiver),
                    "undefined" => true,
                    _ => self.field_parts.contains(&id) || self.named.contains_key(name.as_str()),
                };
            }
            Expr::String(_)
            | Expr::Number(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::BigInt { .. }
            | Expr::Uninit
            | Expr::This
            | Expr::UndefSlot(_)
            | Expr::Regex { .. }
            | Expr::Elision => return true,
            _ => {}
        }
        if std::mem::replace(&mut self.verified[id.0 as usize], true) {
            return false;
        }
        match expr {
            Expr::Call { callee, args } => {
                return self.value(*callee, ValueUse::Callee)
                    && args.iter().all(|&a| self.value(a, ValueUse::Other));
            }
            Expr::Member { obj, name } => {
                let use_obj = match self.ast.get_expr(*obj) {
                    Expr::Ident(n)
                        if matches!(usage, ValueUse::Callee) && safe_builtin_member(n, name) =>
                    {
                        ValueUse::BuiltinReceiver
                    }
                    _ => ValueUse::Other,
                };
                return safe_property(name) && self.value(*obj, use_obj);
            }
            Expr::Index { index, .. } => {
                if !self.field_parts.contains(&id)
                    && !match self.ast.get_expr(*index) {
                        Expr::Number(_) => true,
                        Expr::String(s) => s.as_str().is_some_and(safe_property),
                        _ => false,
                    }
                {
                    return false;
                }
            }
            Expr::Assign { .. } if self.field_parts.contains(&id) => {}
            Expr::New { class_name, .. }
                if class_name == "Error" || self.named.contains_key(class_name.as_str()) => {}
            Expr::ObjectLit { fields } => {
                if fields
                    .iter()
                    .any(|(_, v)| self.ast.objlit_computed_keys.contains_key(v))
                {
                    return false;
                }
            }
            Expr::BinOp { .. }
            | Expr::Unary { .. }
            | Expr::Array(_)
            | Expr::Ternary { .. }
            | Expr::Sequence { .. }
            | Expr::As { .. }
            | Expr::TypeOf { .. }
            | Expr::InstanceOf { .. }
            | Expr::Spread { .. }
            | Expr::Nullish { .. } => {}
            _ => return false,
        }
        let mut safe = true;
        children(self.ast, id, |child| {
            safe &= self.value(child, ValueUse::Other)
        });
        safe
    }

    fn note_field_assignments(&mut self, class: &str, owner: u32, body: &[Stmt]) {
        let has_synth_ctor = self.ast.field_init_synth_ctors.contains(class);
        if !has_synth_ctor || self.ast.explicit_ctor_classes.contains(class) {
            return;
        }
        for s in body {
            if let Stmt::Expr(assign) = s
                && let Some([target, obj, this, index]) = self.field_target(*assign, class, owner)
            {
                self.field_parts.extend([*assign, target, obj, this, index]);
            }
        }
    }

    fn field_target(&mut self, assignment: ExprId, class: &str, owner: u32) -> Option<[ExprId; 4]> {
        let Expr::Assign { target, .. } = self.ast.get_expr(assignment) else {
            return None;
        };
        let Expr::Index { obj, index } = self.ast.get_expr(*target) else {
            return None;
        };
        let Expr::As { expr, ty_ann } = self.ast.get_expr(*obj) else {
            return None;
        };
        if ty_ann != "any" || !matches!(self.ast.get_expr(*expr), Expr::This) {
            return None;
        }
        let Expr::Ident(n) = self.ast.get_expr(*index) else {
            return None;
        };
        let field = n.strip_prefix("__ccmk_")?.strip_prefix(class)?;
        let serial = field.strip_prefix('_')?;
        let sentinel = format!("__ccm_{serial}__");
        (!self.ast.source_dunder_idents.contains(n)
            && owns(self.ast, &sentinel, owner)
            && self.computed_fields.remove(&(class.to_string(), sentinel)))
        .then_some([*target, *obj, *expr, *index])
    }
}

#[derive(Clone, Copy)]
enum ValueUse {
    Other,
    Callee,
    BuiltinReceiver,
}

fn declaration_names<'a>(s: &'a Stmt, names: &mut Vec<&'a str>) {
    match s {
        Stmt::LetDecl { name, .. } | Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } => {
            names.push(name);
        }
        Stmt::Multi(body) => {
            for s in body {
                declaration_names(s, names);
            }
        }
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => declaration_names(inner, names),
        _ => {}
    }
}

fn children(ast: &Ast, id: ExprId, mut visit: impl FnMut(ExprId)) {
    if let Expr::InstanceOf { expr, rhs } = ast.get_expr(id) {
        visit(*expr);
        visit(*rhs);
    } else {
        visit_expr_children(ast, id, &mut visit);
    }
}

fn safe_binding(name: &str) -> bool {
    !matches!(name, "console" | "Object" | "JSON" | "undefined")
        && !names_code_global(name)
        && !name.starts_with("__ccmk_")
}

fn safe_property(name: &str) -> bool {
    !names_code_global(name)
        && !name.starts_with("__")
        && !matches!(
            name,
            "constructor"
                | "getOwnPropertyDescriptor"
                | "getOwnPropertyDescriptors"
                | "defineProperty"
                | "defineProperties"
                | "getPrototypeOf"
        )
}

#[cfg(test)]
mod tests;
