//! The types a documentation page prints for declarations written
//! without one. The checker runs over one file desugared as the
//! language server's diagnostics desugar it, without cross-file
//! resolution; each expression is then looked up by the id it has in
//! the file as parsed, and only where the desugared file still holds a
//! like expression under that id (a `new C()` the class desugar made a
//! factory call counts as one). A value made from an import is unknown
//! (`None`, see [`unseen`]). A value the checker types `any` for any
//! other reason prints `any`.
//!
//! What a declaration's type is follows tsc's declaration emit: a
//! `const` whose initializer has a single literal type has that type
//! (`const x = 1` is `1`, so is `const c2 = x`, see [`fresh`]), any
//! other binding the widened type of its initializer (`let y = 1` is
//! `number`, so is `const z = c ? 1 : 2`), one without an initializer
//! `any`, and one initialized by a top-level function's name is
//! `typeof` that function; a function returns the union of what its
//! returns give, literals kept unless there is only one (`return "a"`
//! is `string`, `return true` and `return 1` are `true | 1`), plus
//! `undefined` when a `return;` gives none, `void` when no return gives
//! a value, and an async one the `Promise` of what its returns await
//! to; an unannotated parameter is `any`, or the widened type of its
//! default. A union is written in tsc's order, and not at all when that
//! order depends on which of its types tsc made first (see
//! [`render`]: `return 1` and `return "x"` is `"x" | 1` to tsc).

mod fresh;
mod nested;
mod render;
mod unseen;

use std::collections::{HashMap, HashSet};
use std::mem::discriminant;

use crate::ast::{Ast, Expr, ExprId, Param, Stmt};
use crate::check::Type;

use fresh::{Fresh, Scope, Top, Val};
use nested::{names_class, nested_classes};
use render::{type_to_ts, type_to_ts_with};
use unseen::Unseen;

pub struct DocTypes {
    types: HashMap<ExprId, Type>,
    unseen: Unseen,
    /// the file's top-level function declarations
    fns: HashSet<String>,
    tops: HashMap<String, Top>,
    /// the classes the file declares that a declaration file cannot
    /// name: one nested in a function or a class, see [`nested::nested_classes`]
    nested: HashSet<String>,
}

impl DocTypes {
    /// The types of `ast`, a file parsed on its own, read off
    /// `checked`, the same file desugared for the checker; `None` when
    /// the desugar refused it, and nothing is typed. Nothing is typed
    /// either when `checked` holds what the checker panics on.
    pub fn of(ast: &Ast, checked: Option<&Ast>) -> DocTypes {
        let mut fns = HashSet::new();
        let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
        while let Some(s) = stack.pop() {
            match s {
                Stmt::FnDecl { name, .. } => {
                    fns.insert(name.clone());
                }
                Stmt::ExportDecl { inner: Some(i), .. } => stack.push(i),
                Stmt::Multi(list) => stack.extend(list.iter()),
                _ => {}
            }
        }
        let types = checked
            .filter(|c| !stops_the_checker(c))
            .map_or_else(HashMap::new, |c| {
                let mut types = crate::check_entry::collect_decl_types(c);
                types.retain(|eid, _| {
                    (eid.0 as usize) < ast.exprs.len()
                        && same_slot(ast.get_expr(*eid), c.get_expr(*eid))
                });
                types
            });
        DocTypes {
            types,
            unseen: Unseen::of(ast),
            fns,
            tops: fresh::tops(&ast.stmts),
            nested: nested_classes(ast),
        }
    }

    /// The type of `eid`, in a function whose parameters are
    /// `params`, unless it is made from an unseen value.
    fn of_expr(&self, ast: &Ast, eid: ExprId, params: &[Param]) -> Option<Type> {
        if self.unseen.reads(ast, eid, params) {
            return None;
        }
        let t = tidy(self.types.get(&eid)?.clone());
        // tsc spells the instance of a class no declaration can name by
        // its shape, which the checker's nominal type does not keep
        (!names_class(&t, &|c| {
            c.starts_with(crate::ast::desugar_names::CLASS_EXPR) || self.nested.contains(c)
        }))
        .then_some(t)
    }

    /// The type of the binding `init` initializes, `is_const` for a
    /// `const` one.
    pub fn binding(&self, ast: &Ast, init: ExprId, is_const: bool) -> Option<String> {
        // tsc gives a binding declared without an initializer `any`
        if let Expr::Uninit = ast.get_expr(init) {
            return Some("any".to_string());
        }
        let sc = Scope::top();
        match self.fresh(ast, init, &sc, 0) {
            Fresh::Unknown => None,
            Fresh::Lit(v) if is_const && !matches!(v, Val::Null | Val::Undefined) => v.spelled(),
            // the checker may fold a conditional of literals of two kinds
            // to the any lane
            _ => match self.arms(ast, init, &sc) {
                Some(ts) if ts.len() > 1 => type_to_ts(&Type::union_of(ts).erase_literals()),
                _ => self.spelled(ast, init),
            },
        }
    }

