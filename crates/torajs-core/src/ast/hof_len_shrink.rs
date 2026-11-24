//! The shortening and element-delete writes a program spells, by name.
//!
//! §23.1.3's callback methods read `length` once and then ask
//! `HasProperty(O, k)` before every visit. On a typed-element cell
//! (`number[]`, `string[]`, …) an index below the original length
//! stops being present two ways: a shorter `length`, or `delete x[k]`
//! (the cell refuses accessors, and a sparse tail only ever forms on
//! an Any cell). The loop skips the per-step test where the width
//! analysis proves the source keeps its length
//! (`num_width::loop_stable`); everywhere else it pays it. Whether a
//! loop pays is asked in one place,
//! `ssa_lower_call_arr_ho::source_change`, and this scan is one of its
//! inputs: a site whose source a shortening write names is gated even
//! when the proof holds, and a site whose source an element delete
//! names takes the `arr_has_index` test instead of the length test.
//!
//! The program is scanned once for every length-shortening operation
//! (`x.length = …`, `x.length--`, `x.pop()` / `shift()` / `splice()`,
//! and `Object.defineProperty` / `Reflect.set`-family writes on `x`)
//! and every element delete, and the names they act on are recorded.
//! A source names one of them when it is spelled by that name, when
//! its value escapes (`let y = xs`, `f(xs)`, `xs.sort()`'s answer —
//! another name may be the same cell), or when the callback's own `O`
//! parameter carries that name. A write whose target has no name
//! (`rows[i].length = 0`, `get().pop()`) could be any cell and
//! answers yes everywhere.

use super::{Ast, Expr, ExprId, Stmt};
use std::collections::HashSet;

/// What the scan found. Empty `names` with `unknown_target` false is
/// the common case and answers "never" everywhere.
#[derive(PartialEq, Debug, Clone, Default)]
pub struct HofLenShrinks {
    /// Names (bindings or property names) some operation shortens.
    names: HashSet<String>,
    /// A shortening operation on a target with no name.
    unknown_target: bool,
    /// Names some `delete x[k]` may punch a hole into.
    hole_names: HashSet<String>,
    /// An element delete on a target with no name.
    unknown_hole_target: bool,
    /// The program spells `deleteProperty` somewhere: a delete may
    /// reach a source through a value that holds the method
    /// (`const d = Reflect.deleteProperty`).
    delete_spelled: bool,
    /// Names that appear somewhere other than as the base of a
    /// member / index access, a call's callee or an assignment
    /// target — i.e. whose value is handed on.
    escaping: HashSet<String>,
}

const SHRINKING_METHODS: [&str; 3] = ["pop", "shift", "splice"];
/// Methods that answer their receiver: a use of their result is an
/// alias of the source.
const SELF_RETURNING: [&str; 4] = ["sort", "reverse", "fill", "copyWithin"];
const DEFINE_METHODS: [&str; 4] = [
    "defineProperty",
    "defineProperties",
    "set",
    "deleteProperty",
];

