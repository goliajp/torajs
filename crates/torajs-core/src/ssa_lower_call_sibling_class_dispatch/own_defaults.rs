//! The arguments a call of a shared method name leaves to the body it
//! reaches.
//!
//! The checker admits a call through a class-typed receiver that omits,
//! or writes `undefined` for, a position every owner of the name binds
//! itself (`Ast::contested_defaults`), because the owners' defaults
//! disagree and no single pad fits them all. Each body this lane calls
//! directly is handed its own literal there (§10.2.11); a call by name
//! hands the instance's own member what the source wrote, and its entry
//! binds the default. A call admitted that way and taken by any other
//! lane would bind `undefined` where the language owes a default, so
//! [`lower_call`] refuses to let it through.

use crate::ast::{Expr, ExprId};
use crate::ssa::{Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_boxed_entry::DfltLit;
use crate::ssa_lower_call_vtable_dispatch::SlotHead;

use super::crossing::Own;

/// The positions of one call that take the reached body's own default.
pub(crate) struct Fill {
    /// Arguments the source wrote as `undefined`, by user position.
    written: Vec<usize>,
    /// The first omitted user position and the parameter count.
    omitted: (usize, usize),
}

/// [`crate::ssa_lower_call::lower`], refusing a call [`Fill::of`] names
/// that no lane bound to its bodies' own defaults. The lane that binds
/// them takes the call's [`Fill`] ([`take`]).
pub(crate) fn lower_call(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    callee: ExprId,
    args: &[ExprId],
) -> Operand {
    let own = Fill::of(ctx, eid, callee, args);
    let pending = own.is_some();
    if let Some(o) = own {
        ctx.proofs.own_default_calls.insert(eid, o);
    }
    let op = crate::ssa_lower_call::lower(ctx, eid, callee, args);
    assert!(
        !pending || !ctx.proofs.own_default_calls.contains_key(&eid),
        "ssa-lower: a call of a shared method name leaves an argument to the body's own default, \
         and the lane that lowered it bound none"
    );
    op
}

/// The call's positions [`lower_call`] left for this lane to bind.
pub(super) fn take(ctx: &mut LowerCtx<'_>, eid: ExprId) -> Option<Fill> {
    let pending = &mut ctx.proofs.own_default_calls;
    (!pending.is_empty())
        .then(|| pending.remove(&eid))
        .flatten()
}

impl Fill {
    /// The call's positions, when some body it may reach binds a
    /// literal at one of them.
    pub(crate) fn of(
        ctx: &LowerCtx<'_>,
        eid: ExprId,
        callee: ExprId,
        args: &[ExprId],
    ) -> Option<Fill> {
        let table = &ctx.ast.contested_defaults;
        if table.is_empty() {
            return None;
        }
        let Expr::Member { obj, name } = ctx.ast.get_expr(callee) else {
            return None;
        };
        let cname = crate::ssa_lower_member_obj_field::class_name_of_expr(ctx, *obj)?;
        let row = table.row(&format!("__cm_{cname}__{name}"))?;
        let n = row.arity();
        let pad = ctx.arity_pad_count.get(&eid).copied().unwrap_or(0);
        let from = if pad > 0 && args.len() + pad == n {
            args.len()
        } else {
            n
        };
        // the checker tells a written `undefined` from a binding of that
        // name, in whatever scope declares it
        let fill = Fill {
            written: table.written(callee).to_vec(),
            omitted: (from, n),
        };
        let hit = fill.positions().any(|i| row.literal(i));
        hit.then_some(fill)
    }

    pub(super) fn positions(&self) -> impl Iterator<Item = usize> + '_ {
        (self.written.iter().copied()).chain(self.omitted.0..self.omitted.1)
    }

    /// Whether user position `i` is an argument the source wrote that
    /// this call replaces.
    pub(super) fn replaces(&self, i: usize) -> bool {
        self.written.contains(&i)
    }

    /// How many trailing user positions the call omits.
    pub(super) fn omitted(&self) -> usize {
        self.omitted.1 - self.omitted.0
    }

    /// Put `target`'s own default at each position of the call in
    /// `argv`, whose user arguments start at `at` and take `tys`.
    pub(super) fn fill(
        &self,
        ctx: &mut LowerCtx<'_>,
        target: &str,
        (at, tys): (usize, &[Type]),
        argv: &mut [Operand],
    ) {
        let row = (ctx.ast.contested_defaults.row(target))
            .unwrap_or_else(|| panic!("ssa-lower: `{target}` binds no default of its own here"));
        let own: Vec<Option<ExprId>> = self.positions().map(|i| row.own(i)).collect();
        for (i, d) in self.positions().zip(own) {
            argv[at + i] = match d {
                Some(d) => literal(ctx, d, tys[i]),
                None => {
                    let mut v = Vec::with_capacity(1);
                    crate::ssa_lower_call_terminal::pad_undef_tail(ctx, &tys[i..=i], 1, &mut v);
                    v[0]
                }
            };
        }
    }
}

