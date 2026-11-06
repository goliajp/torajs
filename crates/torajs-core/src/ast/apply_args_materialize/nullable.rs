//! The nullable lane: a typed parameter whose type admits `undefined`
//! binds its default in the body, as an `any` one does.
//!
//! A typed call passing a `T | undefined` value, a call through a
//! function value and a callback all hand such a parameter a runtime
//! `undefined`, which no call-site pad sees. The slot holds `undefined`
//! as it is (the pointer slot's sentinel, or the `any` slot of a
//! nullable number or boolean), so the guard writes the default into
//! the slot itself and the parameter keeps its name and type. The
//! checker reads the parameter after the guard as it reads any binding
//! after such a test: narrowed past `undefined` only where the default
//! is never `undefined` itself.

use std::cell::OnceCell;

use super::{Ast, ExprId, Stmt, guardable_default, is_absent_default, reads_arguments};
use crate::ast::free_vars::free_vars_of_body;
use crate::ast::free_vars_hoisted_names::{
    hoist_annexb_fn_names, hoist_list_names, hoist_var_names,
};
use crate::check_pipeline::{TypeAliasTables, collect_type_alias_tables};

/// The program's type aliases, collected once per pass and only when
/// some defaulted parameter's annotation needs resolving.
#[derive(Default)]
pub(super) struct Aliases(OnceCell<TypeAliasTables>);

impl Aliases {
    /// Whether a parameter annotation admits a nullish member, written
    /// as one or through an alias.
    fn nullable(&self, ast: &Ast, ann: &str) -> bool {
        if crate::check_type_ann::is_nullish_marker(ann) {
            return true;
        }
        if matches!(ann, "number" | "string" | "boolean" | "bigint" | "any") {
            return false;
        }
        let t = self.0.get_or_init(|| collect_type_alias_tables(ast));
        let resolved = crate::check_type_ann::resolve_type_ann_full(
            ann,
            &t.aliases,
            &[],
            &t.generic_alias_decls,
        );
        matches!(resolved, Some(crate::check::Type::Nullable(..)))
    }
}

/// One function as the nullable lane reads it, besides the parameter.
pub(super) struct Lane<'a> {
    body: &'a [Stmt],
    global_fns: &'a [String],
    reads_values: bool,
    aliases: &'a Aliases,
}

impl<'a> Lane<'a> {
    pub(super) fn new(
        body: &'a [Stmt],
        global_fns: &'a [String],
        reads_values: bool,
        aliases: &'a Aliases,
    ) -> Self {
        Lane {
            body,
            global_fns,
            reads_values,
            aliases,
        }
    }

    /// See [`nullable_default`].
    pub(super) fn moved_default(
        &self,
        ast: &Ast,
        param: (&[crate::ast::Param], usize),
        prior: &[String],
    ) -> Option<ExprId> {
        let cx = (self.global_fns, prior);
        nullable_default(ast, param, self.body, cx, self.reads_values, self.aliases)
    }
}

/// The default of parameter `pi` when it takes the nullable lane. A
/// default here may read any name of the scopes around the function
/// besides the prior parameters: moved to the head of the body, it reads
/// them as a closure there does. `split_param_scope` has already given
/// a body declaration such a default reads a name of its own; one it
/// left alone (a body with a direct `eval`, a pinned name) would read
/// the body's binding instead, so such a default stays with the call
/// site, as does one read by a body or default reading `arguments` (the
/// `any` carrier keeps the `undefined` the caller passed apart from the
/// default) and one reading a later parameter.
fn nullable_default(
    ast: &Ast,
    (params, pi): (&[crate::ast::Param], usize),
    body: &[Stmt],
    (global_fns, prior): (&[String], &[String]),
    reads_values: bool,
    aliases: &Aliases,
) -> Option<ExprId> {
    let p = &params[pi];
    let d = p.default?;
    let ann = p.type_ann.as_deref()?.trim();
    if reads_values || is_absent_default(ast, d) || !aliases.nullable(ast, ann) {
        return None;
    }
    if reads_arguments(ast, d) {
        return None;
    }
    let reads = free_vars_of_body(ast, &[], &[Stmt::Expr(d)]);
    let mut own = Vec::new();
    hoist_list_names(body, &mut own);
    hoist_var_names(body, &mut own);
    hoist_annexb_fn_names(ast, body, &mut own);
    if reads.iter().any(|n| own.contains(n)) {
        return None;
    }
    let later = |n: &String| params[pi..].iter().any(|q| q.name == *n);
    let mut scope = prior.to_vec();
    scope.extend(reads.into_iter().filter(|n| !later(n)));
    guardable_default(ast, p, global_fns, &scope)
}
