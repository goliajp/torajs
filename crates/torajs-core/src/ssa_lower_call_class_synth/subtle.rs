//! The kernel calls behind the injected `crypto.subtle` object
//! (`ast::injected_globals::inject_crypto`), in torajs-subtle: the
//! `digest` algorithm lookup, the digest itself, AES-GCM and HMAC. Routed here from
//! the synthesized-name dispatch in `ssa_lower_call_class_synth`, and
//! lowered as the text codec kernels are.
//!
//! Declared only for a program that calls one, as every declaration
//! takes a module function index that later symbol names spell.

use super::text_codec::{Arg, checker_ty, declare_kernel, lower_kernel_call};
use crate::ast::ExprId;
use crate::ssa::{Module, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The callee names this file lowers.
pub(crate) const DIGEST_ALG: &str = "__torajs_subtle_digest_alg";
pub(crate) const DIGEST: &str = "__torajs_subtle_digest";
pub(crate) const AES_GCM: &str = "__torajs_subtle_aes_gcm";
pub(crate) const HMAC: &str = "__torajs_subtle_hmac";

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
        // the mode, the raw key, iv, additionalData and data; the
        // ArrayBuffer, `undefined` for an OperationError, or a pending
        // RangeError when it cannot be allocated
        AES_GCM => (
            &[Arg::Num, Arg::Any, Arg::Any, Arg::Any, Arg::Any],
            Type::Any,
            true,
        ),
        // the mode, the raw key, data and the signature (`undefined` to
        // sign); the ArrayBuffer or the boolean, or a pending RangeError
        // when the ArrayBuffer cannot be allocated
        HMAC => (&[Arg::Num, Arg::Any, Arg::Any, Arg::Any], Type::Any, true),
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

/// Whether `name` is the AES-GCM kernel, declared apart from the
/// digest ones: only a program that imports a key calls it.
pub(crate) fn is_aes_kernel(name: &str) -> bool {
    name == AES_GCM
}

/// Whether `name` is the HMAC kernel, declared apart from the others:
/// only a program that imports a key and spells `sign` or `verify`
/// calls it.
pub(crate) fn is_hmac_kernel(name: &str) -> bool {
    name == HMAC
}

/// The kernel groups a program calls into; each is declared only when
/// it is called.
#[derive(Default, Clone, Copy)]
pub(crate) struct Groups {
    pub(crate) digest: bool,
    pub(crate) aes: bool,
    pub(crate) hmac: bool,
}

impl Groups {
    /// Marks the group of kernel `name`; false when it is none of them.
    pub(crate) fn mark(&mut self, name: &str) -> bool {
        if is_aes_kernel(name) {
            self.aes = true;
        } else if is_hmac_kernel(name) {
            self.hmac = true;
        } else if is_kernel(name) {
            self.digest = true;
        } else {
            return false;
        }
        true
    }
}

/// Declare the kernels of the called groups, in a fixed order: the
/// digest ones, AES-GCM, then HMAC.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable, g: Groups) {
    let names = [
        (DIGEST_ALG, g.digest),
        (DIGEST, g.digest),
        (AES_GCM, g.aes),
        (HMAC, g.hmac),
    ];
    for name in names.into_iter().filter_map(|(n, on)| on.then_some(n)) {
        let (params, ret, _) = sig(name).expect("a kernel of this file");
        declare_kernel(module, fn_table, name, params, ret);
    }
}

pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    lower_kernel_call(ctx, name, sig(name)?, args)
}