    /// The widened type of the value `eid` as tsc spells it: a
    /// top-level function's name is `typeof` it, also as an array's
    /// elements and as an object's field, and a function expression's
    /// parameters keep their names.
    fn spelled(&self, ast: &Ast, eid: ExprId) -> Option<String> {
        let typeof_fn = |e: ExprId| match ast.get_expr(e) {
            Expr::Ident(n) if self.fns.contains(n) => Some(format!("typeof {n}")),
            _ => None,
        };
        if let Some(t) = typeof_fn(eid) {
            return Some(t);
        }
        if let Expr::Array(elems) = ast.get_expr(eid)
            && !elems.is_empty()
            && let Some(names) = elems
                .iter()
                .map(|e| typeof_fn(*e))
                .collect::<Option<Vec<_>>>()
        {
            let mut members: Vec<String> = Vec::with_capacity(names.len());
            for n in names {
                if !members.contains(&n) {
                    members.push(n);
                }
            }
            return Some(format!("({})[]", members.join(" | ")));
        }
        let t = self.of_expr(ast, eid, &[])?.erase_literals();
        match ast.get_expr(eid) {
            Expr::ArrowFn { params, .. }
                if !params.iter().any(|p| p.name.starts_with(['{', '['])) =>
            {
                let names = params.iter().map(|p| p.name.clone()).collect();
                type_to_ts_with(&t, names, HashMap::new())
            }
            Expr::ObjectLit { fields } => {
                let mut spelled = HashMap::new();
                for (k, v) in fields {
                    let s = match ast.get_expr(*v) {
                        Expr::ArrowFn { .. } => self.spelled(ast, *v),
                        _ => typeof_fn(*v),
                    };
                    if let Some(s) = s {
                        spelled.insert(k.lossy().into_owned(), s);
                    }
                }
                type_to_ts_with(&t, Vec::new(), spelled)
            }
            _ => type_to_ts(&t),
        }
    }

    /// The type of parameter `p` as a caller sees it, when the program
    /// wrote none: the widened type of its default, else `any` (`any[]`
    /// for a rest parameter). `None` for a destructuring pattern, whose
    /// type is the pattern's shape. `params` are the function's.
    pub fn param(&self, ast: &Ast, p: &Param, params: &[Param]) -> Option<String> {
        if p.name.starts_with(['{', '[']) {
            return None;
        }
        match p.default {
            Some(d) => type_to_ts(&self.of_expr(ast, d, params)?.erase_literals()),
            None if p.is_rest => Some("any[]".to_string()),
            None => Some("any".to_string()),
        }
    }

    /// The return type the body of a function with the parameters
    /// `params` gives, `is_async` wrapping it in
    /// `Promise`. `None` when a returned value has no type, or when the
    /// body may run off its end after returning a value somewhere (the
    /// type would then also hold `undefined`, which takes the control
    /// flow to see). An arrow or function expression (`expression`)
    /// that returns nothing and ends in a throw on every path returns
    /// `never`, as tsc infers it; a function declaration `void`.
    pub fn returns(
        &self,
        ast: &Ast,
        params: &[Param],
        body: &[Stmt],
        is_async: bool,
        expression: bool,
    ) -> Option<String> {
        let rets = crate::ast_collect_fn_closure_target::fn_returns(body);
        let t = if rets.is_empty() {
            if expression && crate::ast::body_never_completes(body) {
                Type::Never
            } else {
                Type::Void
            }
        } else {
            if !body.last().is_some_and(ends) {
                return None;
            }
            let sc = Scope::of_fn(params, body);
            let mut members = Vec::with_capacity(rets.len() + 1);
            for r in rets {
                // the literals a return gives stay in the union, which
                // the checker's type of a `const` read has widened
                let ts = match self.arms(ast, r, &sc) {
                    Some(ts) => ts,
                    None => match self.fresh(ast, r, &sc, 0) {
                        Fresh::Unknown => return None,
                        _ => vec![self.of_expr(ast, r, params)?],
                    },
                };
                members.extend(
                    ts.into_iter()
                        .map(|t| if is_async { awaited(t) } else { t }),
                );
            }
            if returns_nothing(body) {
                members.push(Type::Undefined);
            }
            match Type::union_of(members) {
                Type::Literal(l) => l.base(),
                t => t,
            }
        };
        let t = if is_async {
            Type::Promise(Box::new(t))
        } else {
            t
        };
        type_to_ts(&t)
    }
}

/// Is `b`, the expression the desugared file holds under some id, the
/// expression `a` the parsed file holds under it, or the one a desugar
/// put in its place? A `new` becomes a factory call, a `this` the
/// receiver parameter's name, a function expression the lifted
/// function or a closure over it.
/// A name stays the same name (`arguments` excepted, which a desugar
/// renames to its alias) and a call keeps its callee.
fn same_slot(a: &Expr, b: &Expr) -> bool {
    match (a, b) {
        (Expr::Ident(x), Expr::Ident(y)) => x == y || x == "arguments",
        (Expr::UndefSlot(x), Expr::UndefSlot(y)) => x == y,
        (Expr::Ident(x), Expr::UndefSlot(_)) => x == "arguments",
        (Expr::UndefSlot(_), Expr::Ident(_)) => false,
        (Expr::Call { callee: x, .. }, Expr::Call { callee: y, .. }) => x == y,
        _ => {
            discriminant(a) == discriminant(b)
                || matches!(
                    (a, b),
                    (
                        Expr::New { .. },
                        Expr::Call { .. } | Expr::NewDynamic { .. }
                    ) | (Expr::This, Expr::Ident(_) | Expr::UndefSlot(_))
                        | (
                            Expr::ArrowFn { .. },
                            Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Closure { .. }
                        )
                )
        }
    }
}

