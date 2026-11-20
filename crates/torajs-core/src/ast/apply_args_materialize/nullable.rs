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
use crate::ast::type_ann::kw;
use crate::check_pipeline::{TypeAliasTables, collect_type_alias_tables};

/// The program's type aliases, collected once per pass and only when
/// some defaulted parameter's annotation needs resolving.
#[derive(Default)]
pub(super) struct Aliases(OnceCell<TypeAliasTables>);

impl Aliases {
    /// Whether a parameter annotation admits a nullish member, written
    /// as one or through an alias.
    fn nullable(&self, ast: &Ast, ann: &str) -> bool {
        if crate::ast::type_ann::nullish::is_nullish_marker(ann) {
            return true;
        }
        if matches!(
            ann,
            kw::NUMBER | kw::STRING | kw::BOOLEAN | kw::BIGINT | kw::ANY
        ) {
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

    /// Whether a parameter annotation declares `any`: `any` or
    /// `unknown`, through an alias or not. A union rides the any lane
    /// too, but the parameter keeps its members, which a padded
    /// `undefined` is checked against; a nullish scalar takes the
    /// nullable lane.
    pub(super) fn resolves_to_any(&self, ast: &Ast, ann: &str) -> bool {
        match ann {
            kw::ANY => return true,
            kw::NUMBER | kw::STRING | kw::BOOLEAN | kw::BIGINT => return false,
            _ => {}
        }
        let t = self.0.get_or_init(|| collect_type_alias_tables(ast));
        let resolved = crate::check_type_ann::resolve_type_ann_decl(
            ann,
            &t.aliases,
            &[],
            &t.generic_alias_decls,
        );
        matches!(resolved, Some(crate::check::Type::Any))
    }
}

/// One function as the nullable lane reads it, besides the parameter.
pub(super) struct Lane<'a> {
    body: &'a [Stmt],
    global_fns: &'a [String],
    reads_values: bool,
    aliases: &'a Aliases,
    own: OnceCell<Vec<String>>,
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
            own: OnceCell::new(),
        }
    }

    pub(super) fn global_fns(&self) -> &'a [String] {
        self.global_fns
    }

    /// Whether `p` is left unannotated or annotated with a type that
    /// resolves to `any` ([`Aliases::resolves_to_any`]).
    pub(super) fn any_slot(&self, ast: &Ast, p: &crate::ast::Param) -> bool {
        (p.type_ann.as_deref()).is_none_or(|a| self.aliases.resolves_to_any(ast, a.trim()))
    }

    /// The names of the scopes around the function that default `d`
    /// reads. Moved to the head of the body it reads them as a closure
    /// there does, unless the body binds one of them itself (a name
    /// `split_param_scope` left alone): then none, and the default
    /// stays where it was.
    pub(super) fn outer_reads(&self, ast: &Ast, d: ExprId) -> Vec<String> {
        let reads = free_vars_of_body(ast, &[], &[Stmt::Expr(d)]);
        if reads.iter().any(|n| self.own(ast).contains(n)) {
            return Vec::new();
        }
        reads
    }

    /// The names the body binds, collected once per function.
    fn own(&self, ast: &Ast) -> &[String] {
        self.own.get_or_init(|| body_names(ast, self.body))
    }

    /// See [`nullable_default`].
    pub(super) fn moved_default(
        &self,
        ast: &Ast,
        param: (&[crate::ast::Param], usize),
        prior: &[String],
    ) -> Option<ExprId> {
        nullable_default(ast, param, self, prior)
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
    lane: &Lane,
    prior: &[String],
) -> Option<ExprId> {
    let p = &params[pi];
    let d = p.default?;
    let ann = p.type_ann.as_deref()?.trim();
    if lane.reads_values || is_absent_default(ast, d) || !lane.aliases.nullable(ast, ann) {
        return None;
    }
    if reads_arguments(ast, d) {
        return None;
    }
    let reads = free_vars_of_body(ast, &[], &[Stmt::Expr(d)]);
    if reads.iter().any(|n| lane.own(ast).contains(n)) {
        return None;
    }
    let later = |n: &String| params[pi..].iter().any(|q| q.name == *n);
    let mut scope = prior.to_vec();
    scope.extend(reads.into_iter().filter(|n| !later(n)));
    guardable_default(ast, p, lane.global_fns, &scope)
}

/// The names a body binds anywhere a default moved to its head would see.
fn body_names(ast: &Ast, body: &[Stmt]) -> Vec<String> {
    let mut own = Vec::new();
    hoist_list_names(body, &mut own);
    hoist_var_names(body, &mut own);
    hoist_annexb_fn_names(ast, body, &mut own);
    own
}
