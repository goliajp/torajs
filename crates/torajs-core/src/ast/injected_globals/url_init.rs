//! The `init` of `new URLSearchParams(init)` that is not a string.
//!
//! The constructor's parameter stays `string`: a union of the four
//! forms the interface takes would be lowered through the dynamic
//! `any` lane. The checker records an argument of another type and the
//! hand-over rewrites it into the string whose name-value list is the
//! same, the serialization of the list, which the constructor parses
//! back unchanged. Where the type alone tells the list, it is read
//! without the dynamic lane:
//!
//! - a `string[][]` becomes the pairs kernel's answer, which raises
//!   the interface's `TypeError` for an element that is not a pair;
//! - an object literal whose members are all strings, written in the
//!   order its own properties enumerate (array indexes first, ascending,
//!   no key twice), becomes the members encoded and joined.
//!
//! Any other argument (a variable holding an object, whose value may
//! have members its type does not name and enumerates them in its own
//! order; a literal whose members enumerate in another order than they
//! evaluate; another `URLSearchParams`, whose list is what its
//! `@@iterator` yields, read once, never what its `toString` answers;
//! an `any` or a union) is handed as `any` to the helper
//! ([`INIT_FN_SRC`]), which converts it as WebIDL
//! converts the constructor's union. The injection declares the helper
//! for a program with an `init` that is not a string literal, before
//! any type is known; a program that never calls it does not link it.
//!
//! Another `URLSearchParams` goes to the helper although its type is
//! known: the type names the class, not the method its `@@iterator`
//! resolves to when it is read, which WebIDL reads off the instance
//! (GetMethod) and a write anywhere in the program may have replaced,
//! on the instance, on the prototype or as a getter, under a key
//! computed at run time. Neither typed reading is that read: the
//! class's own `toString` is a different method, and a typed `for…of`
//! over a class instance calls the class's own `@@iterator` body,
//! standing down only for a re-parenting program or a subclass
//! override. A typed form is right once the typed `for…of` reads the
//! instance's `@@iterator`; the argument expression keeps its class
//! type in the checker either way.

use std::collections::HashMap;

use super::super::{Ast, BinOp, Expr, ExprId, PropKey};
use crate::ast::type_ann::kw;
use crate::check::Type;
use crate::ssa_lower_call_class_synth::url as kernels;

/// How an argument is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Init {
    Pairs,
    Record,
    /// Through the helper, as `any`.
    Dynamic,
}

/// The helper a dynamic `init` is handed to.
pub(super) const INIT_FN: &str = "__URLSearchParams_init";