pub fn collect_hof_len_shrinks(ast: &mut Ast) {
    let mut out = HofLenShrinks::default();
    let mut based: HashSet<u32> = HashSet::new();
    for e in &ast.exprs {
        note_non_escaping_children(ast, e, &mut based);
        out.delete_spelled |= match e {
            Expr::Member { name, .. } => name == "deleteProperty",
            Expr::String(k) => k.to_string_lossy_owned() == "deleteProperty",
            _ => false,
        };
        if let Some(target) = shrink_target(ast, e) {
            match name_of(ast, target) {
                Some(n) => {
                    out.names.insert(n.to_string());
                }
                None => out.unknown_target = true,
            }
        }
        if let Some(target) = hole_target(ast, e) {
            match name_of(ast, target) {
                Some(n) => {
                    out.hole_names.insert(n.to_string());
                }
                None => out.unknown_hole_target = true,
            }
        }
    }
    if !out.names.is_empty()
        || out.unknown_target
        || !out.hole_names.is_empty()
        || out.unknown_hole_target
    {
        for (i, e) in ast.exprs.iter().enumerate() {
            if let Expr::Ident(n) = e
                && !based.contains(&(i as u32))
            {
                out.escaping.insert(n.clone());
            }
            // the receiving side of a handed-on value is the same cell
            // under another name: `const d = c; d.forEach(cb)` with cb
            // shortening `c`
            if let Expr::Assign { target, value } = e
                && let Expr::Ident(n) = ast.get_expr(*target)
                && may_be_existing_cell(ast, *value)
            {
                out.escaping.insert(n.clone());
            }
        }
        note_alias_bindings(
            ast,
            &ast.stmts.iter().collect::<Vec<_>>(),
            &mut out.escaping,
        );
    }
    ast.hof_len_shrinks = out;
}

/// False only for an initializer that builds a new value, which no
/// other name can reach yet.
fn may_be_existing_cell(ast: &Ast, e: ExprId) -> bool {
    !matches!(
        ast.get_expr(e),
        Expr::Array(_)
            | Expr::ObjectLit { .. }
            | Expr::Number(_)
            | Expr::String(_)
            | Expr::Bool(_)
            | Expr::Null
    )
}

fn note_alias_bindings(ast: &Ast, stmts: &[&Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        if let Stmt::LetDecl { name, init, .. } = s
            && may_be_existing_cell(ast, *init)
        {
            out.insert(name.clone());
        }
        if let Stmt::FnDecl { body, .. } = s {
            note_alias_bindings(ast, &body.iter().collect::<Vec<_>>(), out);
        }
        note_alias_bindings(ast, &super::desugar_with::walk::stmt_children_ref(s), out);
    }
}

/// The array expression an operation shortens, if it is one.
fn shrink_target(ast: &Ast, e: &Expr) -> Option<ExprId> {
    let length_of = |t: ExprId| match ast.get_expr(t) {
        Expr::Member { obj, name } if name == "length" => Some(*obj),
        _ => None,
    };
    match e {
        Expr::Assign { target, .. } => length_of(*target),
        Expr::PostIncr { target, .. } => length_of(*target),
        Expr::Call { callee, args } => match ast.get_expr(*callee) {
            Expr::Member { obj, name } if SHRINKING_METHODS.contains(&name.as_str()) => Some(*obj),
            Expr::Member { obj, name }
                if DEFINE_METHODS.contains(&name.as_str())
                    && matches!(ast.get_expr(*obj), Expr::Ident(ns) if ns == "Object" || ns == "Reflect") =>
            {
                args.first().copied()
            }
            _ => None,
        },
        _ => None,
    }
}

/// The array an element delete may punch a hole into: `delete x[k]`
/// for any key (a string key can spell an index), and
/// `Reflect.deleteProperty(x, k)`. A named-member delete
/// (`delete x.foo`) is never an index.
fn hole_target(ast: &Ast, e: &Expr) -> Option<ExprId> {
    match e {
        Expr::Delete { expr } => match ast.get_expr(*expr) {
            Expr::Index { obj, .. } => Some(*obj),
            _ => None,
        },
        Expr::Call { callee, args } => match ast.get_expr(*callee) {
            Expr::Member { obj, name }
                if name == "deleteProperty"
                    && matches!(ast.get_expr(*obj), Expr::Ident(ns) if ns == "Reflect") =>
            {
                args.first().copied()
            }
            _ => None,
        },
        _ => None,
    }
}

/// The name a source or shrink target is spelled with: a binding, or
/// the property a member access reads (`this.items`). `as` is
/// transparent.
fn name_of(ast: &Ast, mut e: ExprId) -> Option<&str> {
    loop {
        match ast.get_expr(e) {
            Expr::As { expr, .. } => e = *expr,
            Expr::Ident(n) => return Some(n),
            Expr::Member { name, .. } => return Some(name),
            _ => return None,
        }
    }
}

