//! The returns of `hidden_any` that hand back a value of any kind.
//!
//! `function q(x: number, f: () => any): number { return f() }`
//! converted what `f` answered to a number on the way out, while
//! §10.2.1.12 returns the value as is: `q(1, () => "s")` printed NaN.
//! Such a return seeds the function's return ([`Node::RetAny`]), which
//! the check driver retypes `any`.
//!
//! The checker also types `any` a value whose kind the program fixes,
//! where it only failed to follow it: the call of a closure whose
//! return it did not infer (`const f = () => n.tag`), a binding it
//! widened, a field of a union it holds boxed. Converting such a value
//! to the declared return changes nothing, and retyping the function
//! would only take its callers off the typed lane. So a return seeds
//! only when its value traces back to a value the return would convert:
//! one the checker types otherwise than the function declares
//! (`const s: any = "x"; return s` from a `number` function, `(a < b)
//! as any`), or a source of any kind: a parameter annotated `any`,
//! `unknown` or not at all, a catch binding, a field or getter
//! declared `any`, an element of an `any[]`, a member of such a value
//! or of a receiver the checker types `any` whose classes the walk
//! cannot name (a union under an alias, a call's answer),
//! a library call the checker types `any` (`JSON.parse(s)`,
//! `m.get(k)`), a call of a function or method the
//! program declares to return `any`, a call through a fn-typed slot of
//! the boxed-entry census. A union of builtin types the checker types
//! `any` holds a value of one of its arms, and each of its members
//! answers what the library declares for each arm: `x.toString()` of a
//! `string | number` is a string, `x[0]` of an `any[] | string` an
//! element of any kind (`builtins`).
//!
//! A binding hands on what its initializer and its stores hold,
//! whatever it is annotated (a desugar pass writes `any` on bindings of
//! its own), and a loop binding the elements it reads. A call of a
//! function in sight hands on what that function returns, through its
//! return node; a method call what each receiver class's method
//! declares; a call of a binding outside the census whose type declares
//! a typed return answers that return; a class's factory (`__new_C`)
//! an instance of it. A comparison answers a boolean whatever its
//! operands hold, `+` a string or a number by its operands' types,
//! another operator other than `&&`, `||` and `??` a number, or a
//! bigint when an operand of any kind may be one, and a member of a
//! typed value is what its type declares.

use std::collections::HashSet;

use super::{Graph, Node, Origin};
use crate::ast::{BinOp, Expr, ExprId, UnaryOp};
use crate::check::Type;
use crate::num_width::hidden_any_calls::answers_any;
use crate::num_width::{Analysis, Scope};

mod builtins;
mod calls;
mod fn_values;
mod kinds;
mod lookups;
mod members;
mod origins;
mod receivers;

pub(super) use kinds::RetKinds;
use kinds::{Kind, Kinds};
pub(super) use lookups::Lookups;
use receivers::Receiver;

