//! The annotations a widened clone's closures inferred from the typed
//! original.
//!
//! A closure the original body builds takes the parameter types its
//! position seeds (`xs.reduce((s, x) => s + x, 0)` under `xs: number[]`
//! types `x: number`) and a return type sniffed from the captures it
//! reads (`() => xs[0]` returns `number`). Both are read off the
//! original's typed parameters. The widened clone binds those
//! parameters as passed, so the same closures see whatever the `any`
//! elements hold: a seeded parameter or a sniffed return kept from the
//! original would convert each value (ToNumber turns `"a"` into NaN).
//! The clone's closures therefore answer `any` in every slot the
//! program did not write; a written annotation stays a checked cast.

use std::collections::HashMap;

use crate::ast::{Ast, Param, Stmt};
use crate::check::{Checker, Type};

/// Reset the inferred slots of every closure clone `renamed` names
/// (original → clone), in its declaration and its registered signature.
pub(super) fn reset(c: &mut Checker, ast: &mut Ast, renamed: &HashMap<String, String>) {
    for clone in renamed.values() {
        reset_one(c, ast, clone);
    }
}

fn reset_one(c: &mut Checker, ast: &mut Ast, clone: &str) {
    let seeded = ast.inferred_closure_params.get(clone).cloned();
    let Some(at) = ast
        .stmts
        .iter()
        .position(|s| matches!(s, Stmt::FnDecl { name, .. } if name == clone))
    else {
        return;
    };
    let ret_any = {
        let Stmt::FnDecl {
            return_type,
            body,
            span,
            ..
        } = &ast.stmts[at]
        else {
            return;
        };
        return_type
            .as_deref()
            .is_some_and(|r| r != "any" && r != "void")
            && !ast.fn_ret_written(clone, *span)
            && crate::ast::body_has_value_return(body)
    };
    if seeded.is_none() && !ret_any {
        return;
    }
    let Stmt::FnDecl {
        params,
        return_type,
        ..
    } = &mut ast.stmts[at]
    else {
        return;
    };
    let slots = type_slots(clone, params);
    let mut reset_slots: Vec<(usize, bool)> = Vec::new();
    for &j in seeded.iter().flatten() {
        let Some(p) = params.get_mut(j) else {
            continue;
        };
        p.type_ann = Some(if p.is_rest { "any[]" } else { "any" }.to_string());
        if let Some(i) = slots.iter().position(|&k| k == j) {
            reset_slots.push((i, p.is_rest));
        }
    }
    if ret_any {
        *return_type = Some("any".to_string());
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
        if ret_any {
            **rty = Type::Any;
        }
    }
}

/// The declaration's parameter positions in the order its signature
/// lists them: past the `__env` head, and past a hidden argv slot.
fn type_slots(name: &str, params: &[Param]) -> Vec<usize> {
    let head = usize::from(params.first().is_some_and(|p| p.name == "__env"));
    let hidden = crate::check_stmt_fn_decl::argv_slot_hidden(name, &params[head..]);
    (head..params.len())
        .filter(|&j| params[j].name != "__torajs_argv" || !hidden)
        .collect()
}

/// The signatures the return sniff of a widened call reads for the
/// closures the callee builds: a seeded parameter and an inferred
/// return answer `any`, as the clone's closures will
/// ([`reset`]). Spelled `__fn(P|..)->(R)` like the desugar's own.
pub(crate) fn widened_closure_sigs(ast: &Ast) -> HashMap<String, String> {
    let mut sigs = HashMap::new();
    if ast.inferred_closure_params.is_empty() {
        return sigs;
    }
    for s in &ast.stmts {
        let Stmt::FnDecl {
            name,
            params,
            return_type,
            body,
            span,
            ..
        } = s
        else {
            continue;
        };
        let Some(seeded) = ast.inferred_closure_params.get(name) else {
            continue;
        };
        let ret = match return_type {
            Some(r) if ast.fn_ret_written(name, *span) => r.clone(),
            _ if !crate::ast::body_has_value_return(body) => "void".to_string(),
            _ => "any".to_string(),
        };
        let mut anns = Vec::new();
        for j in type_slots(name, params) {
            let p = &params[j];
            match &p.type_ann {
                _ if seeded.contains(&j) => anns.push(if p.is_rest { "any[]" } else { "any" }),
                Some(a) => anns.push(a.as_str()),
                None => anns.push("any"),
            }
        }
        sigs.insert(
            name.clone(),
            crate::type_ann_fnsig::fn_type_ann("__fn", &anns.join("|"), &ret),
        );
    }
    sigs
}