fn note_non_escaping_children(ast: &Ast, e: &Expr, based: &mut HashSet<u32>) {
    match e {
        Expr::Member { obj, name } if !SELF_RETURNING.contains(&name.as_str()) => {
            based.insert(obj.0);
        }
        Expr::Index { obj, .. } => {
            based.insert(obj.0);
        }
        Expr::Call { callee, .. } => {
            based.insert(callee.0);
        }
        Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
            if matches!(ast.get_expr(*target), Expr::Ident(_)) {
                based.insert(target.0);
            }
        }
        _ => {}
    }
}

/// Does the program delete an array element anywhere, by any name?
pub(crate) fn may_delete_element(ast: &Ast) -> bool {
    let s = &ast.hof_len_shrinks;
    !s.hole_names.is_empty() || s.unknown_hole_target || s.delete_spelled
}

/// Can the source of the callback loop at this site shrink while it
/// runs? `recv` is the receiver expression, `cb` the callback slot,
/// `o_param` the index of the source among the callback's arguments
/// (2 for forEach / map / filter / some / every, 3 for reduce).
pub(crate) fn hof_len_may_shrink(ast: &Ast, recv: ExprId, cb: ExprId, o_param: usize) -> bool {
    let s = &ast.hof_len_shrinks;
    may_reach(ast, recv, cb, o_param, &s.names, s.unknown_target)
}

/// Can the callback punch a hole into the source of the loop at this
/// site while it runs? Same arguments as [`hof_len_may_shrink`].
pub(crate) fn hof_may_punch_hole(ast: &Ast, recv: ExprId, cb: ExprId, o_param: usize) -> bool {
    let s = &ast.hof_len_shrinks;
    may_reach(ast, recv, cb, o_param, &s.hole_names, s.unknown_hole_target)
}

/// Whether an operation recorded under `names` (or on an unnamed
/// target, `unknown`) may act on the source of the loop at this site.
fn may_reach(
    ast: &Ast,
    recv: ExprId,
    cb: ExprId,
    o_param: usize,
    names: &HashSet<String>,
    unknown: bool,
) -> bool {
    if unknown {
        return true;
    }
    if names.is_empty() {
        return false;
    }
    let escaping = &ast.hof_len_shrinks.escaping;
    let src_named = match name_of(ast, recv) {
        Some(n) => names.contains(n) || escaping.contains(n),
        // A temporary has no name of its own; only the callback's
        // parameter can reach it.
        None => false,
    };
    src_named || callback_o_param_reached(ast, cb, o_param, names)
}

fn callback_o_param_reached(
    ast: &Ast,
    cb: ExprId,
    o_param: usize,
    names: &HashSet<String>,
) -> bool {
    let escaping = &ast.hof_len_shrinks.escaping;
    let name = match ast.get_expr(cb) {
        Expr::Closure { fn_name, .. } => fn_name.as_str(),
        Expr::Ident(n) => n.as_str(),
        _ => return true,
    };
    let name = name
        .strip_prefix("__forward_")
        .or_else(|| name.strip_prefix("__fwdrecv_"))
        .unwrap_or(name);
    let Some((params, reads_arguments)) = ast.stmts.iter().find_map(|st| match st {
        Stmt::FnDecl {
            name: n,
            params,
            body,
            ..
        } if n == name => Some((
            params,
            super::arguments_object_walkers::body_has_non_length_arguments_touch(ast, body),
        )),
        _ => None,
    }) else {
        return true;
    };
    if reads_arguments {
        return true;
    }
    let mut user = params.iter().filter(|p| !p.name.starts_with("__"));
    match user.nth(o_param) {
        Some(p) => names.contains(&p.name) || escaping.contains(&p.name),
        // The callback never names the source.
        None => false,
    }
}
