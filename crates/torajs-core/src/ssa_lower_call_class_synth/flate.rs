//! The kernel calls behind the injected `CompressionStream` and
//! `DecompressionStream` classes, in torajs-flate-rt: the stream setup
//! and one chunk through the encoder or the decoder. Routed here from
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
pub(crate) const INIT: &str = "__torajs_flate_init";
pub(crate) const DEFLATE: &str = "__torajs_flate_deflate";
pub(crate) const INFLATE: &str = "__torajs_flate_inflate";

/// Each kernel's parameters, result, and whether it can leave a
/// pending throw.
fn sig(name: &str) -> Option<(&'static [Arg], Type, bool)> {
    Some(match name {
        // the state array, the direction and the format; 1, or 0 with a
        // pending TypeError for a state array of the wrong shape (an
        // integer, as a raising call's F64 result does not lower)
        INIT => (&[Arg::Any, Arg::Num, Arg::Num], Type::I64, true),
        // the state array, the chunk and the finish flag; the output
        // Uint8Array, or a pending TypeError for a chunk that is no
        // BufferSource, malformed data or input after the end
        DEFLATE | INFLATE => (&[Arg::Any, Arg::Any, Arg::Num], Type::Any, true),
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

/// The kernels a program calls; each is declared only when it is
/// called, so a program with only one of the two classes declares
/// none of the other's.
#[derive(Default, Clone, Copy)]
pub(crate) struct Groups {
    pub(crate) init: bool,
    pub(crate) deflate: bool,
    pub(crate) inflate: bool,
}

impl Groups {
    /// Marks kernel `name`; false when it is none of them.
    pub(crate) fn mark(&mut self, name: &str) -> bool {
        match name {
            INIT => self.init = true,
            DEFLATE => self.deflate = true,
            INFLATE => self.inflate = true,
            _ => return false,
        }
        true
    }
}

/// Declare the called kernels, in a fixed order.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable, g: Groups) {
    let names = [(INIT, g.init), (DEFLATE, g.deflate), (INFLATE, g.inflate)];
    for name in names.into_iter().filter_map(|(n, on)| on.then_some(n)) {
        let (params, ret, _) = sig(name).expect("a kernel of this file");
        declare_kernel(module, fn_table, name, params, ret);
    }
}

pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    lower_kernel_call(ctx, name, sig(name)?, args)
}
