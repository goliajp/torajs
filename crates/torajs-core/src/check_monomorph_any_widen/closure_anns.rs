//! The annotations a widened clone's closures inferred from the typed
//! original.
//!
//! A closure the original body builds takes the parameter types its
//! position seeds (`xs.reduce((s, x) => s + x, 0)` under `xs: number[]`
//! types `x: number`) and a return type sniffed from the captures it
//! reads (`() => xs[0]` returns `number`). Where those are read off the
//! parameters the clone widens, the clone binds them as passed, so the
//! same closures see whatever the `any` elements hold: a seeded
//! parameter or a sniffed return kept from the original would convert
//! each value (ToNumber turns `"a"` into NaN). Those slots answer `any`
//! in the clone; the slots read off anything else keep their type
//! ([`taint`]). A return the program wrote on such a closure answers
//! `any` too unless the body still returns that type
//! (`taint::written_ret`), as the widened call's own declared return
//! does; a written parameter annotation stays.

use std::collections::HashMap;

use crate::ast::type_ann::kw;
use crate::ast::{Ast, Param, Stmt};
use crate::check::{Checker, Type};

mod taint;

/// The resets of the closures one widened body builds, by original
/// closure name.
pub(crate) struct Resets(HashMap<String, taint::Reset>);

impl Resets {
    /// The resets for `body` when the parameters at decl positions
    /// `widened` of `params` bind as passed.
    pub(crate) fn plan(ast: &Ast, params: &[Param], body: &[Stmt], widened: &[usize]) -> Self {
        let names: Vec<String> = (widened.iter())
            .filter_map(|&j| params.get(j).map(|p| p.name.clone()))
            .collect();
        Resets(taint::plan(ast, params, body, &names))
    }

    /// Reset the clone `clone` of closure `orig` in its declaration
    /// parts and its registered signature. Runs before the clone's
    /// first check, so that check already reads the reset slots.
    pub(crate) fn apply(
        &self,
        c: &mut Checker,
        (orig, clone): (&str, &str),
        params: &mut [Param],
        return_type: &mut Option<String>,
    ) {
        let Some(r) = self.0.get(orig) else {
            return;
        };
        let slots = taint::type_slots(clone, params);
        let mut reset_slots: Vec<(usize, bool)> = Vec::new();
        for &j in &r.params {
            let Some(p) = params.get_mut(j) else {
                continue;
            };
            p.type_ann = Some(if p.is_rest {
                kw::any_array()
            } else {
                kw::any()
            });
            if let Some(i) = slots.iter().position(|&k| k == j) {
                reset_slots.push((i, p.is_rest));
            }
        }
        if r.ret {
            *return_type = Some(kw::any());
        }
        if let Some(Type::Function(ptys, rty)) = c.globals.get_mut(clone) {
            for (i, rest) in reset_slots {
                if let Some(t) = ptys.get_mut(i) {
                    *t = if rest {
                        Type::Rest(Box::new(Type::Any))
                    } else {
                        Type::Any
                    };
                }
            }
            if r.ret {
                **rty = Type::Any;
            }
        }
    }
}

/// The signatures the return sniff of a widened call reads for the
/// closures `body` builds, once the parameters at decl positions
/// `widened` of `params` bind as passed: the slots the clone resets
/// answer `any`, as the clone's closures will ([`Resets::apply`]).
pub(crate) fn widened_closure_sigs(
    ast: &Ast,
    params: &[Param],
    body: &[Stmt],
    widened: &[usize],
) -> HashMap<String, String> {
    let resets = Resets::plan(ast, params, body, widened);
    (resets.0.into_iter())
        .map(|(name, r)| (name, r.sig))
        .collect()
}
