//! `process.nextTick(cb, ...args)` called straight off the global
//! `process` queues on the tick queue without the injected object: the
//! object's class takes every other member of the extension with it
//! (`ext::MEMBERS`), the events and the end of the program included.
//!
//! A callback that the program's own text shows takes no parameter,
//! called with none, is handed to the kernel as it is, the way
//! `queueMicrotask` hands its callback over. Any other call goes to one
//! function of the object's own `nextTick` signature, which takes the
//! arguments at the call and closes over them.
//!
//! The rewrite is left to the object when the program could reach its
//! `nextTick` some other way: `process` read as a value (an alias could
//! write the member), or `process.nextTick` written or deleted.

use super::super::super::{Ast, Expr, ExprId, Param, Stmt};
use super::super::builtin_calls::{Shape, top_sites};
use super::{mangle, splice};
use crate::ast::hoist_gen_fn_exprs_names::each_binding;
use crate::check_type_of_ident::host_names;
use crate::modules::load_builtin::RESERVED_PROCESS;
use crate::ssa_lower_call_class_synth::next_tick::KERNEL;
use std::collections::{HashMap, HashSet};

/// The function a call that the kernel cannot take goes to.
const RELAY: &str = "__process_next_tick";
const RELAY_SRC: &str =
    "function __process_next_tick(callback: (...args: any[]) => void, ...args: any[]): void {
  __torajs_next_tick((): void => callback(...args));
}
";

/// Rewrite every `process.nextTick(...)` call of the program, unless
/// the object could see one of them; whether one was.
pub(super) fn lower_calls(ast: &mut Ast) -> bool {
    if !host_names::available("process", host_names::profile(ast)) {
        return false;
    }
    let mut names = HashSet::from([RESERVED_PROCESS.to_string()]);
    if !super::super::super::toplevel_binds(ast, "process") {
        names.insert("process".to_string());
    }
    let shape = Shape::of(ast);
    let sites = top_sites(ast, &names);
    if writes_next_tick(ast, &sites) {
        return false;
    }
    let typeof_operands: HashSet<ExprId> = (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::TypeOf { expr } => Some(*expr),
            _ => None,
        })
        .collect();
    let calls: HashMap<ExprId, usize> = (ast.exprs.iter().enumerate())
        .filter_map(|(i, e)| match e {
            Expr::Call { callee, .. } => Some((*callee, i)),
            _ => None,
        })
        .collect();
    // (receiver, member, call) of every call to rewrite
    let mut ticks = Vec::new();
    for (site, _) in &sites {
        if shape.written(*site) {
            return false;
        }
        let Some(&member) = shape.member_of.get(site) else {
            if typeof_operands.contains(site) {
                continue;
            }
            return false;
        };
        let Expr::Member { name, .. } = ast.get_expr(member) else {
            continue;
        };
        if name != "nextTick" {
            continue;
        }
        if shape.written(member) {
            return false;
        }
        if let Some(&call) = calls.get(&member) {
            ticks.push((*site, member, call));
        }
    }
    let mut relay = None;
    let mut lowered = false;
    for (site, member, call) in ticks {
        let Expr::Call { args, .. } = &ast.exprs[call] else {
            continue;
        };
        let Some(&cb) = args.first() else {
            continue;
        };
        if matches!(ast.get_expr(cb), Expr::Spread { .. }) {
            continue;
        }
        let callee = if args.len() == 1 && takes_none(ast, cb) {
            KERNEL.to_string()
        } else {
            relay.get_or_insert_with(|| relay_name(ast)).clone()
        };
        ast.exprs[member.0 as usize] = Expr::Ident(callee);
        ast.tombstone_expr(site);
        lowered = true;
    }
    if let Some(name) = relay {
        splice(ast, &RELAY_SRC.replace(RELAY, &name));
    }
    lowered
}

/// Whether a write or `delete` targets `nextTick` off one of `sites`. A
/// compound write reads a copy of its target over the same receiver,
/// so the member that receiver leads to may be the copy, not the target.
fn writes_next_tick(ast: &Ast, sites: &[(ExprId, String)]) -> bool {
    let sites: HashSet<ExprId> = sites.iter().map(|(s, _)| *s).collect();
    (ast.exprs.iter()).any(|e| {
        let target = match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => target,
            Expr::Delete { expr } => expr,
            _ => return false,
        };
        matches!(ast.get_expr(*target),
            Expr::Member { obj, name } if name == "nextTick" && sites.contains(obj))
    })
}

