//! The kernel calls behind the built-in `http` module
//! (`modules::load_builtin::sources::node_http`), all in torajs-net-rt: sockets
//! by handle id, HTTP heads and bodies written through torajs-http1,
//! the event loop's wait (`__torajs_net_wait`, a promise the net host
//! source fulfils) and take (`__torajs_net_next`, one event as strings,
//! its body copied out by `__torajs_net_body`), bytes written straight
//! from a `Uint8Array` (`__torajs_net_send_bytes`), and the name of a
//! socket errno (`__torajs_net_code`). Routed here
//! from the synthesized-name dispatch in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls them, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic, intern_arr_layout};

/// What every kernel name starts with: most names leave at it.
const PREFIX: &str = "__torajs_net_";

pub(crate) const LISTEN: &str = "__torajs_net_listen";
pub(crate) const CONNECT: &str = "__torajs_net_connect";
pub(crate) const LOCAL_PORT: &str = "__torajs_net_local_port";
pub(crate) const HEAD: &str = "__torajs_net_head";
pub(crate) const SEND: &str = "__torajs_net_send";
pub(crate) const CLOSE: &str = "__torajs_net_close";
pub(crate) const WAIT: &str = "__torajs_net_wait";
pub(crate) const NEXT: &str = "__torajs_net_next";
pub(crate) const CODE: &str = "__torajs_net_code";
pub(crate) const SEND_BYTES: &str = "__torajs_net_send_bytes";
pub(crate) const BODY: &str = "__torajs_net_body";

/// A parameter: a number, a string or an AnyValue (a `Uint8Array`),
/// borrowed for the call.
#[derive(Clone, Copy, PartialEq)]
enum P {
    Num,
    Str,
    Any,
}

/// What a kernel answers.
#[derive(Clone, Copy, PartialEq)]
enum R {
    Num,
    /// An owned `Promise<number>`.
    Promise,
    /// An owned `string[]`.
    Strings,
    /// An owned string.
    Str,
}

/// Each kernel's parameters and answer.
fn sig(name: &str) -> Option<(&'static [P], R)> {
    use P::{Any, Num, Str};
    Some(match name {
        LISTEN => (&[Str, Num, Num], R::Num),
        CONNECT => (&[Str, Num], R::Num),
        LOCAL_PORT | CLOSE => (&[Num], R::Num),
        HEAD => (&[Num, Num, Str, Str, Str, Num], R::Num),
        SEND => (&[Num, Str, Num], R::Num),
        SEND_BYTES => (&[Num, Any, Num], R::Num),
        BODY => (&[Any], R::Num),
        WAIT => (&[], R::Promise),
        NEXT => (&[], R::Strings),
        CODE => (&[Num], R::Str),
        _ => return None,
    })
}

/// Whether `name` is one of these kernels.
pub(crate) fn is_kernel(name: &str) -> bool {
    name.starts_with(PREFIX) && sig(name).is_some()
}

/// Whether `name` is a kernel answering a double, which an integer
/// slot must not take as its bits.
pub(crate) fn answers_number(name: &str) -> bool {
    name.starts_with(PREFIX) && sig(name).is_some_and(|(_, r)| r == R::Num)
}

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    if !name.starts_with(PREFIX) {
        return None;
    }
    let (params, ret) = sig(name)?;
    let params = params
        .iter()
        .map(|p| match p {
            P::Num => T::Number,
            P::Str => T::String,
            P::Any => T::Any,
        })
        .collect();
    let ret = match ret {
        R::Num => T::Number,
        R::Promise => T::Promise(Box::new(T::Number)),
        R::Strings => T::Array(Box::new(T::String)),
        R::Str => T::String,
    };
    Some(T::Function(params, Box::new(ret)))
}

const ALL: [&str; 11] = [
    LISTEN, CONNECT, LOCAL_PORT, HEAD, SEND, SEND_BYTES, CLOSE, WAIT, NEXT, BODY, CODE,
];

fn ssa_param(p: P) -> Type {
    match p {
        P::Num => Type::F64,
        P::Str => Type::Str,
        P::Any => Type::Any,
    }
}

/// Declare every kernel; the caller does so only when the program
/// names one.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    for name in ALL {
        let (params, ret) = sig(name).expect("listed kernels have signatures");
        let params: Vec<Type> = params.iter().map(|&p| ssa_param(p)).collect();
        // the array's layout is interned when a call is lowered
        let ret = match ret {
            R::Num => Type::F64,
            R::Promise => Type::Promise,
            R::Strings => Type::Ptr,
            R::Str => Type::Str,
        };
        declare_intrinsic(module, fn_table, name, &params, ret);
    }
}

/// Numbers go in as doubles through ToNumber, strings and AnyValues
/// borrowed and released after the call. No kernel throws.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    let (params, ret) = sig(name)?;
    if args.len() != params.len() {
        return None;
    }
    let ret = match ret {
        R::Num => Type::F64,
        R::Promise => Type::Promise,
        R::Strings => Type::Arr(intern_arr_layout(ctx.arr_layouts, Type::Str)),
        R::Str => Type::Str,
    };
    let mut ops = Vec::with_capacity(args.len());
    // each string argument, and the Str made from it when it was not
    // one already (a string in an `any` slot, a substring view)
    let mut lowered = Vec::new();
    let mut anys = Vec::new();
    for (&arg, &p) in args.iter().zip(params) {
        if p == P::Any {
            let pair =
                crate::ssa_lower_new::lower_borrowed_any_pair(ctx, std::slice::from_ref(&arg));
            ops.push(pair[0].0);
            anys.push(pair);
            continue;
        }
        let raw = ctx.lower_expr(arg);
        if p == P::Num {
            ops.push(ctx.coerce_to_f64_tonumber(raw));
            continue;
        }
        let ty = ctx.operand_ty(&raw);
        let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
        ops.push(made.unwrap_or(raw));
        lowered.push((arg, raw, made));
    }
    let f = ctx.fn_table[name];
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, ops), ret, None);
    for (arg, raw, made) in lowered {
        if let Some(made) = made {
            ctx.emit_drop_value(made, Type::Str);
        }
        ctx.release_owned_temp(arg, &raw);
    }
    for pair in anys {
        crate::ssa_lower_new::release_borrowed_any_pair(ctx, pair);
    }
    Some(Operand::Value(v))
}
