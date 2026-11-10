//! The kernel calls behind the injected `crypto.subtle` object
//! (`ast::injected_globals::inject_crypto`), in torajs-subtle: the
//! `digest` algorithm lookup and the digest itself. Routed here from
//! the synthesized-name dispatch in `ssa_lower_call_class_synth`, and
//! lowered as the text codec kernels are.
//!
//! Declared only for a program that calls one, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ssa::id_hash::HashMap;

use super::text_codec::{Arg, checker_ty, declare_kernel, lower_kernel_call};
use crate::ast::ExprId;
use crate::ssa::{FuncId, Module, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The callee names this file lowers.
pub(crate) const DIGEST_ALG: &str = "__torajs_subtle_digest_alg";
pub(crate) const DIGEST: &str = "__torajs_subtle_digest";

/// Each kernel's parameters, result, and whether it can leave a
/// pending throw.
fn sig(name: &str) -> Option<(&'static [Arg], Type, bool)> {
    Some(match name {
        // the id comes back as an integer: an F64 kernel result passed
        // on to the digest's number parameter does not lower
        DIGEST_ALG => (&[Arg::Str], Type::I64, false),
        // the ArrayBuffer, or a pending TypeError for data that is no
        // BufferSource (a RangeError when it cannot be allocated)
        DIGEST => (&[Arg::Num, Arg::Any], Type::Any, true),
        _ => return None,
    })
}

/// Whether `name` is a kernel of this file.
pub(crate) fn is_kernel(name: &str) -> bool {
    sig(name).is_some()
}

/// Whether the kernel can leave a pending throw.
pub(crate) fn raises(name: &str) -> bool {
    sig(name).is_some_and(|(_, _, r)| r)
}

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    let (params, ret, _) = sig(name)?;
    Some(checker_ty(params, ret))
}

/// Declare every kernel; the caller does so only when the program
/// names one.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    for name in [DIGEST_ALG, DIGEST] {
        let (params, ret, _) = sig(name).expect("a kernel of this file");
        declare_kernel(module, fn_table, name, params, ret);
    }
}

pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    lower_kernel_call(ctx, name, sig(name)?, args)
}
