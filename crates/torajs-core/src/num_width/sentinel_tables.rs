//! Which names can answer the `undefined` sentinel — functions,
//! parameters, fields, container elements, bindings — and the one
//! predicate that decides it.
//!
//! Split out of `fallthrough.rs` under the 500-line discipline when
//! the field set made three name sets where there had been one. That
//! file keeps the seeding walk that reads these tables; this one owns
//! the question they answer.

use super::Analysis;
use super::fallthrough::alias_fallthrough_closures;
use crate::ast::PropKey;
use crate::ast::type_ann::kw;
use crate::ast::{Expr, Stmt};
use crate::ssa::id_hash::HashSet;
use torajs_wtf8::Wtf8;

mod collect;
mod returns;

use collect::{collect_sentinel_lets, collect_undef_sentinel_params};
pub(super) use returns::body_returns_sentinel;

/// The five name sets the sentinel question needs. They feed each
/// other, so they are closed together — see [`close_sentinel_tables`].
#[derive(Default)]
pub(super) struct SentinelTables {
    /// Functions that can answer the sentinel — by handing one back,
    /// or by running off the end of their body.
    pub(super) fns: HashSet<String>,
    /// `(fn name, param name)` pairs some call site can hand one.
    pub(super) params: HashSet<(String, String)>,
    /// Field names some write hands one.
    pub(super) fields: HashSet<PropKey>,
    /// Container bindings some write fills an ELEMENT of with one.
    pub(super) elems: HashSet<String>,
    /// Binding names some declaration or assignment fills with one.
    pub(super) lets: HashSet<String>,
    /// The two shapes that have no name to be recorded under
    /// (`super::sentinel_member_reads`). Collected once, before the
    /// closure below starts, because they do not depend on how far it
    /// has got — only the `fns` test applied to them does.
    pub(super) members: super::sentinel_member_reads::MemberCandidates,
}

/// Close the fall-through table and its tainted-parameter mirror
/// together, before anything reads either.
///
/// The two feed each other and each used to be computed once, in one
/// order: a call site taints a parameter only when the argument
/// answers the sentinel, and one of the ways an argument can is by
/// being a call to a function already on the table — which in turn
/// may be on the table because it hands a tainted parameter back. So
/// the table did not compose even one hop. `function g(): number {
/// return zs[9] }` read `undefined` and `function f(): number {
/// return g() }` printed NaN, and a fall-through returned through
/// another fall-through did the same.
///
/// The admission rule is the one [`seed_and_walk_fn`] applies, so the
/// walk that follows re-derives these same names and its width
/// seeding is untouched — this only gets there first, with the whole
/// answer instead of a prefix of it. Both sets only grow and the
/// names are finite, so it terminates.
pub(super) fn close_sentinel_tables(a: &Analysis<'_>, stmts: &[Stmt]) -> SentinelTables {
    let mut t = SentinelTables {
        members: super::sentinel_member_reads::collect_member_candidates(a),
        ..Default::default()
    };
    loop {
        let n = (
            t.fns.len(),
            t.params.len(),
            t.fields.len(),
            t.elems.len(),
            t.lets.len(),
        );
        t.lets.extend(collect_sentinel_lets(a, &t, stmts));
        t.elems
            .extend(super::sentinel_hof::collect_sentinel_elems(a, &t, stmts));
        t.params.extend(collect_undef_sentinel_params(a, &t));
        t.fields.extend(collect_sentinel_fields(a, &t));
        for stmt in stmts {
            let Stmt::FnDecl {
                name,
                body,
                return_type: Some(ret),
                ..
            } = stmt
            else {
                continue;
            };
            if ret == kw::VOID || t.fns.contains(name) {
                continue;
            }
            if !crate::ast::body_always_terminates(body)
                || body_returns_sentinel(a, (name, ret), body, &t)
            {
                t.fns.insert(name.clone());
            }
        }
        alias_fallthrough_closures(a.ast, &mut t.fns);
        if (
            t.fns.len(),
            t.params.len(),
            t.fields.len(),
            t.elems.len(),
            t.lets.len(),
        ) == n
        {
            return t;
        }
    }
}

/// Field names some object literal or member assignment fills with a
/// value that answers the sentinel. The mirror of
/// [`crate::undef_f64_fields`], which asks the same question of the
/// same shapes one stage later, with the lowering context that does
/// not exist yet here.
///
/// By name and across bodies, like everything else on these tables:
/// two structs sharing a field name cost one predictable compare at
/// the consumer, while missing one prints NaN where the program
/// should see `undefined`.
fn collect_sentinel_fields(a: &Analysis<'_>, t: &SentinelTables) -> HashSet<PropKey> {
    let mut out: HashSet<PropKey> = (a
        .ast
        .accessor_field_names
        .optional_number_members()
        .iter()
        .cloned())
    .collect();
    // a class factory seeds a `number` field nothing has written yet
    // with the sentinel
    out.extend(crate::ast::fresh_this::unset_number_fields(a.ast));
    for eid in 0..a.ast.exprs.len() {
        let eid = crate::ast::ExprId(eid as u32);
        match a.ast.get_expr(eid) {
            Expr::ObjectLit { fields } => {
                for (name, value) in fields {
                    if is_sentinel_source(a, *value, t) {
                        out.insert(name.clone());
                    }
                }
            }
            Expr::Assign { target, value } => {
                if let Expr::Member { name, .. } = a.ast.get_expr(*target)
                    && is_sentinel_source(a, *value, t)
                {
                    out.insert(PropKey::from(name));
                }
            }
            _ => {}
        }
    }
    out
}