/// Convert each argument `ops` holds for `args` to its parameter's
/// type `tys`, but for one the call replaces with the body's default.
pub(super) fn convert(
    ctx: &mut LowerCtx<'_>,
    own: Option<&Fill>,
    tys: &[Type],
    args: &[ExprId],
    ops: &mut [Operand],
) -> Vec<(Operand, Type)> {
    use crate::ssa_lower_call_terminal_coerce::coerce_args_by_param_tys as coerce;
    let Some(own) = own else {
        return coerce(ctx, tys, args, ops);
    };
    let mut owned = Vec::new();
    for i in (0..ops.len()).filter(|i| !own.replaces(*i)) {
        let ty = tys.get(i..=i).unwrap_or(&[]);
        owned.extend(coerce(ctx, ty, &args[i..=i], &mut ops[i..=i]));
    }
    owned
}

/// Pad `argv`, the receiver and the written arguments, out to the
/// row's parameters, put the slot's hidden head after the receiver, and
/// hand `target` its own default at each position of `own`. `params`
/// is the row's signature, its user parameters starting at `at`;
/// `packed` says a rest tail already holds the full arity.
pub(super) fn pad<'a>(
    ctx: &mut LowerCtx<'_>,
    (eid, own, packed): (ExprId, Option<&'a Fill>, bool),
    (target, params, at): (&str, &'a [Type], usize),
    hidden: SlotHead,
    argv: &mut Vec<Operand>,
) -> Option<Own<'a>> {
    // §10.2.11 — the omitted argument is `undefined`. The body reads
    // its parameter register regardless, so a short argv hands it the
    // caller's leftovers; the pad goes on after the receiver because
    // the missing slots are trailing user params. A packed tail is
    // already the full arity — a variadic row filled its own gap
    // before packing, where the tail's position told it how wide the
    // gap was. A position left to the body's own default is a
    // placeholder until `fill` writes the default there.
    match own {
        Some(o) => argv.extend(std::iter::repeat_n(Operand::ConstI64(0), o.omitted())),
        None if !packed => {
            crate::ssa_lower_call_terminal::pad_trailing_undef(ctx, eid, params, argv)
        }
        None => {}
    }
    hidden.insert(argv);
    let own = own.map(|o| (o, (at, &params[at..])));
    if let Some((o, user)) = own {
        o.fill(ctx, target, user, argv);
    }
    own
}

/// The literal default `d` as a parameter of type `ty` takes it; one of
/// another type converts the way a written argument would.
fn literal(ctx: &mut LowerCtx<'_>, d: ExprId, ty: Type) -> Operand {
    let ast = ctx.ast;
    let op = match DfltLit::of_default(ast, d) {
        Some(DfltLit::Num(n)) => match ty {
            Type::F64 => return Operand::ConstF64(n),
            Type::I64 if n.fract() == 0.0 && n.abs() < 9.0e15 => {
                return Operand::ConstI64(n as i64);
            }
            Type::I32 if n.fract() == 0.0 && n.abs() < 2.0e9 => return Operand::ConstI32(n as i32),
            _ => crate::ssa_lower_lit::lower_number(n),
        },
        Some(DfltLit::Bool(b)) => Operand::ConstBool(b),
        Some(DfltLit::Str(_) | DfltLit::StrLong(_)) => match ast.get_expr(d) {
            Expr::String(s) => crate::ssa_lower_lit::lower_string(ctx, s),
            e => panic!("ssa-lower: a string default is not a string literal: {e:?}"),
        },
        None => panic!("ssa-lower: a default the contested table holds is not a literal"),
    };
    match ty {
        Type::Any => ctx.box_to_any(op),
        t if ctx.operand_ty(&op) == t => op,
        t => {
            let mut ops = [op];
            let owned = crate::ssa_lower_call_terminal_coerce::coerce_args_by_param_tys(
                ctx,
                &[t],
                &[d],
                &mut ops,
            );
            // a number, boolean or string literal converts in place
            assert!(
                owned.is_empty(),
                "ssa-lower: a literal default converted into a temp"
            );
            ops[0]
        }
    }
}