/// Does the desugared `ast` hold what the checker panics on, which ends
/// the process (the binary aborts on a panic)? A class the class
/// desugar declined (one nested in a function, reading its locals), a
/// `this` or a `super(...)` no desugar rewrote.
fn stops_the_checker(ast: &Ast) -> bool {
    if ast
        .exprs
        .iter()
        .any(|e| matches!(e, Expr::This | Expr::Super { .. }))
    {
        return true;
    }
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::ClassDecl { .. } = s {
            return true;
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    false
}

/// The type an `await` of a value of type `t` gives.
fn awaited(t: Type) -> Type {
    match t {
        Type::Promise(v) => awaited(*v),
        Type::Union(ms) => Type::union_of(ms.into_iter().map(awaited)),
        Type::Nullable(v, n) => Type::Nullable(Box::new(awaited(*v)), n),
        t => t,
    }
}

/// `t` without the `any` members a narrowed union carries, at any
/// depth: such a member only keeps a value on the any lane
/// (`Type::union_narrowed`); an `any` value would have absorbed the
/// union, so it is not one of the value's types.
fn tidy(t: Type) -> Type {
    let b = |t: Box<Type>| Box::new(tidy(*t));
    match t {
        Type::Union(ms) => Type::union_of(ms.into_iter().filter(|m| *m != Type::Any).map(tidy)),
        Type::Array(e) => Type::Array(b(e)),
        Type::Promise(e) => Type::Promise(b(e)),
        Type::Rest(e) => Type::Rest(b(e)),
        Type::Nullable(e, n) => Type::Nullable(b(e), n),
        Type::Map(k, v) => Type::Map(b(k), b(v)),
        Type::Dict(k, v) => Type::Dict(b(k), b(v)),
        Type::Function(ps, r) => Type::Function(ps.into_iter().map(tidy).collect(), b(r)),
        Type::Struct(fields) => Type::Struct(fields.map_types(tidy)),
        t => t,
    }
}

/// Does a `return;` in `body`, outside its nested functions, give
/// no value?
fn returns_nothing(body: &[Stmt]) -> bool {
    let mut stack: Vec<&Stmt> = body.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::Return(None) => return true,
            Stmt::FnDecl { .. } => {}
            _ => crate::ast_closure_param_tag::push_child_stmts(s, &mut stack),
        }
    }
    false
}

/// A statement no path runs past the end of.
fn ends(s: &Stmt) -> bool {
    match s {
        Stmt::Return(_) | Stmt::Throw(_) => true,
        Stmt::Block(list) => list.last().is_some_and(ends),
        Stmt::If {
            then_branch,
            else_branch: Some(e),
            ..
        } => ends(then_branch) && ends(e),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::same_slot;
    use crate::ast::{Expr, ExprId};

    /// What the desugared file holds under an id that is not the parsed
    /// expression's slot gives that expression no type.
    #[test]
    fn a_renamed_name_or_another_callee_is_not_the_same_slot() {
        let id = |n: &str| Expr::Ident(n.to_string());
        let call = |c: u32| Expr::Call {
            callee: ExprId(c),
            args: Vec::new(),
        };
        assert!(same_slot(&id("a"), &id("a")));
        assert!(!same_slot(&id("a"), &id("b")));
        assert!(same_slot(&id("arguments"), &id("__arguments")));
        assert!(same_slot(&Expr::This, &id("__this")));
        assert!(same_slot(&call(3), &call(3)));
        assert!(!same_slot(&call(3), &call(4)));
        assert!(!same_slot(&id("a"), &call(3)));
    }

    /// A slot's own undefined, which a desugar puts where the parsed file
    /// read a name, keeps the slot it took over.
    #[test]
    fn an_undefined_slot_keeps_the_slot_it_took_over() {
        let id = |n: &str| Expr::Ident(n.to_string());
        let slot = |a: &str| Expr::UndefSlot(a.to_string());
        let arrow = Expr::ArrowFn {
            params: Vec::new(),
            return_type: None,
            body: Vec::new(),
        };
        assert!(same_slot(&slot("number"), &slot("number")));
        assert!(!same_slot(&slot("number"), &slot("string")));
        assert!(same_slot(&id("arguments"), &slot("number")));
        assert!(!same_slot(&slot("number"), &id("x")));
        assert!(same_slot(&Expr::This, &slot("number")));
        assert!(same_slot(&arrow, &slot("number")));
    }
}