/// True when this expression is one of the shapes that answers the
/// `undefined` sentinel rather than an ordinary value: a read past the
/// end of an array, a `find` / `findLast` / `at` miss, a `pop` /
/// `shift` on an empty one, or a `Map<K, number>` `get` miss.
///
/// Receiver-type-agnostic on purpose — the shape alone is the gate, and
/// being on a table only costs one predictable compare at the consumer.
///
/// `t` is the tables as far as they are known. A call to a function
/// on one answers the sentinel one hop further out, and a field read
/// answers whatever some write put in a field of that name; see
/// [`close_sentinel_tables`] for why they have to be closed before
/// anything reads them.
pub(super) fn is_sentinel_source(
    a: &Analysis<'_>,
    eid: crate::ast::ExprId,
    t: &SentinelTables,
) -> bool {
    match a.ast.get_expr(eid) {
        // Reading past the end answers `undefined` (ES §10.4.2.1)
        // exactly as a miss does, and `xs.at(i)` is on the list right
        // below only because it takes that same exit under another
        // spelling. Handing the read straight on left the consumer
        // reading the sentinel as a plain value and printing NaN,
        // while the identical read read in place has always answered
        // `undefined`.
        Expr::Index { .. } | Expr::OptIndex { .. } => true,
        // Either spelling of "someone else already answered it": a
        // builtin miss, or a user function that is itself on the
        // table — because its body hands one back, or because it can
        // run off its end. Without the second the table did not
        // compose one hop: `function g(): number { return zs[9] }`
        // read right and `function f(): number { return g() }`
        // printed NaN.
        Expr::Call { callee, .. } => match a.ast.get_expr(*callee) {
            Expr::Member { name, .. } => {
                matches!(
                    name.as_str(),
                    "find" | "findLast" | "at" | "pop" | "shift" | "get"
                )
            }
            Expr::Ident(f) => t.fns.contains(f),
            _ => false,
        },
        // The value-transparent wrappers, the set the 11-A1 escape
        // visitor names: what comes out is what went in. Without them
        // `return true ? xs[9] : 0` handed the sentinel back as an
        // ordinary value and the caller printed NaN, while `return
        // xs[9]` one line above answered `undefined`. The `??` yields
        // its left arm only when that arm is neither null nor
        // undefined, so a sentinel there can never be the result.
        Expr::Ternary {
            then_branch,
            else_branch,
            ..
        } => is_sentinel_source(a, *then_branch, t) || is_sentinel_source(a, *else_branch, t),
        // A field read answers whatever some write put in a field of
        // that name. `function f(): number { const r = { v: zs[9] };
        // return r.v }` printed NaN while the identical read outside a
        // return has answered `undefined` since the lowering-stage
        // twin of this set existed.
        //
        // The two shapes with no field write behind them ride the
        // same arm: a read that runs a getter whose body falls
        // through, and an awaited `Promise<number>`. Neither is a
        // write to a field of that name, so the set above never saw
        // either, and `const u = src.g; g(u)` left `u` untainted
        // while `typeof src.g` read in place has answered `undefined`
        // since the lowering-side accessor arm landed.
        Expr::Member { name, .. } => {
            t.fields.contains(Wtf8::new(name))
                || super::sentinel_member_reads::hands_back_sentinel(a, t, eid)
        }
        // A binding reads back what its declaration or some
        // assignment put in it, and a PARAMETER reads back what some
        // call site handed it.
        //
        // The binding half has been tracked WITHIN one body since
        // `body_returns_sentinel` existed — it has to, to decide
        // whether `return a` after `a = zs[9]` hands one back — but
        // nothing tracked it across bodies, so a value read through
        // a binding and read inline gave two answers at a kernel
        // boundary.
        //
        // The parameter half was missing entirely, and a sentinel
        // therefore stopped at the first typed parameter it reached:
        // `g(zs[9])` armed `g`'s `p`, but `h(p)` inside `g` asked
        // this predicate about `p` and got false, so `h`'s `q` was
        // never armed. The same gap left `ys.forEach(x =>
        // ws.push(x))` open — `x` is on the parameter table, and the
        // push that fills `ws` reads it through here.
        //
        // The match is by NAME, not by the `(fn, param)` pair the
        // table is keyed on, because this predicate runs over the
        // expression arena and the arena carries no owner: there is
        // no ExprId → enclosing-function map anywhere in the crate,
        // so the pair's first half is not recoverable here.
        // `body_returns_sentinel` is the one caller that does hold a
        // function name, and it stays exact. By name is the same
        // trade the other four tables already make, and in the same
        // direction — a parameter named `x` in an unrelated function
        // costs one predictable compare at a consumer, while missing
        // one prints NaN where the program should see `undefined`.
        // Arming reads the slot type, it never sets it
        // (`ssa_lower_fn`'s seeding), so nothing widens.
        Expr::Ident(n) => t.lets.contains(n) || t.params.iter().any(|(_, param)| param == n),
        Expr::Nullish { rhs, .. } => is_sentinel_source(a, *rhs, t),
        Expr::Sequence { right, .. } => is_sentinel_source(a, *right, t),
        Expr::Assign { value, .. } => is_sentinel_source(a, *value, t),
        Expr::As { expr, .. } => is_sentinel_source(a, *expr, t),
        _ => false,
    }
}
