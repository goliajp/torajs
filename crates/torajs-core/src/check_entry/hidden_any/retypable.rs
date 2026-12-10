//! The functions whose return a check round may retype `any`.

use std::collections::{HashMap, HashSet};

use super::fn_slots::{Guarded, SlotFlow, fn_slot_values};
use crate::ast::type_ann::{array, kw, marker};
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::Type;
use crate::check_stmt_let_decl::held_any::family::heap_family;
use crate::check_stmt_let_decl::held_any::store::held;

/// The functions whose return a round may retype `any`: a declaration,
/// a static method or a lifted closure declared with a return
/// [`ObjectTypes::ret_held`] takes, or with no annotation, and only
/// ever called by name or handed to a fn-typed slot
/// ([`called_by_name_only`]). A generator or
/// an async function answers an object of its own and keeps its face.
pub(super) fn retypable_returns(
    ast: &Ast,
    allow: &dyn Fn(&Guarded) -> bool,
) -> (HashSet<String>, SlotFlow) {
    let mut out = HashSet::new();
    let objects = ObjectTypes::of(ast);
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::FnDecl {
            name,
            return_type,
            is_generator: false,
            ..
        } = s
            && (!name.starts_with("__")
                || name.starts_with("__closure_")
                || name.starts_with("__sm_"))
            && !ast.async_fns.contains(name)
            && return_type.as_deref().is_none_or(|a| objects.ret_held(a))
        {
            out.insert(name.clone());
        }
    });
    let flow = fn_slot_values(ast, allow);
    let by_name = called_by_name_only(ast, &flow.values);
    out.retain(|f| by_name.contains(f));
    (out, flow)
}

/// The object types a program declares: its classes, and its declared
/// types of fields (an interface, an alias of an object type literal).
/// A slot of one reads the value at the layout's offsets. A builtin
/// class, a type parameter and a compiler-made type are not among them.
pub(super) struct ObjectTypes(HashSet<String>);

impl ObjectTypes {
    pub(super) fn of(ast: &Ast) -> Self {
        let decls = ast.stmts.iter().filter_map(|s| match s {
            Stmt::TypeDecl { name, .. } => Some(name),
            _ => None,
        });
        let names = (ast.class_parents.keys().chain(decls))
            .filter(|n| !n.starts_with("__"))
            .cloned()
            .collect();
        ObjectTypes(names)
    }

    /// Whether `ann` spells an object type: one of these, an
    /// instantiation of a generic one (`Box<number>`), or an object
    /// type literal, with or without `| undefined`. A promise, a
    /// function type and an array are not.
    pub(super) fn holds(&self, ann: &str) -> bool {
        let base = crate::ast::type_ann::nullish::strip_nullish(ann).trim();
        if marker::is_inlobj(base) {
            return !marker::is_empty_inlobj(base);
        }
        let name = base.split('<').next().unwrap_or(base);
        (name.len() == base.len() || base.ends_with('>')) && self.0.contains(name)
    }

    /// Whether a return declared `ann` may be retyped to hold what it
    /// returns: a `number`, a `string`, a `boolean`, an object type, one
    /// of the heap types other than a promise, or an array of an object
    /// type, a class or a heap type some arrays down
    /// (`crate::check_stmt_let_decl::held_any::store`).
    pub(super) fn ret_held(&self, ann: &str) -> bool {
        if matches!(ann, kw::NUMBER | kw::STRING | kw::BOOLEAN) || self.holds(ann) {
            return true;
        }
        let base = crate::ast::type_ann::nullish::strip_nullish(ann).trim();
        let none = (&HashMap::new(), &HashMap::new());
        match crate::check_type_ann::resolve_type_ann_decl(base, none.0, &[], none.1) {
            Some(Type::Promise(_)) => false,
            Some(t @ Type::Array(_)) => held(&&t) || self.holds_elem(base),
            Some(t) => heap_family(&t),
            None => self.holds_elem(base),
        }
    }