/// The helper for an `init` whose list its type does not tell
/// (see the module doc): converts it as WebIDL converts the
/// constructor's union of a sequence of pairs, a record and a string,
/// and answers the string with the same list. An object is a sequence
/// when GetMethod finds an `@@iterator` that is neither undefined nor
/// null, and that one read is the method its pairs are iterated with
/// (CreateSequenceFromIterable), so another `URLSearchParams` is a
/// sequence like any other and its `toString` is never read. Each pair
/// is a sequence of strings converted the same way, element by element
/// as each is read, and CreateSequenceFromIterable closes neither
/// iterator when a conversion throws. Any other
/// object is a record: its own keys are asked for once, and each
/// enumerable one is converted, read and its value converted before
/// the next key is looked at. A symbol has no string conversion
/// (§7.1.17), so one as the init, a member value, a pair element or an
/// enumerable own key throws. Reading a method of an `any` as a value
/// links the dynamic dispatch of every class into a program that has
/// this helper, whether or not the helper is called.
pub(super) const INIT_FN_SRC: &str = r#"
function __URLSearchParams_iter(obj: any, method: any): any {
  const iter: any = Reflect.apply(method, obj, []);
  if ((typeof iter !== "object" || iter === null) && typeof iter !== "function") {
    throw new TypeError("Result of the Symbol.iterator method is not an object");
  }
  return iter;
}
function __URLSearchParams_step(iter: any, next: any): any {
  const step: any = Reflect.apply(next, iter, []);
  if ((typeof step !== "object" || step === null) && typeof step !== "function") {
    throw new TypeError("Iterator result is not an object");
  }
  return step;
}
function __URLSearchParams_pair(pair: any): string[] {
  if ((typeof pair !== "object" || pair === null) && typeof pair !== "function") {
    throw new TypeError("Each query pair must be an iterable [name, value] tuple");
  }
  const method: any = pair[Symbol.iterator];
  if (typeof method !== "function") {
    throw new TypeError("Each query pair must be an iterable [name, value] tuple");
  }
  const iter: any = __URLSearchParams_iter(pair, method);
  const next: any = iter.next;
  const strs: string[] = [];
  while (true) {
    const step: any = __URLSearchParams_step(iter, next);
    if (step.done) {
      break;
    }
    const s: any = step.value;
    if (typeof s === "symbol") {
      throw new TypeError("Cannot convert a Symbol value to a string");
    }
    strs.push(String(s));
  }
  return strs;
}
function __URLSearchParams_init(init: any): string {
  if (init === undefined) {
    return "";
  }
  if (typeof init === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  if ((typeof init !== "object" || init === null) && typeof init !== "function") {
    return String(init);
  }
  const names: string[] = [];
  const values: string[] = [];
  const method: any = init[Symbol.iterator];
  if (method !== undefined && method !== null) {
    if (typeof method !== "function") {
      throw new TypeError("Symbol.iterator is not a function");
    }
    const iter: any = __URLSearchParams_iter(init, method);
    const next: any = iter.next;
    const pairs: string[][] = [];
    while (true) {
      const step: any = __URLSearchParams_step(iter, next);
      if (step.done) {
        break;
      }
      pairs.push(__URLSearchParams_pair(step.value));
    }
    for (let i = 0; i < pairs.length; i++) {
      if (pairs[i].length !== 2) {
        throw new TypeError("Each query pair must be an iterable [name, value] tuple");
      }
      names.push(pairs[i][0]);
      values.push(pairs[i][1]);
    }
  } else {
    const keys: any[] = Reflect.ownKeys(init);
    let rewrote = false;
    for (let i = 0; i < keys.length; i++) {
      const key: any = keys[i];
      const desc: any = Object.getOwnPropertyDescriptor(init, key);
      if (desc === undefined || !desc.enumerable) {
        continue;
      }
      if (typeof key === "symbol") {
        throw new TypeError("Cannot convert a Symbol value to a string");
      }
      const raw = String(key);
      const name = raw.toWellFormed();
      if (name !== raw) {
        rewrote = true;
      }
      const value: any = init[key];
      if (typeof value === "symbol") {
        throw new TypeError("Cannot convert a Symbol value to a string");
      }
      const str = String(value);
      // own keys are distinct, so two names can meet only once some
      // key's lone surrogate was replaced, and then only on a name
      // holding U+FFFD; the name keeps its first place and takes the
      // last value
      const at = rewrote && name.includes("\uFFFD") ? names.indexOf(name) : -1;
      if (at < 0) {
        names.push(name);
        values.push(str);
      } else {
        values[at] = str;
      }
    }
  }
  let out = "";
  for (let i = 0; i < names.length; i++) {
    if (i > 0) {
      out += "&";
    }
    out += __torajs_url_form_encode(names[i]);
    out += "=";
    out += __torajs_url_form_encode(values[i]);
  }
  return out;
}
"#;

/// How the argument `arg`, of type `ty`, is read; `None` when the
/// program has no helper (its constructor calls all take a string
/// literal, so no other argument reaches here).
pub(super) fn form(ast: &Ast, arg: ExprId, ty: &Type) -> Option<Init> {
    match ty {
        Type::Array(inner) if matches!(&**inner, Type::Array(s) if **s == Type::String) => {
            Some(Init::Pairs)
        }
        Type::Struct(fields)
            if fields.optional().is_empty()
                && fields.iter().all(|(_, t)| *t == Type::String)
                && literal_in_order(ast, arg, fields.iter().map(|(n, _)| n)) =>
        {
            Some(Init::Record)
        }
        _ => helper(ast).then_some(Init::Dynamic),
    }
}

/// A spread among the arguments of a call that reaches the constructor
/// (`super(...a)`, `new Q(...xs)`) would ride the runtime spread lane,
/// which hands the `init` to the `string` parameter unconverted. The
/// constructor reads one argument, so the arguments from the `init` on
/// become the one argument `[...][0]`: it evaluates and spreads what the
/// call would, and its type then tells how the `init` is read, as for
/// any other argument. Run after the class desugar, which spells both
/// calls; a program without the injected class pays one lookup.
#[inline]
pub(crate) fn spread_args(ast: &mut Ast) {
    if ast.class_parents.contains_key(super::url::PARAMS)
        || ast
            .class_parents
            .contains_key(super::url_hidden::INTERNAL_PARAMS)
    {
        spread_args_in(ast);
    }
}

#[inline(never)]
fn spread_args_in(ast: &mut Ast) {
    for i in 0..ast.exprs.len() {
        let Expr::Call { callee, args } = &ast.exprs[i] else {
            continue;
        };
        let Expr::Ident(f) = ast.get_expr(*callee) else {
            continue;
        };
        let k = if f.starts_with("__new_") { 0 } else { 2 };
        let spread = |a: &ExprId| matches!(ast.get_expr(*a), Expr::Spread { .. });
        if !args.get(k..).is_some_and(|rest| rest.iter().any(spread))
            || !super::url::init_slot(ast, f, k)
        {
            continue;
        }
        let (callee, mut args) = (*callee, args.clone());
        let obj = ast.add_expr(Expr::Array(args.split_off(k)));
        let index = ast.add_expr(Expr::Number(0.0));
        args.push(ast.add_expr(Expr::Index { obj, index }));
        ast.exprs[i] = Expr::Call { callee, args };
    }
}

/// The program has the helper the injection declares, not one of its
/// own by that name.
pub(super) fn helper(ast: &Ast) -> bool {
    !ast.source_dunder_idents.contains(INIT_FN) && super::super::toplevel_binds(ast, INIT_FN)
}

/// The argument `arg` rewritten as the string its form reads as.
pub(super) fn rewrite(
    ast: &mut Ast,
    arg: ExprId,
    init: Init,
    types: &mut HashMap<ExprId, Type>,
) -> ExprId {
    match init {
        Init::Pairs => kernel_call(ast, types, kernels::FORM_PAIRS, arg),
        Init::Dynamic => {
            let ty_ann = kw::any();
            let arg = ast.add_expr(Expr::As { expr: arg, ty_ann });
            types.insert(arg, Type::Any);
            let callee = ast.add_expr(Expr::Ident(INIT_FN.to_string()));
            let fn_ty = Type::Function(vec![Type::Any], Box::new(Type::String));
            types.insert(callee, fn_ty);
            let args = vec![arg];
            typed(ast, types, Expr::Call { callee, args })
        }
        Init::Record => {
            let Expr::ObjectLit { fields } = ast.get_expr(arg).clone() else {
                unreachable!("a record init is an object literal");
            };
            let mut out: Option<ExprId> = None;
            for (key, value) in fields {
                let key = typed(ast, types, Expr::String(key.as_wtf8().to_owned()));
                let mut piece = kernel_call(ast, types, kernels::FORM_ENCODE, key);
                let eq = typed(ast, types, Expr::String("=".into()));
                piece = concat(ast, types, piece, eq);
                let value = kernel_call(ast, types, kernels::FORM_ENCODE, value);
                piece = concat(ast, types, piece, value);
                out = Some(match out {
                    None => piece,
                    Some(prev) => {
                        let amp = typed(ast, types, Expr::String("&".into()));
                        let prev = concat(ast, types, prev, amp);
                        concat(ast, types, prev, piece)
                    }
                });
            }
            out.unwrap_or_else(|| typed(ast, types, Expr::String("".into())))
        }
    }
}

/// Whether `arg` is an object literal whose keys are its type's member
/// names `members`, one each and in the same order, that evaluate in
/// the order they enumerate: no key twice, and the array indexes first,
/// ascending (§10.1.11.1). A spread or accessor entry is stored under a
/// key no member is named, so such a literal is read at run time.
pub(super) fn literal_in_order<'a>(
    ast: &Ast,
    arg: ExprId,
    members: impl ExactSizeIterator<Item = &'a PropKey>,
) -> bool {
    let Expr::ObjectLit { fields } = ast.get_expr(arg) else {
        return false;
    };
    let mut prev: Option<(u8, u64)> = None;
    let mut seen = std::collections::HashSet::new();
    fields.len() == members.len()
        && fields.iter().zip(members).all(|((k, _), m)| {
            let rank = index_of(k).map_or((1, 0), |i| (0, i));
            let ordered = prev.is_none_or(|p| p < rank || (p.0 == 1 && rank.0 == 1));
            prev = Some(rank);
            k == m && ordered && seen.insert(k)
        })
}

/// The key as an array index (a canonical numeric string below
/// 2^32 - 1).
fn index_of(key: &PropKey) -> Option<u64> {
    let s = key.as_wtf8().as_str()?;
    let n: u64 = s.parse().ok()?;
    (n < u64::from(u32::MAX) && n.to_string() == s).then_some(n)
}

fn typed(ast: &mut Ast, types: &mut HashMap<ExprId, Type>, e: Expr) -> ExprId {
    let id = ast.add_expr(e);
    types.insert(id, Type::String);
    id
}

fn kernel_call(
    ast: &mut Ast,
    types: &mut HashMap<ExprId, Type>,
    kernel: &str,
    arg: ExprId,
) -> ExprId {
    let callee = ast.add_expr(Expr::Ident(kernel.to_string()));
    types.insert(
        callee,
        kernels::kernel_ty(kernel).expect("a URL kernel is typed"),
    );
    typed(
        ast,
        types,
        Expr::Call {
            callee,
            args: vec![arg],
        },
    )
}

fn concat(ast: &mut Ast, types: &mut HashMap<ExprId, Type>, left: ExprId, right: ExprId) -> ExprId {
    let op = BinOp::Add;
    typed(ast, types, Expr::BinOp { op, left, right })
}