/// Whether the program's text shows `cb` takes no parameter: a function
/// written in place, or the name of the one function or arrow the
/// program binds under it.
fn takes_none(ast: &Ast, cb: ExprId) -> bool {
    let none = |params: &[Param]| params.is_empty();
    match ast.get_expr(cb) {
        Expr::ArrowFn { params, .. } => none(params),
        Expr::Ident(n) => {
            let mut bound = 0usize;
            let mut decl: Option<bool> = None;
            each_binding(ast, &mut |b, s| {
                if b != n {
                    return;
                }
                bound += 1;
                if let Some(Stmt::LetDecl {
                    type_ann: None,
                    init,
                    ..
                }) = s
                {
                    decl = Some(
                        matches!(ast.get_expr(*init), Expr::ArrowFn { params, .. } if none(params)),
                    );
                }
            });
            if bound != 1 {
                return false;
            }
            decl.unwrap_or_else(|| {
                (ast.stmts.iter()).any(|s| {
                    matches!(s, Stmt::FnDecl { name, type_params, params, is_generator: false, .. }
                        if name == n && type_params.is_empty() && none(params))
                })
            })
        }
        _ => false,
    }
}

/// The relay's name: under no number, unless the program spells it.
fn relay_name(ast: &Ast) -> String {
    let mut k = String::new();
    let mut i = 0u32;
    while ast.source_dunder_idents.contains(&mangle(RELAY, &k)) {
        i += 1;
        k = i.to_string();
    }
    mangle(RELAY, &k)
}

#[cfg(test)]
mod tests {
    use super::super::inject_process;
    use super::{KERNEL, RELAY};
    use crate::ast::{Ast, Expr, toplevel_binds};
    use crate::{lexer, parser};

    /// The program after the pass: how many calls name the kernel and
    /// the relay, whether the object is injected, and how many
    /// `process` of its own are left.
    fn after(src: &str) -> (usize, usize, bool, usize) {
        let tokens = lexer::tokenize(src).expect("lexes");
        let mut ast: Ast = parser::parse(src, &tokens).expect("parses");
        inject_process(&mut ast);
        let callee = |name: &str| {
            (ast.exprs.iter())
                .filter(|e| {
                    matches!(e, Expr::Call { callee, .. }
                        if matches!(ast.get_expr(*callee), Expr::Ident(n) if n == name))
                })
                .count()
        };
        let left = (ast.exprs.iter())
            .filter(|e| matches!(e, Expr::Ident(n) if n == "process"))
            .count();
        let object = toplevel_binds(&ast, "__Process");
        (callee(KERNEL), callee(RELAY), object, left)
    }

    #[test]
    fn a_call_queues_without_the_object() {
        // a callback that takes nothing goes to the kernel as it is
        let src = "process.nextTick(() => console.log(1));\n";
        assert_eq!(after(src), (1, 0, false, 0));
        let src = "function f(): void {}\nconst g = () => 1;\n\
                   process.nextTick(f);\nprocess.nextTick(g);\n";
        assert_eq!(after(src), (2, 0, false, 0));
        // arguments, or a callback that may take some, go to the relay,
        // whose own body calls the kernel once
        let src = "function f(a: number): void {}\nprocess.nextTick(f, 1);\n\
                   process.nextTick(f);\nprocess.nextTick((a?: number) => {});\n";
        assert_eq!(after(src), (1, 3, false, 0));
        // a name bound twice is not known to be the function
        let src = "function f(): void {}\n{ const f = (a: number) => {}; }\nprocess.nextTick(f);\n";
        assert_eq!(after(src), (1, 1, false, 0));
        // read as a value, the member takes the object with it; the
        // object's own member calls the kernel too
        let src = "const nt = process.nextTick;\nprocess.nextTick(() => {});\n";
        let (kernel, relay, object, _) = after(src);
        assert_eq!((kernel, relay, object), (2, 0, true));
    }

    #[test]
    fn a_way_to_reach_the_member_leaves_every_call_to_the_object() {
        for src in [
            "const p = process;\nprocess.nextTick(() => {});\n",
            "process.nextTick = (cb: () => void): void => {};\nprocess.nextTick(() => {});\n",
            "const k = \"nextTick\";\nprocess[k](() => {});\nprocess.nextTick(() => {});\n",
            "process.nextTick &&= (cb: () => void): void => {};\nprocess.nextTick(() => {});\n",
            "process.nextTick += \"\";\nprocess.nextTick(() => {});\n",
        ] {
            let (kernel, relay, object, _) = after(src);
            assert_eq!((kernel, relay, object), (1, 0, true), "{src}");
        }
        // a parameter of the name is not the global
        let src = "function f(process: any) { process.nextTick(() => {}); }\nf(1);\n";
        assert_eq!(after(src), (0, 0, false, 1));
    }
}