    /// [`Self::ret_held`] for a method's return: as there, but a heap
    /// type held whole only as an array of it, so a method answering a
    /// heap value keeps its declared return.
    pub(super) fn method_ret_held(&self, ann: &str) -> bool {
        let base = crate::ast::type_ann::nullish::strip_nullish(ann).trim();
        let array = array::array_elem_spelled(base.trim_start_matches("readonly ").trim());
        self.ret_held(ann)
            && (matches!(ann, kw::NUMBER | kw::STRING | kw::BOOLEAN)
                || self.holds(ann)
                || array.is_some())
    }

    /// Whether `base` spells an array of one of these some arrays down.
    fn holds_elem(&self, base: &str) -> bool {
        let Some(el) = array::array_elem_spelled(base.trim_start_matches("readonly ").trim())
        else {
            return false;
        };
        let el = el.trim();
        let el = (el.strip_prefix('(').and_then(|e| e.strip_suffix(')'))).unwrap_or(el);
        let el = crate::ast::type_ann::nullish::strip_nullish(el.trim()).trim();
        self.holds(el) || self.holds_elem(el)
    }

    /// Whether a member declared `ann` is held by a slot laid out by it:
    /// an object type, or a function type.
    pub(super) fn held(&self, ann: &str) -> bool {
        self.holds(ann) || crate::ast::is_fn_like_ann(ann)
    }
}

/// The names the functions `fns` are read by: their own, and the
/// binding with no annotation a closure among them initializes.
pub(super) fn roots(ast: &Ast, fns: &HashMap<String, String>) -> Vec<String> {
    let mut out: Vec<String> = fns.keys().cloned().collect();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::LetDecl { name, init, .. } = s
            && let Expr::Closure { fn_name, .. } = ast.get_expr(*init)
            && fns.contains_key(fn_name)
        {
            out.push(name.clone());
        }
    });
    out
}

/// The functions only ever called by name, or handed to a fn-typed
/// slot whose calls follow the face of what it holds: the initializer
/// of a binding annotated with a function type (`const h: (x: number)
/// => number = q`, the let lane's face census) or the argument of a
/// declared function's fn-typed parameter (`run(q)`, the parameter
/// census), whose calls then answer what `q` returns. A function that
/// flows on as a value anywhere else may land in a slot typed with its
/// declared return (an array, a field, a builtin's callback), whose
/// callers read that return; retyping it would take the function out
/// of the slot. A closure that initializes a binding with no annotation
/// is called by name when every read of that binding is a call, and
/// one that is itself the callee of a call (`((): string => v)()`)
/// flows nowhere else. A closure of the same function that is neither
/// counts as a value.
fn called_by_name_only(ast: &Ast, slot_values: &HashSet<ExprId>) -> HashSet<String> {
    let mut direct: HashSet<ExprId> = HashSet::new();
    for e in &ast.exprs {
        if let Expr::Call { callee, .. } = e {
            direct.insert(*callee);
        }
    }
    let callees: HashSet<ExprId> = slot_values.union(&direct).copied().collect();
    // closure → the bindings it initializes
    let mut bound: HashMap<ExprId, String> = HashMap::new();
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::LetDecl {
            name,
            type_ann: None,
            init,
            ..
        } = s
            && let Expr::Closure { .. } = ast.get_expr(*init)
        {
            bound.insert(*init, name.clone());
        }
    });
    let (mut called, mut values) = (HashSet::new(), HashSet::new());
    let mut names: HashMap<&str, Vec<&str>> = HashMap::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        let eid = ExprId(i as u32);
        match e {
            Expr::Ident(n) if callees.contains(&eid) => {
                called.insert(n.as_str());
            }
            Expr::Ident(n) => {
                values.insert(n.as_str());
            }
            Expr::Closure { fn_name, .. } => match bound.get(&eid) {
                Some(b) => names.entry(fn_name).or_default().push(b),
                None if direct.contains(&eid) => {
                    called.insert(fn_name.as_str());
                }
                None => {
                    values.insert(fn_name.as_str());
                }
            },
            _ => {}
        }
    }
    let mut out = HashSet::new();
    for f in called.iter().chain(names.keys()) {
        let mut all = names.get(f).cloned().unwrap_or_default();
        all.push(*f);
        if all.iter().all(|n| !values.contains(n)) && all.iter().any(|n| called.contains(n)) {
            out.insert(f.to_string());
        }
    }
    out
}
