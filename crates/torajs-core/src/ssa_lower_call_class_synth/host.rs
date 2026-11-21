//! The host kernels behind the injected sources, by name: the names
//! the synthesized-name dispatch in `ssa_lower_call_class_synth` leaves
//! after its own arms, so a name one of those claims is compared as
//! often as it would be with these arms in the same match.

use super::{
    base64, blob, child_process, clone_kernels, crypto, fetch, flate, import_meta, net, next_tick,
    os, process_env, procx, report, static_bytes, subtle, text_codec, url, util_types,
};
use crate::ast::ExprId;
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

pub(super) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    match name {
        n @ (crypto::RANDOM_FILL | crypto::RANDOM_UUID) => crypto::try_lower(ctx, n, args),
        n if base64::is_kernel(n) => base64::try_lower(ctx, n, args),
        n @ (fetch::KERNEL | fetch::ABORTABLE) => fetch::try_lower(ctx, n, args),
        n @ (fetch::ABORT | fetch::BODY) => fetch::try_lower_abort(ctx, n, args),
        process_env::ENV_PAIRS => process_env::try_lower(ctx, args),
        n @ (os::TEXT | os::NUMBER) => os::try_lower(ctx, n, args),
        n @ (procx::TEXT | procx::NUMBER) => procx::try_lower(ctx, n, args),
        next_tick::KERNEL => next_tick::try_lower(ctx, args),
        n if report::is_kernel(n) => report::try_lower(ctx, n, args),
        n @ (child_process::RUN | child_process::UTF8) => child_process::try_lower(ctx, n, args),
        util_types::IS_PROMISE => util_types::try_lower(ctx, args),
        n if clone_kernels::bit(n) != 0 => clone_kernels::try_lower(ctx, n, args),
        n if url::is_kernel(n) => url::try_lower(ctx, n, args),
        blob::INSTALL => blob::try_lower(ctx, args),
        n if net::is_kernel(n) => net::try_lower(ctx, n, args),
        n if text_codec::is_kernel(n) => text_codec::try_lower(ctx, n, args),
        n if subtle::is_kernel(n) => subtle::try_lower(ctx, n, args),
        n if flate::is_kernel(n) => flate::try_lower(ctx, n, args),
        n @ (import_meta::URL | import_meta::PATH | import_meta::DIR) => {
            import_meta::try_lower(ctx, n, args)
        }
        static_bytes::KERNEL => static_bytes::try_lower(ctx, args),
        _ => None,
    }
}
