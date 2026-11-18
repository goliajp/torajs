//! Each store the census counts, with the expression it writes
//! through. The width analysis keys these receivers into its alias
//! classes, which tell the holders a store can reach apart from the
//! holders that only share the member's name.

use std::collections::HashMap;

use super::super::write_hit::{Hit, any_receiver};
use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;

/// How a store reaches its member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chan {
    /// a member or keyed write through a receiver the checker knows as
    /// no layout
    AnyRecv,
    /// a typed store into a layout's slot
    Typed,
    ReflectSet,
    ObjectAssign,
    /// a member of an object literal
    Literal,
    Delete,
    /// a bulk writer read as a value, a setter handed out
    Other,
}

/// One member a store reaches: the store, the expression it writes
/// through (none when it names no receiver), the member.
// only the receiver is read until the alias-class report reads the rest
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct StoreSite {
    pub site: ExprId,
    pub recv: Option<ExprId>,
    pub name: String,
    pub chan: Chan,
}

/// The members each store `sites[k]` reaches by name under `hits[k]`;
/// a store that may reach every name names none here.
pub(super) fn of(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    hits: &[Hit],
    sites: &[ExprId],
) -> Vec<StoreSite> {
    let mut out = Vec::new();
    for (hit, &site) in hits.iter().zip(sites) {
        let names: Vec<&String> = match hit {
            Hit::Name(n, _) | Hit::Field(_, n) => vec![n],
            Hit::Names(ns) => ns.iter().map(|(n, _)| n).collect(),
            Hit::None | Hit::All(_) => continue,
        };
        let (recv, chan) = receiver(ast, expr_types, site);
        for n in names.into_iter().filter(|n| !n.starts_with("__")) {
            out.push(StoreSite {
                site,
                recv,
                name: n.clone(),
                chan,
            });
        }
    }
    out
}

fn receiver(ast: &Ast, expr_types: &HashMap<ExprId, Type>, site: ExprId) -> (Option<ExprId>, Chan) {
    let obj = |t: ExprId| match ast.get_expr(t) {
        Expr::Member { obj, .. } | Expr::Index { obj, .. } => Some(*obj),
        _ => None,
    };
    match ast.get_expr(site) {
        Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
            let chan = match any_receiver(ast, expr_types, *target) {
                Some(_) => Chan::AnyRecv,
                None => Chan::Typed,
            };
            (obj(*target), chan)
        }
        Expr::Delete { expr } => (obj(*expr), Chan::Delete),
        Expr::Call { callee, args } | Expr::OptCall { callee, args } => {
            let Expr::Member { obj: base, name } = ast.get_expr(*callee) else {
                return (None, Chan::Other);
            };
            let chan = match (ast.get_expr(*base), name.as_str()) {
                (Expr::Ident(b), "set") if b == "Reflect" => Chan::ReflectSet,
                (Expr::Ident(b), "assign") if b == "Object" => Chan::ObjectAssign,
                _ => return (None, Chan::Other),
            };
            (args.first().copied(), chan)
        }
        Expr::ObjectLit { .. } => (Some(site), Chan::Literal),
        _ => (None, Chan::Other),
    }
}