impl Graph<'_> {
    /// `return e` from the body `sc` walks.
    pub(in crate::num_width) fn returned(&mut self, a: &Analysis<'_>, sc: &Scope, e: ExprId) {
        if !traced(sc.fn_name) || a.expr_types.get(&e) != Some(&Type::Any) {
            return;
        }
        let ret = Node::RetAny(sc.fn_name.to_string());
        let mut from = Vec::new();
        if self.spelled_any((a, sc), e, Read::Value, &mut from, &mut HashSet::new()) {
            self.seeds.push(ret.clone());
        }
        for n in from {
            self.edges.entry(n).or_default().push(ret.clone());
        }
    }

    fn lookups(&self, a: &Analysis<'_>) -> &Lookups {
        self.lookups.get_or_init(|| Lookups::build(a))
    }

    /// Whether the return of the body `sc` walks would convert `e`
    /// (`Read::Value`): a value of a type other than the declared one,
    /// or, when the checker types it `any`, one whose origin may be of
    /// any kind. A receiver whose member is read (`Read::Members`) only
    /// asks the second question. The returns of the functions `e` may
    /// answer through go to `from`.
    fn spelled_any(
        &self,
        (a, sc): (&Analysis<'_>, &Scope),
        e: ExprId,
        read: Read,
        from: &mut Vec<Node>,
        seen: &mut HashSet<(ExprId, Read)>,
    ) -> bool {
        let declared = match read {
            Read::Value => self.lookups(a).declared(sc.fn_name),
            Read::Members => None,
        };
        let differs = |k: Kind| self.differs((sc.fn_name, read), declared.as_ref(), k);
        match a.expr_types.get(&e) {
            // a hoisted `var` before its first store
            _ if matches!(a.ast.get_expr(e), Expr::Uninit) => return false,
            Some(Type::Any) => {}
            Some(t) => return differs(Kind::of(t)),
            None => return false,
        }
        if !seen.insert((e, read)) {
            return false;
        }
        // what a return declared a scalar hands back as is passed the
        // checker's return check, which a guard narrows a union for
        let checked = seen.len() == 1 && declared.is_some();
        let mut go =
            |x: ExprId, r: Read, from: &mut Vec<Node>| self.spelled_any((a, sc), x, r, from, seen);
        match a.ast.get_expr(e) {
            // an any-widened clone answers what its widened parameters
            // were handed
            Expr::Call { args, .. } if answers_any(a, e) => {
                args.iter().fold(false, |h, x| go(*x, read, from) | h)
            }
            Expr::Call { callee, .. } if factory(a, *callee) => differs(Kind::Other),
            Expr::Call { callee, .. } | Expr::OptCall { callee, .. } => {
                self.call_spelled_any((a, sc), (e, *callee), read, from, seen)
            }
            Expr::Ident(n) => {
                let mut hit = false;
                for o in self.origins(a, sc, n) {
                    hit |= match (o, self.values(a, n, o)) {
                        (Origin::Param(true), _) => true,
                        (Origin::Param(false), _) => {
                            !checked && self.annotated((a, sc), e, read, &declared)
                        }
                        (_, Some(vs)) => vs.into_iter().fold(false, |h, v| go(v, read, from) | h),
                        (_, None) => true,
                    };
                }
                hit
            }
            // a field or element of a value the program types holds what
            // that type declares
            Expr::Member { obj, name } | Expr::OptChain { obj, name } => {
                match a.expr_types.get(obj) {
                    // a receiver the checker types `any` whose classes
                    // the walk cannot name may hold a member of any kind
                    Some(Type::Any) => match self.receiver(a, sc, *obj) {
                        Receiver::Classes(u) => {
                            let at = from.len();
                            let hit = self.field_spelled_any(a, (&u, name), from);
                            self.hands_on((sc.fn_name, read), &from[at..]);
                            hit | go(*obj, Read::Members, from)
                        }
                        Receiver::Builtin(arms) => self.differs_any(
                            (sc.fn_name, read),
                            declared.as_ref(),
                            builtins::member(&arms, name, false),
                        ),
                        Receiver::Traced => go(*obj, Read::Members, from),
                        Receiver::Unknown => true,
                    },
                    // a declared scalar field the checker reads as
                    // `any`: an any-lane write may leave it holding a
                    // value of another kind (`mistyped_read`)
                    Some(t) => {
                        let at = from.len();
                        let hit = self.field_spelled_any(a, (t, name), from)
                            || self.field_retyped(a, (t, name));
                        self.hands_on((sc.fn_name, read), &from[at..]);
                        hit
                    }
                    None => false,
                }
            }
            Expr::Index { obj, index } | Expr::OptIndex { obj, index } => {
                match a.expr_types.get(obj) {
                    // an element of a union of builtins is what each arm
                    // holds; another key may read a member of any kind
                    Some(Type::Any) => match self.receiver(a, sc, *obj) {
                        Receiver::Builtin(arms) => {
                            let ks = match a.expr_types.get(index) {
                                Some(Type::Number) => builtins::element(&arms),
                                _ => Kinds::ANY,
                            };
                            self.differs_any((sc.fn_name, read), declared.as_ref(), ks)
                        }
                        Receiver::Unknown => true,
                        Receiver::Classes(_) | Receiver::Traced => go(*obj, Read::Members, from),
                    },
                    Some(Type::Array(el)) => **el == Type::Any,
                    _ => true,
                }
            }
            // an object, which no declared scalar return is; its members
            // hold what it is built from
            Expr::New { .. } | Expr::Closure { .. } => differs(Kind::Other),
            Expr::ObjectLit { .. } | Expr::Array(_) | Expr::NewDynamic { .. }
                if differs(Kind::Other) =>
            {
                true
            }
            Expr::ObjectLit { fields } => {
                (fields.iter()).fold(false, |h, (_, v)| go(*v, Read::Members, from) | h)
            }
            Expr::Array(vs) => (vs.iter()).fold(false, |h, v| go(*v, Read::Members, from) | h),
            Expr::NewDynamic { callee, .. } => go(*callee, Read::Members, from),
            // a string when an operand is one, a number when both are
            Expr::BinOp {
                op: BinOp::Add,
                left,
                right,
            } => {
                let ty = |x: &ExprId| a.expr_types.get(x);
                let kind = match (ty(left), ty(right)) {
                    (Some(Type::String), _) | (_, Some(Type::String)) => Some(Kind::String),
                    (Some(Type::Number), Some(Type::Number)) => Some(Kind::Number),
                    _ => None,
                };
                kind.is_some_and(differs)
                    | go(*left, Read::Members, from)
                    | go(*right, Read::Members, from)
            }
            Expr::BinOp {
                op: BinOp::LAnd | BinOp::LOr,
                left,
                right,
            }
            | Expr::Nullish {
                lhs: left,
                rhs: right,
            }
            | Expr::Ternary {
                then_branch: left,
                else_branch: right,
                ..
            } => go(*left, read, from) | go(*right, read, from),
            Expr::BinOp { op, .. } if compares(*op) => differs(Kind::Boolean),
            Expr::Unary {
                op: UnaryOp::Not, ..
            }
            | Expr::InstanceOf { .. } => differs(Kind::Boolean),
            Expr::TypeOf { .. } => differs(Kind::String),
            // `+x` refuses a bigint
            Expr::Unary {
                op: UnaryOp::Plus, ..
            } => differs(Kind::Number),
            // the other operators answer a number, or a bigint when an
            // operand of any kind may be one
            Expr::BinOp { left, right, .. } => {
                differs(Kind::Number)
                    | (declared.is_some()
                        && (go(*left, Read::Members, from) | go(*right, Read::Members, from)))
            }
            Expr::Unary { expr: x, .. } | Expr::PostIncr { target: x, .. } => {
                differs(Kind::Number) | (declared.is_some() && go(*x, Read::Members, from))
            }
            Expr::Sequence { right: x, .. }
            | Expr::As { expr: x, .. }
            | Expr::Assign { value: x, .. } => go(*x, read, from),
            _ => true,
        }
    }
}

/// Whether the returns of function `f` are traced. The machinery of
/// generators and async functions (a step of the state machine, a
/// generator class's methods and their any twins, the runtime's own
/// helpers) is never retyped, so a call of it counts as a value of any
/// kind instead of being walked.
fn traced(f: &str) -> bool {
    const MACHINERY: [&str; 5] = ["__cmany", "__gfor", "__agen", "__torajs_", "__promise"];
    !(f.contains("__Gen") || MACHINERY.iter().any(|m| f.starts_with(m)))
}

/// Is `callee` a class's factory (`__new_C`, what `new C()` calls),
/// which answers an instance of it, as `new` does?
fn factory(a: &Analysis<'_>, callee: ExprId) -> bool {
    matches!(a.ast.get_expr(callee), Expr::Ident(f) if f.strip_prefix("__new_")
        .is_some_and(|c| a.ast.class_parents.contains_key(c)))
}

/// Does `op` compare its operands, answering a boolean?
fn compares(op: BinOp) -> bool {
    use BinOp::*;
    matches!(op, Lt | Gt | Le | Ge | Eq | Neq | LooseEq | LooseNeq)
}

/// How the walk reads a value: as what a return hands back, or as a
/// receiver whose members it reads.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Read {
    Value,
    Members,
}
